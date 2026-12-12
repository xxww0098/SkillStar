//! DeepSeek 额度切片的测试：钱包与花费怎么从真实回答里来，信封怎么分三态，早退分支。
//!
//! 不打网络：回答怎么落成读数是纯函数，没令牌那一支在发请求之前返回。

use serde_json::json;

use super::*;

/// 真实的钱包回答（2026-12-12 10:56 只读抓取，数字原样）。
const SUMMARY: &str =
    include_str!("../../../tests/fixtures/deepseek/user_summary_live.json");
/// 真实的用量回答（2026-12-12 15:09 只读抓取，网页端「近 30 天」那一段）：只有计费的工具
/// 调用，没有模型用量。
const QUIET_COST: &str = include_str!("../../../tests/fixtures/deepseek/usage_cost_empty.json");
const QUIET_AMOUNT: &str =
    include_str!("../../../tests/fixtures/deepseek/usage_amount_empty.json");
/// 真实的用量回答（2026-10-12 到 11-11 那一段）：有模型用量，也有工具调用。
const BUSY_COST: &str = include_str!("../../../tests/fixtures/deepseek/usage_cost_live.json");
const BUSY_AMOUNT: &str =
    include_str!("../../../tests/fixtures/deepseek/usage_amount_live.json");

const NOW: i64 = 1_800_000_000;
const TOLERANCE: f64 = 1e-9;
/// 抓用量那台机器的时区：东八区。
const CST: i64 = 28_800;
/// 2026-12-12 15:09:00 在东八区的 Unix 秒：抓安静那两份回答的时刻。
const CAPTURED_AT: i64 = 1_797_059_340;

fn biz_data(body: &str) -> Value {
    let reply: Value = serde_json::from_str(body).expect("fixture");
    reply.pointer("/data/biz_data").expect("biz_data").clone()
}

fn summary_biz_data() -> Value {
    biz_data(SUMMARY)
}

fn close_to(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < TOLERANCE
}

/// 一行读数上的钱：数与币种。
fn amounts(reading: &MoneyReading) -> Vec<(f64, &str)> {
    reading
        .amounts
        .iter()
        .map(|amount| (amount.amount, amount.currency.as_str()))
        .collect()
}

fn keys(readings: &[MoneyReading]) -> Vec<&str> {
    readings.iter().map(|reading| reading.key.as_str()).collect()
}

#[test]
fn the_real_answers_are_three_money_rows_with_no_window_and_no_plan() {
    let recent = recent_of(&biz_data(QUIET_COST), &biz_data(QUIET_AMOUNT)).expect("recent");
    let (readings, identity) = read(summary_biz_data(), &recent, None).expect("read");
    assert_eq!(identity, None, "the profile was not asked");
    assert_eq!(keys(&readings), ["wallets", "total_spend", "recent_spend"]);

    // 充值余额与赠金余额分开给：官方把两者分开算，赠金不计入充值余额。
    assert_eq!(readings[0].label, "Top-up / bonus balance");
    assert_eq!(readings[0].count, None);
    assert_eq!(
        amounts(&readings[0]),
        [(1.660_845_16, "CNY"), (0.015_803, "CNY")]
    );

    assert_eq!(readings[1].label, "Total spent");
    assert_eq!(readings[1].count, None);
    assert_eq!(amounts(&readings[1]), [(260.468_644_84, "CNY")]);

    // 这一段只有计费的工具调用：tool-fetch 15 次、tool-search 12 次，没有模型请求。
    assert_eq!(readings[2].label, "Spent / requests, last 30 days");
    assert_eq!(readings[2].amounts.len(), 1);
    assert_eq!(readings[2].amounts[0].currency, "CNY");
    assert!(
        close_to(readings[2].amounts[0].amount, 0.135),
        "{}",
        readings[2].amounts[0].amount
    );
    assert_eq!(readings[2].count, Some(27));

    // 卡片拿到的快照：只有这几行。余额没有上限，不造窗口，也就没有百分比、到期与套餐。
    let snapshot = UsageSnapshot {
        fetched_at: NOW,
        money_readings: readings,
        ..UsageSnapshot::default()
    };
    assert!(snapshot.windows.is_empty());
    assert_eq!(snapshot.credits, None);
    assert_eq!(snapshot.plan, None);
    assert_eq!(snapshot.subscription_expires_at, None);
    assert_eq!(snapshot.reset_credits, None);
    assert_eq!(snapshot.error, None);
    assert_eq!(snapshot.fetched_at, NOW);
}

/// 钱包读不出来时对用户说的那一句：一定是 `Unreadable`，一定点着是哪个端点。
fn unreadable_summary(data: &Value) -> String {
    match money_readings(data, &[]) {
        Err(UsageError::Unreadable(message)) => {
            assert!(
                message.starts_with("DeepSeek get_user_summary: "),
                "{message}"
            );
            message
        }
        Err(error) => panic!("a wallet that cannot be read is Unreadable, got {error:?}"),
        Ok(readings) => panic!("read {readings:?} from a reply that cannot be read"),
    }
}

#[test]
fn the_token_estimate_is_not_read() {
    let data = summary_biz_data();
    let mut no_estimate = data.clone();
    for key in ["normal_wallets", "bonus_wallets"] {
        for wallet in no_estimate[key].as_array_mut().expect("wallets") {
            wallet
                .as_object_mut()
                .expect("wallet")
                .remove("token_estimation");
        }
    }
    assert_eq!(
        money_readings(&no_estimate, &[]).expect("read"),
        money_readings(&data, &[]).expect("read")
    );
}

#[test]
fn wallets_of_one_currency_add_up_wherever_they_are_listed() {
    let data = json!({
        "normal_wallets": [
            { "currency": "CNY", "balance": "10.5" },
            { "currency": "CNY", "balance": "0.25" }
        ],
        "bonus_wallets": [{ "currency": "CNY", "balance": "1" }]
    });
    let readings = money_readings(&data, &[]).expect("read");
    assert_eq!(keys(&readings), ["wallets"]);
    assert_eq!(amounts(&readings[0]), [(10.75, "CNY"), (1.0, "CNY")]);

    // 官方客户端认的几种写法：带负号、只有小数、指数。
    let spellings = json!({
        "normal_wallets": [
            { "currency": "USD", "balance": "-3.25" },
            { "currency": "USD", "balance": ".5" }
        ],
        "bonus_wallets": [{ "currency": "USD", "balance": "1e1" }]
    });
    let readings = money_readings(&spellings, &[]).expect("read");
    assert_eq!(keys(&readings), ["wallets"]);
    assert_eq!(readings[0].amounts[0].currency, "USD");
    assert!(close_to(readings[0].amounts[0].amount, -2.75));
    assert!(close_to(readings[0].amounts[1].amount, 10.0));

    // 花光了是两个 0 的这一行，不是没有这一行。
    let spent = json!({
        "normal_wallets": [{ "currency": "CNY", "balance": "0.0000000000000000" }],
        "bonus_wallets": [{ "currency": "CNY", "balance": "0" }]
    });
    let readings = money_readings(&spent, &[]).expect("a zero row");
    assert_eq!(keys(&readings), ["wallets"]);
    assert_eq!(amounts(&readings[0]), [(0.0, "CNY"), (0.0, "CNY")]);
}

#[test]
fn a_second_currency_gets_its_own_rows_after_the_first() {
    // 真实账号只见过单币种：这一支在真实回答上加一个美元钱包得来，没有真实样本。
    let mut data = summary_biz_data();
    data["normal_wallets"]
        .as_array_mut()
        .expect("wallets")
        .push(json!({ "currency": "USD", "balance": "2.5", "token_estimation": "0" }));
    data["bonus_wallets"]
        .as_array_mut()
        .expect("bonus")
        .push(json!({ "currency": "USD", "balance": "0.5" }));
    data["total_costs"]
        .as_array_mut()
        .expect("costs")
        .push(json!({ "currency": "USD", "amount": "9.5" }));
    let recent = [
        RecentSpend {
            currency: "USD",
            cost: 0.2,
            calls: Some(3),
        },
        RecentSpend {
            currency: "CNY",
            cost: 1.5,
            calls: None,
        },
    ];
    let readings = money_readings(&data, &recent).expect("read");
    assert_eq!(
        keys(&readings),
        [
            "wallets",
            "total_spend",
            "wallets",
            "total_spend",
            "recent_spend",
            "recent_spend"
        ]
    );
    assert_eq!(
        amounts(&readings[0]),
        [(1.660_845_16, "CNY"), (0.015_803, "CNY")]
    );
    assert_eq!(amounts(&readings[1]), [(260.468_644_84, "CNY")]);
    assert_eq!(amounts(&readings[2]), [(2.5, "USD"), (0.5, "USD")]);
    assert_eq!(amounts(&readings[3]), [(9.5, "USD")]);
    assert_eq!(amounts(&readings[4]), [(0.2, "USD")]);
    assert_eq!(readings[4].count, Some(3), "requests ride the first recent row");
    assert_eq!(amounts(&readings[5]), [(1.5, "CNY")]);
    assert_eq!(readings[5].count, None);

    // 先出现的是哪种就先出哪种，不管它在哪个数组里；没有的钱包是 0，没有的累计消费不出行。
    let mut dollar_first = summary_biz_data();
    dollar_first["normal_wallets"].as_array_mut().expect("wallets").insert(
        0,
        json!({ "currency": "USD", "balance": "2.5" }),
    );
    let readings = money_readings(&dollar_first, &[]).expect("read");
    assert_eq!(keys(&readings), ["wallets", "wallets", "total_spend"]);
    assert_eq!(amounts(&readings[0]), [(2.5, "USD"), (0.0, "USD")]);
    assert_eq!(
        amounts(&readings[1]),
        [(1.660_845_16, "CNY"), (0.015_803, "CNY")]
    );
    assert_eq!(amounts(&readings[2]), [(260.468_644_84, "CNY")]);

    // 只有赠金钱包是美元的：美元那一行是「0 / 4」。
    let mut dollar_bonus = summary_biz_data();
    dollar_bonus["bonus_wallets"].as_array_mut().expect("bonus").push(json!({
        "currency": "USD",
        "balance": "4"
    }));
    let readings = money_readings(&dollar_bonus, &[]).expect("read");
    assert_eq!(keys(&readings), ["wallets", "total_spend", "wallets"]);
    assert_eq!(amounts(&readings[2]), [(0.0, "USD"), (4.0, "USD")]);
}

#[test]
fn the_total_spend_is_one_row_per_currency_and_the_same_currency_adds_up() {
    let data = json!({
        "normal_wallets": [{ "currency": "CNY", "balance": "1" }],
        "bonus_wallets": [],
        "total_costs": [
            { "currency": "CNY", "amount": "10.25" },
            { "currency": "USD", "amount": "5" },
            { "currency": "CNY", "amount": "0.75" }
        ]
    });
    let readings = money_readings(&data, &[]).expect("read");
    assert_eq!(keys(&readings), ["wallets", "total_spend", "total_spend"]);
    assert_eq!(amounts(&readings[1]), [(11.0, "CNY")]);
    assert_eq!(amounts(&readings[2]), [(5.0, "USD")], "a currency that only ever spent");
}

#[test]
fn a_total_that_cannot_be_read_leaves_its_row_out() {
    // 累计消费读不出只是不出这一行：钱包照常给出，不拿猜的数顶上。
    let data = summary_biz_data();
    let plain = money_readings(&data, &[]).expect("read");
    let wallets = amounts(&plain[0]);
    for costs in [
        Value::Null,
        json!([]),
        json!({}),
        json!("260.47"),
        json!([{ "currency": "CNY", "amount": 260.47 }]),
        json!([{ "currency": "EUR", "amount": "1" }]),
        json!([{ "currency": "CNY" }]),
    ] {
        let mut changed = data.clone();
        changed["total_costs"] = costs.clone();
        let readings = money_readings(&changed, &[]).expect("read");
        assert_eq!(keys(&readings), ["wallets"], "{costs}");
        assert_eq!(amounts(&readings[0]), wallets, "{costs}");
    }
}

#[test]
fn no_wallet_at_all_is_no_wallet_row_not_a_zero() {
    // 一个钱包都没有：钱包那一行不出（0 会读成「花光了」），累计消费照出。
    let data = json!({
        "normal_wallets": [],
        "bonus_wallets": [],
        "total_costs": [{ "currency": "CNY", "amount": "260.47" }]
    });
    let readings = money_readings(&data, &[]).expect("read");
    assert_eq!(keys(&readings), ["total_spend"]);
    assert_eq!(amounts(&readings[0]), [(260.47, "CNY")]);

    let nothing = json!({ "normal_wallets": [], "bonus_wallets": [] });
    assert!(money_readings(&nothing, &[]).expect("read").is_empty());
    let (readings, identity) = read(nothing, &[], None).expect("read");
    assert!(readings.is_empty());
    assert_eq!(identity, None);
}

#[test]
fn a_wallet_that_cannot_be_read_fails_the_whole_read() {
    for (data, fragment) in [
        (json!({}), "no normal_wallets array"),
        (json!({ "normal_wallets": {} }), "no normal_wallets array"),
        (
            json!({ "normal_wallets": [] }),
            "no bonus_wallets array"
        ),
        (
            json!({ "normal_wallets": [], "bonus_wallets": null }),
            "no bonus_wallets array"
        ),
        (
            json!({ "normal_wallets": [{}], "bonus_wallets": [] }),
            "does not name its currency",
        ),
        (
            json!({ "normal_wallets": [{ "currency": "EUR", "balance": "1" }], "bonus_wallets": [] }),
            "does not name its currency",
        ),
        (
            json!({ "normal_wallets": [{ "currency": "CNY" }], "bonus_wallets": [] }),
            "does not carry a decimal balance",
        ),
    ] {
        let error = unreadable_summary(&data);
        assert!(error.contains(fragment), "{data}: {error}");
    }

    // 余额只认十进制字符串：JSON 数字、NaN、inf、空白都不算。
    for bad in [
        json!(1.5),
        json!("NaN"),
        json!("inf"),
        json!("-Infinity"),
        json!("abc"),
        json!(""),
        json!(" 1.5"),
        json!(null),
    ] {
        let data = json!({ "normal_wallets": [{ "currency": "CNY", "balance": bad }], "bonus_wallets": [] });
        let error = unreadable_summary(&data);
        assert!(
            error.contains("does not carry a decimal balance"),
            "{data}: {error}"
        );
    }

    // 第二个钱包读不出，整次读取都不给：不给一个少算了的和。
    let mut data = summary_biz_data();
    data["bonus_wallets"][0]["balance"] = json!("not a number");
    assert!(money_readings(&data, &[]).is_err());

    let error = read(data, &[], None).expect_err("unreadable read");
    assert!(
        matches!(error, UsageError::Unreadable(ref message) if message.starts_with("DeepSeek get_user_summary: ")),
        "{error:?}"
    );
}

#[test]
fn the_identity_is_learned_from_the_profile_when_it_was_asked() {
    let data = summary_biz_data();
    let (_, identity) = read(
        data.clone(),
        &[],
        Some(Ok(json!({ "id": "user-1", "email": "dev@example.com" }))),
    )
    .expect("read");
    let identity = identity.expect("an identity");
    assert_eq!(identity.account_id.as_deref(), Some("user-1"));
    assert_eq!(identity.email.as_deref(), Some("dev@example.com"));

    // 资料读不到：钱包照常给出，身份保持原样——钱包读得到，令牌就是好的。
    for error in [
        UsageError::Transient("HTTP 503".to_string()),
        UsageError::AuthRequired("HTTP 401".to_string()),
        UsageError::Unreadable("not an envelope".to_string()),
    ] {
        let (readings, identity) = read(data.clone(), &[], Some(Err(error))).expect("read");
        assert_eq!(keys(&readings), ["wallets", "total_spend"], "the wallets survive");
        assert_eq!(identity, None);
    }

    // 资料里回显的令牌不是身份。
    let (_, identity) = read(
        data,
        &[],
        Some(Ok(json!({ "token": "echoed", "email": "" }))),
    )
    .expect("read");
    assert_eq!(identity, None);
}

fn answer(status: u16, body: &str) -> super::super::Answer {
    super::super::Answer {
        status,
        body: body.to_string(),
    }
}

#[test]
fn a_rejected_login_a_busy_platform_and_an_unreadable_answer_are_told_apart() {
    let label = "DeepSeek get_user_summary";
    let data = data_of(label, &answer(200, SUMMARY)).expect("the real answer");
    assert_eq!(data, summary_biz_data());

    for (status, body) in [
        (401, ""),
        (
            200,
            r#"{"code":40003,"msg":"login expired","data":null}"#,
        ),
    ] {
        let error = data_of(label, &answer(status, body)).expect_err("rejected login");
        assert!(
            matches!(error, UsageError::AuthRequired(ref message) if message.starts_with("DeepSeek get_user_summary")),
            "{status} {body}: {error:?}"
        );
    }

    // 网关拦下脚本 UA 时回的页面。
    let blocked = "<html><head><title>Error - Request Blocked</title></head></html>";
    for (status, body) in [(429, blocked), (503, ""), (500, "{}")] {
        let error = data_of(label, &answer(status, body)).expect_err("busy");
        assert!(
            matches!(error, UsageError::Transient(_)),
            "{status}: {error:?}"
        );
    }

    for (status, body) in [
        (403, blocked),
        (404, ""),
        (200, "<html>blocked</html>"),
        (200, r#"{"code":500,"msg":"busy"}"#),
        (200, r#"{"code":0,"data":{"biz_code":40001,"biz_msg":"bad"}}"#),
    ] {
        let error = data_of(label, &answer(status, body)).expect_err("unreadable");
        assert!(
            matches!(error, UsageError::Unreadable(ref message) if message.starts_with("DeepSeek get_user_summary")),
            "{status} {body}: {error:?}"
        );
    }
}

#[test]
fn a_read_without_a_token_asks_for_a_new_login() {
    let error = fetch(&Credentials::default()).expect_err("no token");
    assert!(
        matches!(error, UsageError::AuthRequired(ref message) if message == deepseek::NO_TOKEN_MESSAGE),
        "{error:?}"
    );
    let blank = Credentials {
        tokens: crate::oauth::TokenSet {
            access_token: "  ".to_string(),
            ..crate::oauth::TokenSet::default()
        },
        ..Credentials::default()
    };
    assert!(matches!(
        fetch(&blank),
        Err(UsageError::AuthRequired(_))
    ));
}

#[test]
fn the_reads_go_to_the_platform_carrying_only_the_token() {
    for (path, url) in [
        (
            deepseek::SUMMARY_PATH,
            "https://platform.deepseek.com/api/v0/users/get_user_summary",
        ),
        (
            deepseek::PROFILE_PATH,
            "https://platform.deepseek.com/auth-api/v0/users/current",
        ),
        (
            COST_PATH,
            "https://platform.deepseek.com/api/v0/usage/by_api_key/cost",
        ),
        (
            AMOUNT_PATH,
            "https://platform.deepseek.com/api/v0/usage/by_api_key/amount",
        ),
    ] {
        assert_eq!(format!("{}{path}", deepseek::PLATFORM_ORIGIN), url);
    }
    let headers = deepseek::account_headers(" token ");
    assert_eq!(headers[0], ("x-dsh-auth-token", "token".to_string()));
    assert_eq!(headers.len(), 2, "the token and Accept: nothing else");
}

#[test]
fn the_recent_month_is_thirty_whole_days_ending_tomorrow_midnight() {
    // 和网页端「近 30 天」预设给用量接口的那一段逐秒一致（两份安静段的 fixture 就是这么抓的）。
    let captured = Window {
        start: 1_794_499_200,
        end: 1_797_091_200,
        tz: CST,
    };
    assert_eq!(recent_window(CAPTURED_AT, CST), captured);
    assert_eq!(recent_window(1_797_091_199, CST), captured, "one second before midnight");
    // 过了零点整段挪一天。
    assert_eq!(
        recent_window(1_797_091_200, CST),
        Window {
            start: 1_794_585_600,
            end: 1_797_177_600,
            tz: CST
        }
    );

    // 区间按报进来的时区取整日，不是按 UTC。
    assert_eq!(
        recent_window(CAPTURED_AT, 0),
        Window {
            start: 1_794_528_000,
            end: 1_797_120_000,
            tz: 0
        }
    );
    // 纽约 12-12 23:30：UTC 上已经是 13 号了，纽约的还是 12 号那一天。
    assert_eq!(
        recent_window(1_797_136_200, -18_000),
        Window {
            start: 1_794_546_000,
            end: 1_797_138_000,
            tz: -18_000
        }
    );
    assert_eq!(recent_window(1_797_136_200, 0).start, 1_794_614_400);
}

#[test]
fn the_recent_month_ends_at_the_next_local_midnight_on_this_machine_too() {
    use chrono::{Timelike, TimeZone};
    let window = recent_window(CAPTURED_AT, local_offset(CAPTURED_AT));
    assert_eq!(window.tz, local_offset(CAPTURED_AT));
    assert_eq!(window.end - window.start, 30 * DAY, "thirty whole days");
    assert!(
        window.start <= CAPTURED_AT && CAPTURED_AT < window.end,
        "today is in the window"
    );
    let end = chrono::Local
        .timestamp_opt(window.end, 0)
        .single()
        .expect("a local time");
    assert_eq!(
        (end.hour(), end.minute(), end.second()),
        (0, 0, 0),
        "the window ends at the machine's midnight"
    );
}

#[test]
fn the_real_usage_replies_are_one_row_of_spend_and_requests() {
    // 安静的一段：只有计费的工具调用（tool-fetch 15 次、tool-search 12 次），没有模型请求。
    let quiet = recent_of(&biz_data(QUIET_COST), &biz_data(QUIET_AMOUNT)).expect("read");
    assert_eq!(quiet.len(), 1);
    assert_eq!(quiet[0].currency, "CNY");
    assert!(close_to(quiet[0].cost, 0.135), "{}", quiet[0].cost);
    assert_eq!(quiet[0].calls, Some(27));

    // 有用量的一段：模型请求 62 + 2 次、工具调用 22 + 31 次；花费是模型与工具调用每一格
    // 每日花费之和。
    let busy = recent_of(&biz_data(BUSY_COST), &biz_data(BUSY_AMOUNT)).expect("read");
    assert_eq!(busy.len(), 1);
    assert_eq!(busy[0].currency, "CNY");
    assert!(
        close_to(busy[0].cost, 1.421_670_28),
        "{}",
        busy[0].cost
    );
    assert_eq!(busy[0].calls, Some(117));
}

#[test]
fn the_spend_list_names_the_currencies_and_the_requests_ride_the_first_row() {
    // 花单有几种币种就有几行，顺序照平台给的；一种币种没有用量也是一行 0；请求数不分币种，
    // 只记在第一行。
    let cost = json!({ "data": [
        { "currency": "USD", "series": [], "function_series": [] },
        {
            "currency": "CNY",
            "series": [{ "buckets": [{ "time": 1, "cost": "0.5" }, { "time": 2, "cost": "0.25" }] }],
            "function_series": [{ "buckets": [{ "time": 1, "cost": "0.1" }] }]
        }
    ] });
    let amount = json!({
        "series": [{ "buckets": [{ "usage": { "REQUEST": 2 } }, { "usage": { "REQUEST": 3 } }] }],
        "function_series": [{ "buckets": [{ "usage": { "FUNCTION_CALL": 7 } }] }]
    });
    let rows = recent_of(&cost, &amount).expect("read");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].currency, "USD");
    assert_eq!(rows[0].cost, 0.0);
    assert_eq!(rows[0].calls, Some(12));
    assert_eq!(rows[1].currency, "CNY");
    assert!(close_to(rows[1].cost, 0.85), "{}", rows[1].cost);
    assert_eq!(rows[1].calls, None);

    // 一行都没有的花单是空的，不是读不出。
    assert!(
        recent_of(&json!({ "data": [] }), &json!({ "series": [], "function_series": [] }))
            .expect("read")
            .is_empty()
    );
}

#[test]
fn usage_that_cannot_be_read_is_unreadable() {
    let cost_label = "DeepSeek usage/by_api_key/cost: ";
    let amount_label = "DeepSeek usage/by_api_key/amount: ";
    let quiet_cost = json!({ "currency": "CNY", "series": [], "function_series": [] });
    let quiet_amount = json!({ "series": [], "function_series": [] });
    for (cost, amount, label, fragment) in [
        (json!({}), quiet_amount.clone(), cost_label, "the reply carries no data array"),
        (json!({ "data": {} }), quiet_amount.clone(), cost_label, "the reply carries no data array"),
        (json!({ "data": [{}] }), quiet_amount.clone(), cost_label, "a data entry does not name its currency"),
        (
            json!({ "data": [{ "currency": "EUR", "series": [], "function_series": [] }] }),
            quiet_amount.clone(),
            cost_label,
            "a data entry does not name its currency"
        ),
        (
            json!({ "data": [{ "currency": "CNY", "function_series": [] }] }),
            quiet_amount.clone(),
            cost_label,
            "a CNY entry carries no series array"
        ),
        (
            json!({ "data": [{ "currency": "CNY", "series": [{}], "function_series": [] }] }),
            quiet_amount.clone(),
            cost_label,
            "a series carries no buckets array"
        ),
        (
            json!({ "data": [{ "currency": "CNY", "series": [{ "buckets": [{ "time": 1, "cost": 1.5 }] }], "function_series": [] }] }),
            quiet_amount.clone(),
            cost_label,
            "a CNY bucket does not carry a decimal cost"
        ),
        (json!({ "data": [quiet_cost.clone()] }), json!({}), amount_label, "the reply carries no series array"),
        (
            json!({ "data": [quiet_cost.clone()] }),
            json!({ "series": [], "function_series": null }),
            amount_label,
            "the reply carries no function_series array"
        ),
        (
            json!({ "data": [quiet_cost.clone()] }),
            json!({ "series": [{}], "function_series": [] }),
            amount_label,
            "a series carries no buckets array"
        ),
        (
            json!({ "data": [quiet_cost.clone()] }),
            json!({ "series": [{ "buckets": [{ "usage": {} }] }], "function_series": [] }),
            amount_label,
            "a series bucket does not carry REQUEST"
        ),
        (
            json!({ "data": [quiet_cost.clone()] }),
            json!({ "series": [], "function_series": [{ "buckets": [{ "usage": { "FUNCTION_CALL": "3" } }] }] }),
            amount_label,
            "a function_series bucket does not carry FUNCTION_CALL"
        ),
    ] {
        match recent_of(&cost, &amount) {
            Err(UsageError::Unreadable(message)) => {
                assert!(message.starts_with(label), "{message}");
                assert!(message.contains(fragment), "{message}");
            }
            Err(error) => panic!("unreadable usage is Unreadable, got {error:?}"),
            Ok(rows) => panic!("read {rows:?} from usage that cannot be read"),
        }
    }
}

#[test]
fn usage_that_cannot_be_read_leaves_the_recent_month_out() {
    let lines = vec![RecentSpend {
        currency: "CNY",
        cost: 0.5,
        calls: Some(3),
    }];
    assert_eq!(recent_rows(Ok(lines.clone())), lines);

    // 钱包读得到，令牌就是好的：对端忙、读不出、登录失效都只是不出这几行。
    for error in [
        UsageError::Transient("DeepSeek usage/by_api_key/cost: HTTP 503".to_string()),
        UsageError::AuthRequired("DeepSeek usage/by_api_key/cost: HTTP 401".to_string()),
        UsageError::Unreadable(
            "DeepSeek usage/by_api_key/cost: the reply carries no data array".to_string(),
        ),
    ] {
        assert!(recent_rows(Err(error)).is_empty());
    }
}
