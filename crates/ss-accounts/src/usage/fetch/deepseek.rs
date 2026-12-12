//! DeepSeek 额度：开放平台的钱包余额与花费。
//!
//! ```text
//! GET https://platform.deepseek.com/api/v0/users/get_user_summary
//!   -> {normal_wallets: [{currency, balance, token_estimation}],
//!       bonus_wallets: [同形],
//!       total_costs: [{currency, amount}]}
//! GET https://platform.deepseek.com/api/v0/usage/by_api_key/cost?start=&end=&tz=
//!   -> {data: [{currency, series, function_series}]}     近 30 天的花费，按 API Key × 模型 × 天
//! GET https://platform.deepseek.com/api/v0/usage/by_api_key/amount?start=&end=&tz=
//!   -> {series, function_series}                         同一段的请求数与工具调用数
//! GET https://platform.deepseek.com/auth-api/v0/users/current      只在账号还缺身份时读
//! ```
//!
//! 没有套餐、没有周期窗口：账户里的是钱。卡片上是三行金额读数（[`MoneyReading`]）：
//! 「充值余额 / 赠金余额」（两个钱包；官方把两者分开算，赠金不计入充值余额）、「累计消费」
//! （`total_costs`）、「近 30 天花费与请求数」（用量接口）。余额没有上限，所以不造百分比、
//! 不进窗口，卡上没有进度条。令牌估算（`token_estimation`）官方客户端不读，这里也不读。
//!
//! 钱包与累计消费按币种各出一套，币种按钱包数组里先出现的排（只有 `CNY`、`USD`；真实账号
//! 只见过单币种）。两个钱包数组都空着就不出钱包这一行。钱包数组缺了、哪一项读不出，整次
//! 读取读不出（`Unreadable`）——不拿剩下的凑一个数；累计消费读不出只是不出那一行。
//!
//! 「近 30 天」是平台网页端同名预设的同一段：本机时区的今天与之前 29 天，整日到明天零点
//! （[`recent_window`]）。用量接口一次最多查 31 天，所以每次读取都现问；问不到只是不出这一
//! 行——余额读得到，令牌就是好的。花费是全部 API Key × 模型的每日花费之和，计费的工具调用
//! （`function_series`）一起算；请求数是模型请求数（`REQUEST`）加工具调用数
//! （`FUNCTION_CALL`）。
//!
//! 回答的信封与三态分法是信封模块那张表（[`deepseek::data_of`]）：带令牌的请求回 401，
//! 或 2xx 里顶层 `code` 是 40003，都是登录失效；429 与 5xx 是对端忙（网关拦下脚本 UA
//! 时回的 429 页面也是它）。请求头是 [`deepseek::account_headers`]：只带 `x-dsh-auth-token`。

use serde_json::Value;

use crate::oauth::agents::deepseek;
use crate::oauth::Identity;
use crate::usage::credentials::{Credentials, UsageOutcome};
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::{MoneyAmount, MoneyReading, UsageSnapshot};

use super::parse;

const SUMMARY_LABEL: &str = "DeepSeek get_user_summary";
const PROFILE_LABEL: &str = "DeepSeek users/current";
const COST_LABEL: &str = "DeepSeek usage/by_api_key/cost";
const AMOUNT_LABEL: &str = "DeepSeek usage/by_api_key/amount";

const COST_PATH: &str = "/api/v0/usage/by_api_key/cost";
const AMOUNT_PATH: &str = "/api/v0/usage/by_api_key/amount";

/// 「近 30 天」有多少个整天。
const RECENT_DAYS: i64 = 30;
const DAY: i64 = 86_400;

/// 三行读数的 key：页面按它换成自己的叫法。
const WALLET_KEY: &str = "wallets";
const TOTAL_SPEND_KEY: &str = "total_spend";
const RECENT_SPEND_KEY: &str = "recent_spend";
/// 页面不认 key 时用的叫法。
const WALLET_LABEL: &str = "Top-up / bonus balance";
const TOTAL_SPEND_LABEL: &str = "Total spent";
const RECENT_SPEND_LABEL: &str = "Spent / requests, last 30 days";

/// 一个币种的一个数（余额、花费）。
type Wallet = (&'static str, f64);

/// Read the DeepSeek balance and spend for one account.
pub fn fetch(creds: &Credentials) -> UsageResult<UsageOutcome> {
    // 账号令牌不过期：读之前没有可刷新的东西，`tokens_for_read` 原样交回。
    let reading = super::tokens_for_read(deepseek::AGENT_ID, creds)?;
    let access_token = reading.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(UsageError::AuthRequired(
            deepseek::NO_TOKEN_MESSAGE.to_string(),
        ));
    }
    let headers = deepseek::account_headers(access_token);
    let now = super::unix_now();
    let summary = get(SUMMARY_LABEL, deepseek::SUMMARY_PATH, &headers)?;
    // 账号还缺身份（粘贴进来的令牌、登录时没读到资料）才多问一次；读到过就不再问。
    let profile = creds
        .needs_identity
        .then(|| get(PROFILE_LABEL, deepseek::PROFILE_PATH, &headers));
    let recent = recent(&headers, recent_window(now, local_offset(now)));
    let (money_readings, identity) = read(summary, &recent, profile)?;
    Ok(UsageOutcome {
        snapshot: UsageSnapshot {
            fetched_at: now,
            money_readings,
            ..UsageSnapshot::default()
        },
        tokens: reading.tokens,
        provider_state: reading.provider_state,
        identity,
    })
}

/// 钱包回答、近 30 天与资料怎么落成读数：钱包与花费是读数的全部，资料只是顺手补上的身份。
/// 资料读不到不影响读数——钱包读得到，令牌就是好的。
fn read(
    summary: Value,
    recent: &[RecentSpend],
    profile: Option<UsageResult<Value>>,
) -> UsageResult<(Vec<MoneyReading>, Option<Identity>)> {
    let money_readings = money_readings(&summary, recent)?;
    let identity = match profile {
        Some(Ok(user)) => deepseek::identity_of(&user),
        Some(Err(error)) => {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "DeepSeek users/current is unreadable; the account stays as it was named"
            );
            None
        }
        None => None,
    };
    Ok((money_readings, identity))
}

/// 钱包与累计消费怎么落成读数，近 30 天那几行接在后面。钱包是必须读得到的部分：数组不在、
/// 哪一项读不出，都是整次读不出（`Unreadable`）——不拿剩下的凑一个数。一个钱包都没有时
/// 钱包那一行不出，累计消费照出；钱包、累计消费、近 30 天的花单都没有时才是空的。
///
/// 每种币种先出钱包那一行（充值余额、赠金余额），上游给了它的累计消费就再出一行；近 30
/// 天的花单有几种币种就出几行。
pub(crate) fn money_readings(
    data: &Value,
    recent: &[RecentSpend],
) -> UsageResult<Vec<MoneyReading>> {
    let normal = wallets(data, "normal_wallets")?;
    let bonus = wallets(data, "bonus_wallets")?;
    let costs = costs(data);
    let costs = costs.as_deref().unwrap_or(&[]);
    let mut readings: Vec<MoneyReading> = Vec::new();
    // 币种按先出现的排：两个钱包数组里先出现的在前，只有累计消费才有的币种接在后面。
    let mut currencies: Vec<&'static str> = Vec::new();
    for &(currency, _) in normal.iter().chain(bonus.iter()).chain(costs.iter()) {
        if currencies.contains(&currency) {
            continue;
        }
        currencies.push(currency);
        if listed(&normal, currency) || listed(&bonus, currency) {
            readings.push(line(
                WALLET_KEY,
                WALLET_LABEL,
                [
                    (held(&normal, currency), currency),
                    (held(&bonus, currency), currency),
                ],
                None,
            ));
        }
        if let Some((_, spent)) = costs.iter().find(|(seen, _)| *seen == currency) {
            readings.push(line(
                TOTAL_SPEND_KEY,
                TOTAL_SPEND_LABEL,
                [(*spent, currency)],
                None,
            ));
        }
    }
    for spend in recent {
        readings.push(line(
            RECENT_SPEND_KEY,
            RECENT_SPEND_LABEL,
            [(spend.cost, spend.currency)],
            spend.calls,
        ));
    }
    Ok(readings)
}

/// 一行读数：`amounts` 依次是这一行上的几笔钱。
fn line(
    key: &str,
    label: &str,
    amounts: impl IntoIterator<Item = (f64, &'static str)>,
    count: Option<u64>,
) -> MoneyReading {
    MoneyReading {
        key: key.to_string(),
        label: label.to_string(),
        amounts: amounts
            .into_iter()
            .map(|(amount, currency)| MoneyAmount {
                amount,
                currency: currency.to_string(),
            })
            .collect(),
        count,
    }
}

/// 这种币种在这个钱包数组里有没有钱包。
fn listed(wallets: &[Wallet], currency: &str) -> bool {
    wallets.iter().any(|(seen, _)| *seen == currency)
}

/// 这种币种在这个钱包数组里一共有多少；数组里没有它的钱包就是 0。
fn held(wallets: &[Wallet], currency: &str) -> f64 {
    wallets
        .iter()
        .filter(|(seen, _)| *seen == currency)
        .map(|(_, amount)| amount)
        .sum()
}

/// 累计消费（`total_costs`）：每一项是 `{currency, amount}`，同一种币种可能不止一项，加起来。
/// 读不出是 `None`：只是不出这一行，不影响钱包。
fn costs(data: &Value) -> Option<Vec<Wallet>> {
    let mut costs: Vec<Wallet> = Vec::new();
    for item in data.get("total_costs")?.as_array()? {
        let currency = currency_of(item.get("currency"))?;
        let amount = item.get("amount").and_then(decimal)?;
        match costs.iter_mut().find(|(seen, _)| *seen == currency) {
            Some((_, total)) => *total += amount,
            None => costs.push((currency, amount)),
        }
    }
    Some(costs)
}

/// 一种币种近 30 天的花费，与它背后的请求数。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RecentSpend {
    pub(crate) currency: &'static str,
    pub(crate) cost: f64,
    /// 请求数不分币种，只记在平台给的第一种币种那一行上。
    pub(crate) calls: Option<u64>,
}

/// 一段按整日取的区间：Unix 秒的起（含）与止（不含），和报给平台的时区偏移（秒）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Window {
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) tz: i64,
}

/// 平台网页端「近 30 天」预设的区间：`utc_offset` 那个时区里 `now` 所在的今天与之前
/// [`RECENT_DAYS`] − 1 天，从第一天零点到明天零点。
pub(crate) fn recent_window(now: i64, utc_offset: i64) -> Window {
    let midnight = (now + utc_offset).div_euclid(DAY) * DAY;
    Window {
        start: midnight - (RECENT_DAYS - 1) * DAY - utc_offset,
        end: midnight + DAY - utc_offset,
        tz: utc_offset,
    }
}

/// 这台机器此刻离 UTC 多少秒：区间按它的时区取整日。
fn local_offset(now: i64) -> i64 {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(now, 0)
        .single()
        .map_or(0, |at| i64::from(at.offset().local_minus_utc()))
}

/// 近 30 天那几行：花费与请求数两次请求都要读得到才有。
fn recent(headers: &[(&str, String)], window: Window) -> Vec<RecentSpend> {
    let query = format!("?start={}&end={}&tz={}", window.start, window.end, window.tz);
    recent_rows(ask_recent(headers, &query))
}

fn ask_recent(headers: &[(&str, String)], query: &str) -> UsageResult<Vec<RecentSpend>> {
    let cost = get(COST_LABEL, &format!("{COST_PATH}{query}"), headers)?;
    let amount = get(AMOUNT_LABEL, &format!("{AMOUNT_PATH}{query}"), headers)?;
    recent_of(&cost, &amount)
}

/// 用量读不到就没有这几行——余额读得到，令牌就是好的，所以只记一笔，不让整次读取失败。
fn recent_rows(lines: UsageResult<Vec<RecentSpend>>) -> Vec<RecentSpend> {
    match lines {
        Ok(lines) => lines,
        Err(error) => {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "DeepSeek usage is unreadable; the recent month is left out"
            );
            Vec::new()
        }
    }
}

/// 两份用量回答怎么落成近 30 天那几行：平台给了哪几种币种的花单就有几行，顺序照它给的。
/// 哪一份读不出都是整段读不出。
pub(crate) fn recent_of(cost: &Value, amount: &Value) -> UsageResult<Vec<RecentSpend>> {
    let calls = call_count(amount)?;
    let rows = cost
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| unreadable(COST_LABEL, "the reply carries no data array"))?;
    let mut spend = Vec::new();
    for (position, row) in rows.iter().enumerate() {
        // 用量行里带着 API Key 的身份字段：读不出的那一句只说读不出什么，不回显这一行。
        let currency = currency_of(row.get("currency"))
            .ok_or_else(|| unreadable(COST_LABEL, "a data entry does not name its currency"))?;
        let mut total = 0.0;
        // 花费是每一格的和：模型（series）与计费的工具调用（function_series）都算。
        for group in ["series", "function_series"] {
            let series = row.get(group).and_then(Value::as_array).ok_or_else(|| {
                unreadable(
                    COST_LABEL,
                    format!("a {currency} entry carries no {group} array"),
                )
            })?;
            for series in series {
                let buckets = series.get("buckets").and_then(Value::as_array).ok_or_else(|| {
                    unreadable(COST_LABEL, "a series carries no buckets array")
                })?;
                for bucket in buckets {
                    let value = bucket.get("cost").and_then(decimal).ok_or_else(|| {
                        unreadable(
                            COST_LABEL,
                            format!("a {currency} bucket does not carry a decimal cost"),
                        )
                    })?;
                    total += value;
                }
            }
        }
        spend.push(RecentSpend {
            currency,
            cost: total,
            calls: (position == 0).then_some(calls),
        });
    }
    Ok(spend)
}

/// 请求数：模型请求数（`series` 的 `REQUEST`）加计费的工具调用数（`function_series` 的
/// `FUNCTION_CALL`）。哪一格不是数都是整段读不出。
fn call_count(amount: &Value) -> UsageResult<u64> {
    fn sum(amount: &Value, group: &str, field: &str) -> UsageResult<u64> {
        let series = amount
            .get(group)
            .and_then(Value::as_array)
            .ok_or_else(|| unreadable(AMOUNT_LABEL, format!("the reply carries no {group} array")))?;
        let mut total = 0_u64;
        for series in series {
            let buckets = series.get("buckets").and_then(Value::as_array).ok_or_else(|| {
                unreadable(AMOUNT_LABEL, "a series carries no buckets array")
            })?;
            for bucket in buckets {
                let count = bucket
                    .get("usage")
                    .and_then(|usage| usage.get(field))
                    .and_then(Value::as_u64)
                    .ok_or_else(|| {
                        unreadable(
                            AMOUNT_LABEL,
                            format!("a {group} bucket does not carry {field}"),
                        )
                    })?;
                total = total.saturating_add(count);
            }
        }
        Ok(total)
    }
    Ok(sum(amount, "series", "REQUEST")?
        .saturating_add(sum(amount, "function_series", "FUNCTION_CALL")?))
}

/// 余额读不出来：报的是这一个端点的名字和读不出的那一项，不换成别的说法。
fn unreadable(label: &str, detail: impl std::fmt::Display) -> UsageError {
    UsageError::Unreadable(format!("{label}: {detail}"))
}

/// 一个钱包数组：每一项是 `{currency, balance}`，读不出的那一项说出是哪一项。
fn wallets(data: &Value, key: &str) -> UsageResult<Vec<Wallet>> {
    let items = data
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| unreadable(SUMMARY_LABEL, format!("the reply carries no {key} array")))?;
    items.iter().map(|item| wallet(item, key)).collect()
}

fn wallet(item: &Value, key: &str) -> UsageResult<Wallet> {
    let currency = currency_of(item.get("currency")).ok_or_else(|| {
        unreadable(
            SUMMARY_LABEL,
            format!(
                "a {key} entry does not name its currency: {}",
                parse::snippet(&item.to_string())
            ),
        )
    })?;
    let amount = item.get("balance").and_then(decimal).ok_or_else(|| {
        unreadable(
            SUMMARY_LABEL,
            format!(
                "a {key} {currency} entry does not carry a decimal balance: {}",
                parse::snippet(&item.to_string())
            ),
        )
    })?;
    Ok((currency, amount))
}

/// 钱包与花费的币种：官方客户端只认这两种，别的名字读不出。
fn currency_of(value: Option<&Value>) -> Option<&'static str> {
    match value.and_then(Value::as_str) {
        Some("CNY") => Some("CNY"),
        Some("USD") => Some("USD"),
        _ => None,
    }
}

/// 钱包里的一个数：官方客户端只认十进制字符串（`"1.6608451600000000"`）。JSON 数字、
/// 空白、`NaN`、`inf` 都不算。
fn decimal(value: &Value) -> Option<f64> {
    let text = value.as_str()?;
    let amount = text.parse::<f64>().ok()?;
    amount.is_finite().then_some(amount)
}

/// 一次带账号的请求：地址是平台来源加路径，请求头只带令牌。
fn get(label: &str, path: &str, headers: &[(&str, String)]) -> UsageResult<Value> {
    let url = format!("{}{path}", deepseek::PLATFORM_ORIGIN);
    let answer = super::http_get(label, &url, headers)?;
    data_of(label, &answer)
}

/// 一次回答的 `data`：信封与三态分法交给信封模块那张表，只把错误换成额度的类型。
fn data_of(label: &str, answer: &super::Answer) -> UsageResult<Value> {
    deepseek::data_of(
        label,
        &deepseek::decode(answer.status, &answer.body),
        true,
    )
    .map_err(super::provider_error)
}

#[cfg(test)]
#[path = "deepseek_tests.rs"]
mod deepseek_tests;
