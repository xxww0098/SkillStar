//! Qoder CN 的签到：每天 10:00（北京时间）刷新一份 100 积分的领取活动。
//!
//! `GET https://openapi.qoder.com.cn/sash/api/v1/me/campaigns` 列出账号的活动（官方 CLI 的
//! `campaigns.list` 读的是同一个接口），其中 `actionType` 为 `CLAIM_BENEFIT` 的那条是签到：
//! `startAt` 开场、`endAt` 收场（今天的这一条到次日 09:59），`claimStatus` 说它还没领
//! （`CLAIMABLE`）还是已经领了（`CLAIMED`），`benefit.amount` 是领到的积分。领取是
//! `POST …/me/campaigns/{campaignId}/claim`，体是 `{}`，成功时 `status` 为 `CLAIMED`。
//!
//! 列表的形状 2026-12-06 在真实账号（Pro）上核对过，原样钉在 fixture `campaigns.json` 里：
//! 顶层的 `claimable`，以及另外两条 `VIEW_DETAILS` 活动的 `CLAIMABLE`，都与签到无关，只认
//! `CLAIM_BENEFIT` 那条。领取的回答还没有实测，读法照 magpie 的插件：`status` 可能包在
//! `data` 里，积分取回答里的 `benefit.amount`，没有再取活动的。
//!
//! 判读都是纯函数，fixture 驱动，不打网络。

use serde_json::{Value, json};

use crate::oauth::agents::qoder_cn;
use crate::usage::credentials::Credentials;
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::fetch::{self, parse};

use super::{CheckInOffer, CheckInStatus};

const LABEL: &str = "qoder cn me/campaigns";
const CAMPAIGNS_PATH: &str = "/sash/api/v1/me/campaigns";
/// 上游给签到活动的类型：其余（`VIEW_DETAILS` 之类）是别的运营活动。
const DAILY_ACTION: &str = "CLAIM_BENEFIT";
const CLAIMABLE: &str = "CLAIMABLE";
const CLAIMED: &str = "CLAIMED";

/// Read where today's check-in stands.
pub(crate) fn status(creds: &Credentials) -> UsageResult<CheckInStatus> {
    let answer = fetch::http_get(LABEL, &campaigns_url(), &headers(creds)?)?;
    read_status(answer.status, &answer.body, fetch::unix_now())
}

/// Claim one allowance, and return what the claim says it gave.
pub(crate) fn claim(creds: &Credentials, offer: &CheckInOffer) -> UsageResult<Option<f64>> {
    // 活动号进的是路径：放不进路径的字符就不是上游给的活动号。
    if offer.id.is_empty()
        || !offer
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(UsageError::Unreadable(format!(
            "{LABEL}: the campaign id cannot go into a URL"
        )));
    }
    let url = format!("{}/{}/claim", campaigns_url(), offer.id);
    let answer = fetch::http_post_json(LABEL, &url, &headers(creds)?, &json!({}))?;
    read_claim(answer.status, &answer.body)
}

fn campaigns_url() -> String {
    format!("{}{CAMPAIGNS_PATH}", qoder_cn::OPENAPI_BASE_URL)
}

/// The same headers a quota read sends; without a device token there is
/// nothing to ask with.
fn headers(creds: &Credentials) -> UsageResult<[(&'static str, String); 3]> {
    let access_token = creds.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(UsageError::AuthRequired(
            fetch::qoder_cn::NO_TOKEN_MESSAGE.to_string(),
        ));
    }
    Ok(fetch::qoder_cn::headers(access_token))
}

/// One campaign listing into today's status. A non-2xx answer goes through
/// the crate's three-way classification; a 2xx one must list campaigns.
pub(crate) fn read_status(status: u16, body: &str, now: i64) -> UsageResult<CheckInStatus> {
    if !(200..300).contains(&status) {
        return Err(fetch::classify_status(LABEL, status, body));
    }
    let value: Value = serde_json::from_str(body).map_err(|error| {
        unreadable(format!("cannot parse the campaign list: {error}"), body)
    })?;
    let campaigns = value
        .get("campaigns")
        .and_then(Value::as_array)
        .ok_or_else(|| unreadable("the reply lists no campaigns".to_string(), body))?;
    Ok(today(campaigns, now))
}

/// The day's check-in as the listing tells it: an open campaign that can be
/// claimed wins, then one already claimed, then one not open yet (the earliest
/// it announced). `Unavailable` when the account has no check-in campaign.
pub(crate) fn today(campaigns: &[Value], now: i64) -> CheckInStatus {
    let daily: Vec<&Value> = campaigns
        .iter()
        .filter(|campaign| action_type(campaign).as_deref() == Some(DAILY_ACTION))
        .collect();
    if daily.is_empty() {
        return CheckInStatus::Unavailable;
    }
    // 同时的几条里先取最早收场的那条。
    let open_earliest = |claim_status: &str| {
        daily
            .iter()
            .filter(|campaign| {
                active(campaign, now) && claim_status_of(campaign).as_deref() == Some(claim_status)
            })
            .filter_map(|campaign| offer_of(campaign))
            .min_by_key(|offer| offer.end_at.unwrap_or(i64::MAX))
    };
    if let Some(offer) = open_earliest(CLAIMABLE) {
        return CheckInStatus::Claimable(offer);
    }
    if let Some(offer) = open_earliest(CLAIMED) {
        return CheckInStatus::Claimed(offer);
    }
    CheckInStatus::NotYet {
        opens_at: daily
            .iter()
            .filter_map(|campaign| parse::epoch_seconds(campaign.get("startAt")))
            .filter(|at| *at > now)
            .min(),
    }
}

/// Open from its start up to (not including) its end. A bound the listing
/// leaves out does not limit it.
fn active(campaign: &Value, now: i64) -> bool {
    let start = parse::epoch_seconds(campaign.get("startAt"));
    let end = parse::epoch_seconds(campaign.get("endAt"));
    start.is_none_or(|at| at <= now) && end.is_none_or(|at| now < at)
}

fn action_type(campaign: &Value) -> Option<String> {
    parse::text_in(campaign, &["actionType"])
}

fn claim_status_of(campaign: &Value) -> Option<String> {
    parse::text_in(campaign, &["claimStatus"])
}

/// The allowance a campaign offers, when it has an id a claim can be posted
/// to.
fn offer_of(campaign: &Value) -> Option<CheckInOffer> {
    Some(CheckInOffer {
        id: parse::text_in(campaign, &["campaignId"])?,
        end_at: parse::epoch_seconds(campaign.get("endAt")),
        credit: parse::number_at(campaign, "/benefit/amount").filter(|amount| *amount >= 0.0),
        // 活动列表里没有连签这一说：不替它数。
        streak: None,
    })
}

/// One claim answer. A non-2xx answer goes through the three-way
/// classification; a 2xx one must say `CLAIMED`, and then says what it gave.
pub(crate) fn read_claim(status: u16, body: &str) -> UsageResult<Option<f64>> {
    if !(200..300).contains(&status) {
        return Err(fetch::classify_status(LABEL, status, body));
    }
    let value: Value = serde_json::from_str(body)
        .map_err(|error| unreadable(format!("cannot parse the claim answer: {error}"), body))?;
    let claim = value.get("data").filter(|data| data.is_object()).unwrap_or(&value);
    if parse::text_in(claim, &["status"]).as_deref() != Some(CLAIMED) {
        return Err(unreadable("the claim was not accepted".to_string(), body));
    }
    Ok(parse::number_at(claim, "/benefit/amount").filter(|amount| *amount > 0.0))
}

fn unreadable(what: String, body: &str) -> UsageError {
    UsageError::Unreadable(format!("{LABEL}: {what}: {}", parse::snippet(body)))
}

#[cfg(test)]
#[path = "qoder_cn_tests.rs"]
mod qoder_cn_tests;
