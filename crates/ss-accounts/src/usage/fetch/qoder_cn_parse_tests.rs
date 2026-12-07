//! Qoder CN 用量信封解析的测试。
//!
//! fixture 有两类。`usage_captured_exhausted.json` 是真实账号（Pro，额度用尽）2026-12-06
//! 回答的原样结构，只换了账号 id 与两条链接。其余几份**不是抓包**：按官方 CLI 解析器接受
//! 的形状合成——真实的回答里没有团队共享池与专属包，那几条路径只能靠官方解析器的读法
//! 钉住。camelCase 与 snake_case 各一份，官方解析器两套都读；真实线路是 camelCase。

use serde_json::json;

use super::*;

/// 读取时刻：套餐与两个专属包还没到期，第三个专属包已经过期。
const NOW: i64 = 1_800_000_000;
const PLAN_EXPIRES_AT: i64 = 1_815_000_000;

const PAID: &str = include_str!("../../../tests/fixtures/qoder-cn/usage_paid.json");
const FREE: &str = include_str!("../../../tests/fixtures/qoder-cn/usage_free.json");
const ENTERPRISE: &str = include_str!("../../../tests/fixtures/qoder-cn/usage_enterprise.json");
const SNAKE_CASE: &str = include_str!("../../../tests/fixtures/qoder-cn/usage_snake_case.json");
const CAPTURED: &str =
    include_str!("../../../tests/fixtures/qoder-cn/usage_captured_exhausted.json");

/// 真实那份回答的读取时刻：额度还没到期重置。
const CAPTURED_AT: i64 = 1_796_567_301;

fn envelope(text: &str) -> Value {
    serde_json::from_str(text).expect("fixture parses")
}

fn keys(windows: &[UsageWindow]) -> Vec<&str> {
    windows.iter().map(|window| window.key.as_str()).collect()
}

fn assert_remaining(window: &UsageWindow, expected: f32) {
    assert!(
        (window.remaining_percent - expected).abs() < 0.01,
        "{}: remaining {} vs {expected}",
        window.key,
        window.remaining_percent
    );
}

#[test]
fn a_paid_account_reads_every_pool_in_the_order_it_is_spent() {
    let snapshot = snapshot_from(&envelope(PAID), NOW).expect("a usage envelope");
    assert_eq!(snapshot.fetched_at, NOW);
    assert_eq!(snapshot.plan.as_deref(), Some(PRO_PLAN));
    assert_eq!(snapshot.credits, None);
    assert_eq!(snapshot.error, None);
    assert_eq!(
        keys(&snapshot.windows),
        ["credits", "addon", "shared", "dedicated", "dedicated-2"],
        "the expired dedicated package holds no quota any more"
    );

    // 套餐积分随套餐到期刷新：那一条带重置时刻，没有起点。
    let plan = &snapshot.windows[0];
    assert_eq!(plan.label, "Credits");
    assert_eq!((plan.used, plan.total), (Some(1830.0), Some(2000.0)));
    assert_remaining(plan, 8.5);
    assert_eq!(plan.unit, UsageUnit::Count);
    assert_eq!(plan.resets_at, Some(PLAN_EXPIRES_AT));
    assert_eq!(plan.starts_at, None);
    assert!(!plan.expiring, "plan credits renew with the plan");

    let add_on = &snapshot.windows[1];
    assert_eq!(add_on.label, "Add-on credits");
    assert_eq!((add_on.used, add_on.total), (Some(450.0), Some(1000.0)));
    assert_remaining(add_on, 55.0);
    assert_eq!(add_on.resets_at, None, "add-on credits do not renew with the plan");
    assert!(!add_on.expiring);

    // 团队共享池的上限写作 cap。
    let shared = &snapshot.windows[2];
    assert_eq!(shared.label, "Shared credits");
    assert_eq!((shared.used, shared.total), (Some(100.0), Some(500.0)));
    assert_remaining(shared, 80.0);

    // 专属包各是一条：标题取 displayLabels 里的 title（en-US），到期时刻当窗口终点。
    // 它是到期就不续的赠送额度，不是按周期重来的：expiring。
    let sota = &snapshot.windows[3];
    assert_eq!(sota.label, "SOTA Credits");
    assert_eq!((sota.used, sota.total), (Some(120.0), Some(600.0)));
    assert_remaining(sota, 80.0);
    assert_eq!(sota.resets_at, Some(1_812_000_000));
    assert!(sota.expiring, "a dedicated package expires, it does not renew");

    // 同名的第二个包加序号，key 也各不相同；用完的那份画成 0%，不是不画。
    let second = &snapshot.windows[4];
    assert_eq!(second.key, "dedicated-2");
    assert_eq!(second.label, "SOTA Credits 2");
    assert_eq!((second.used, second.total), (Some(300.0), Some(300.0)));
    assert_eq!(second.remaining_percent, 0.0);
    assert_eq!(second.resets_at, Some(1_810_000_000));
    assert!(second.expiring);
}

#[test]
fn a_free_account_with_empty_pools_is_shown_as_out_of_credits() {
    let snapshot = snapshot_from(&envelope(FREE), NOW).expect("a usage envelope");
    // personal_standard 是免费版：读作 Free，界面才不会按入门付费配色。
    assert_eq!(snapshot.plan.as_deref(), Some("Free"));
    let [only] = snapshot.windows.as_slice() else {
        panic!("one window for the empty plan pool: {:?}", snapshot.windows);
    };
    assert_eq!(only.key, PLAN_WINDOW_KEY);
    assert_eq!(only.label, "Credits");
    assert_eq!(only.remaining_percent, 0.0);
    assert_eq!((only.used, only.total), (Some(0.0), Some(0.0)));
    assert_eq!(only.resets_at, None, "expiresAt 0 means the plan does not expire");
}

#[test]
fn a_zero_pool_beside_a_funded_one_is_simply_not_drawn() {
    let windows = windows_with(json!({
        "userQuota": { "total": 0, "used": 0 },
        "addOnQuota": { "total": 100, "used": 10 }
    }));
    assert_eq!(keys(&windows), ["addon"]);
    assert_remaining(&windows[0], 90.0);
}

#[test]
fn an_enterprise_account_has_a_plan_and_no_windows() {
    let snapshot = snapshot_from(&envelope(ENTERPRISE), NOW).expect("a usage envelope");
    assert_eq!(snapshot.plan.as_deref(), Some("Enterprise"));
    assert!(snapshot.windows.is_empty());
    assert_eq!(identity_of(&envelope(ENTERPRISE)), None);
}

#[test]
fn snake_case_keys_read_the_same_way_including_the_shared_quota_spelling() {
    let snapshot = snapshot_from(&envelope(SNAKE_CASE), NOW).expect("a usage envelope");
    assert_eq!(snapshot.plan.as_deref(), Some(PRO_PLAN));
    assert_eq!(keys(&snapshot.windows), ["credits", "shared", "dedicated"]);

    // 毫秒写的到期时刻换算成秒。
    assert_eq!(snapshot.windows[0].resets_at, Some(PLAN_EXPIRES_AT));
    assert_remaining(&snapshot.windows[0], 90.0);

    // 共享池的第三种拼法；上限取 cap。
    assert_eq!(snapshot.windows[1].label, "Shared credits");
    assert_eq!((snapshot.windows[1].used, snapshot.windows[1].total), (Some(0.0), Some(800.0)));
    assert_remaining(&snapshot.windows[1], 100.0);

    // dimension 大小写不敏感；i18n 里没有英文时取排在第一项的那条。
    let package = &snapshot.windows[2];
    assert_eq!(package.label, "QBot 积分");
    assert_eq!((package.used, package.total), (Some(100.0), Some(400.0)));
    assert_eq!(package.resets_at, Some(1_812_000_000));
}

fn windows_with(usage: serde_json::Value) -> Vec<UsageWindow> {
    windows_of(&usage, NOW)
}

#[test]
fn official_defaults_fill_a_sparse_pool() {
    // 官方口径：used 缺省是 0，所以只给上限的池是满的。
    let windows = windows_with(json!({ "userQuota": { "total": 500 } }));
    assert_eq!(keys(&windows), [PLAN_WINDOW_KEY]);
    assert_eq!((windows[0].used, windows[0].total), (Some(0.0), Some(500.0)));
    assert_eq!(windows[0].remaining_percent, 100.0);

    // 写了 null 与没写一样。
    let windows = windows_with(json!({ "userQuota": { "total": null, "used": null } }));
    assert_eq!(keys(&windows), [PLAN_WINDOW_KEY]);
    assert_eq!(windows[0].total, Some(0.0));
}

#[test]
fn a_pool_with_an_unusable_number_is_not_a_pool() {
    // 负数、不是数字：既不画成额度，也不算作「免费的空池」。
    for pool in [
        json!({ "total": -5, "used": 1 }),
        json!({ "total": "many", "used": 1 }),
        json!({ "total": 100, "used": -1 }),
        json!({ "total": 100, "used": "a few" }),
    ] {
        assert!(
            windows_with(json!({ "userQuota": pool })).is_empty(),
            "{pool}"
        );
    }
    // 数字串按 parse 的统一口径是数。
    let windows = windows_with(json!({ "userQuota": { "total": "100", "used": "25" } }));
    assert_remaining(&windows[0], 75.0);

    // 不是对象的池略过。
    for pool in [json!(null), json!(100), json!([100]), json!("100")] {
        assert!(
            windows_with(json!({ "userQuota": pool, "addOnQuota": { "total": 10 } }))
                .len()
                == 1,
            "{pool}"
        );
    }
}

#[test]
fn plan_codes_read_as_their_tier_names() {
    let plan_of_code = |user_type: &str| {
        plan_of(&json!({ "userType": user_type })).map(|code| code.to_string())
    };
    // 实测的两个：免费版，与官方套餐接口叫作 Pro 的专业版。
    assert_eq!(plan_of_code("personal_standard").as_deref(), Some(FREE_PLAN));
    assert_eq!(plan_of_code("personal_professional").as_deref(), Some(PRO_PLAN));
    // 专业版的试用期是同一档。
    assert_eq!(
        plan_of_code("personal_professional_trial").as_deref(),
        Some(PRO_PLAN)
    );
    assert_eq!(
        plan_of(&json!({ "user_type": "personal_professional" })).as_deref(),
        Some(PRO_PLAN)
    );

    // 表里没有的代号不原样交给徽标：去掉个人版前缀，每段首字母大写。
    assert_eq!(plan_of_code("personal_ultimate").as_deref(), Some("Ultimate"));
    assert_eq!(plan_of_code("team_pro_max").as_deref(), Some("Team Pro Max"));
    // 已经是人话的不动；切完什么都不剩的，原样交回。
    assert_eq!(plan_of_code("Pro").as_deref(), Some("Pro"));
    assert_eq!(plan_of_code("personal_").as_deref(), Some("personal_"));

    assert_eq!(plan_of(&json!({})), None);
    assert_eq!(plan_of(&json!({ "userType": "" })), None);
}

#[test]
fn a_captured_answer_reads_what_the_card_showed() {
    let body = envelope(CAPTURED);
    let snapshot = snapshot_from(&body, CAPTURED_AT).expect("a usage envelope");
    // 真实线路：代号是 personal_professional（读作 Pro），信封里没有档位名。
    assert_eq!(snapshot.plan.as_deref(), Some(PRO_PLAN));
    // 额度用尽：两个池都是 0%，用完的池照画。
    assert_eq!(keys(&snapshot.windows), ["credits", "addon"]);
    let [credits, add_on] = snapshot.windows.as_slice() else {
        panic!("two windows: {:?}", snapshot.windows);
    };
    assert_eq!((credits.used, credits.total), (Some(2000.0), Some(2000.0)));
    assert_eq!((add_on.used, add_on.total), (Some(2500.0), Some(2500.0)));
    assert_remaining(credits, 0.0);
    assert_remaining(add_on, 0.0);
    // 到期时刻写的是毫秒：1797091200000 = 2026-12-13 00:00（北京时间）。
    assert_eq!(credits.resets_at, Some(1_797_091_200));
    assert_eq!(add_on.resets_at, None);
    assert!(!credits.expiring && !add_on.expiring, "the real answer has no grants");
    // 信封里的 userId 就是账号 id。
    assert_eq!(
        identity_of(&body).and_then(|identity| identity.account_id).as_deref(),
        Some("u-20001")
    );
}

/// 订阅到期日只认 `expiresAt`：付费的是套餐到期时刻，免费版写 0（没有期限），企业账号
/// 的回答里没有这一项。真实那份与官方「套餐」接口的 `end_date` 是同一个值。
#[test]
fn the_subscription_end_is_the_plan_expiry_the_envelope_carries() {
    const USER_PLAN: &str = include_str!("../../../tests/fixtures/qoder-cn/user_plan_live.json");

    let paid = snapshot_from(&envelope(PAID), NOW).expect("a usage envelope");
    assert_eq!(paid.subscription_expires_at, Some(PLAN_EXPIRES_AT));

    // 毫秒写的到期时刻同样落成秒。
    let snake = snapshot_from(&envelope(SNAKE_CASE), NOW).expect("a usage envelope");
    assert_eq!(snake.subscription_expires_at, Some(PLAN_EXPIRES_AT));

    let free = snapshot_from(&envelope(FREE), NOW).expect("a usage envelope");
    assert_eq!(free.subscription_expires_at, None, "expiresAt 0 dates nothing");

    let enterprise = snapshot_from(&envelope(ENTERPRISE), NOW).expect("a usage envelope");
    assert_eq!(enterprise.subscription_expires_at, None);

    // 真实回答：1797091200000 = 2026-12-13 00:00（北京时间），与官方套餐接口同值。
    let captured = snapshot_from(&envelope(CAPTURED), CAPTURED_AT).expect("a usage envelope");
    let plan = envelope(USER_PLAN);
    let plan_end = plan.get("end_date").and_then(Value::as_i64).expect("end_date") / 1000;
    assert_eq!(captured.subscription_expires_at, Some(1_797_091_200));
    assert_eq!(captured.subscription_expires_at, Some(plan_end));
    // 套餐积分随套餐到期刷新：那一条窗口的重置时刻就是它。
    assert_eq!(captured.windows[0].resets_at, captured.subscription_expires_at);
}

#[test]
fn the_usage_envelope_names_the_account() {
    let identity = identity_of(&envelope(PAID)).expect("the envelope names its account");
    assert_eq!(identity.account_id.as_deref(), Some("u-10001"));
    assert_eq!(identity.display_name, None);
    assert_eq!(identity.email, None);
    assert_eq!(identity.plan, None);

    let snake = json!({ "displayMode": "qoder", "qoderUsage": { "user_id": "u-9" } });
    assert_eq!(
        identity_of(&snake).and_then(|identity| identity.account_id),
        Some("u-9".to_string())
    );
    let nameless = json!({ "displayMode": "qoder", "qoderUsage": { "userType": "personal_professional" } });
    assert!(identity_of(&nameless).is_none());
}

#[test]
fn anything_that_is_not_a_usage_envelope_is_unreadable() {
    for body in [
        json!({}),
        json!({ "displayMode": "team", "qoderUsage": {} }),
        json!({ "displayMode": 5 }),
        json!({ "displayMode": "qoder" }),
        json!({ "displayMode": "qoder", "qoderUsage": null }),
        json!({ "displayMode": "qoder", "qoderUsage": [] }),
        json!(null),
        json!("qoder"),
    ] {
        assert!(snapshot_from(&body, NOW).is_none(), "{body}");
    }
}

#[test]
fn a_dedicated_package_without_numbers_or_shape_is_skipped() {
    let windows = windows_with(json!({
        "dedicatedResourcePackages": [
            "not a package",
            { "id": "act-1", "name": "No numbers" },
            { "id": "act-2", "name": "Named package", "total": 100, "used": 40 },
            { "id": "act-3", "total": 100, "used": 40, "displayLabels": [
                { "dimension": "title", "value": "Label value" }
            ] },
            { "id": "act-4", "total": 100, "used": 0, "expiresAt": NOW },
            { "id": "act-5", "total": 0, "used": 0 }
        ]
    }));
    assert_eq!(keys(&windows), ["dedicated", "dedicated-2"]);
    // 标题的退路：i18n → 那条标签的 value → 包的 name → 固定名。
    assert_eq!(windows[0].label, "Named package");
    assert_eq!(windows[1].label, "Label value");
    // 到期时刻正好是现在：已经作废。上限是 0 的包也不是额度。

    let bare = windows_with(json!({
        "dedicated_resource_packages": [{ "total": 50, "remaining": 50 }]
    }));
    assert_eq!(keys(&bare), ["dedicated"]);
    assert_eq!(bare[0].label, "Dedicated credits");
    assert_eq!(bare[0].resets_at, None);
}

#[test]
fn the_title_label_prefers_english_names() {
    let title_with = |names: serde_json::Value| {
        package_title(&json!({
            "displayLabels": [{ "dimension": "Title", "value": "Fallback", "valueI18n": names }]
        }))
    };
    assert_eq!(
        title_with(json!({ "zh-CN": "德塔", "en-US": "Delta Credits", "en": "Delta" })),
        Some("Delta Credits".to_string())
    );
    assert_eq!(
        title_with(json!({ "zh-CN": "德塔", "en-GB": "Delta Credits" })),
        Some("Delta Credits".to_string())
    );
    // 没有英文：取按键名排序的第一项。
    assert_eq!(title_with(json!({ "zh-CN": "德塔", "ja-JP": "デルタ" })), Some("デルタ".to_string()));
    // i18n 里没有可用的文字：退回那条标签自己的 value。
    assert_eq!(title_with(json!({ "en-US": "  " })), Some("Fallback".to_string()));
    assert_eq!(title_with(json!({})), Some("Fallback".to_string()));
    assert_eq!(title_with(json!("not an object")), Some("Fallback".to_string()));

    // 没有 title 这条标签，或 displayLabels 不是数组：没有标题。
    assert_eq!(
        package_title(&json!({ "displayLabels": [{ "dimension": "subtitle", "value": "x" }] })),
        None
    );
    assert_eq!(package_title(&json!({ "displayLabels": "x" })), None);
    assert_eq!(package_title(&json!({})), None);
}

#[test]
fn unique_labels_number_only_the_repeats() {
    let taken = ["SOTA Credits".to_string(), "Bonus".to_string()];
    assert_eq!(unique_label("SOTA Credits", &taken), "SOTA Credits 2");
    assert_eq!(unique_label("Bonus", &taken), "Bonus 2");
    assert_eq!(unique_label("QBot", &taken), "QBot");
    let repeated = [
        "SOTA Credits".to_string(),
        "SOTA Credits 2".to_string(),
        "SOTA Credits 3".to_string(),
    ];
    assert_eq!(unique_label("SOTA Credits", &repeated), "SOTA Credits 4");
}
