//! 花掉一张重置卡：账号域里第二个改上游状态的日常动作（第一个是签到）。
//!
//! 只有用户点的那一下会花卡，没有后台自动花卡。哪一家能花、怎么问上游在 [`ResetCardDispatch`]：
//! 每家讲自己的接口与答复（[`codex`]、[`zcode`]），本模块只做编排与留档，照 [`crate::checkin`]
//! 那一套——令牌临近过期先换新（[`crate::live_tokens`]），花掉之后重读一遍额度
//! （`service::refresh_record_with`：令牌、身份、要重新登录的标记都由它处理），结果经
//! [`store::update`] 窄写。
//!
//! 上游的三种回绝（此刻没有可重置的额度、没有可用的卡、同一次请求已经花过）不是错误：卡没
//! 花，账号原样交回去。花掉了、之后的额度却没读回数字，也不算失败——卡已经花了，报错撤不回
//! 它：读数留在花之前的那一份，原因跟着结果走（`UseResetCardOutcome::note`），等下一次刷新
//! 跟上。

pub(crate) mod codex;
pub(crate) mod zcode;

use serde::{Deserialize, Serialize};

use crate::error::{AccountError, AccountResult};
use crate::live_tokens::Renew;
use crate::record::Account;
use crate::store;
use crate::usage::{Credentials, UsageOutcome};
use crate::usage::error::{UsageError, UsageResult};
use crate::{AccountView, Agent, agents};

/// 花哪一种卡：按它回满的窗口分，拼法同额度快照里 `ResetCardKind::key`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetCardWindow {
    /// 回满 5 小时窗口的卡（ZCode 的 `FIVE_HOUR`）。
    FiveHour,
    /// 回满周窗口的卡（ZCode 的 `WEEK`）。
    Week,
    /// 不分窗口的卡（Codex 只发一种，回满全部限额，后端自己挑下一张）。
    Any,
}

impl ResetCardWindow {
    /// 额度快照里那一类卡的 `key`：不分窗口的卡记的是空串。认不出的是 None，不猜。
    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim() {
            "five_hour" => Some(Self::FiveHour),
            "week" => Some(Self::Week),
            "" => Some(Self::Any),
            _ => None,
        }
    }
}

/// 一次花卡怎么收的场。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetCardResult {
    /// 花掉了一张，额度回满了。
    Spent,
    /// 上游收下了，但还没看到额度回满（处理是异步的）：下一次刷新会跟上。
    Unconfirmed,
    /// 此刻没有需要重置的额度，卡没花。
    NothingToReset,
    /// 没有可用的卡。
    NoCredit,
    /// 同一次请求已经花过一张了。
    AlreadyRedeemed,
}

impl From<SpendAnswer> for ResetCardResult {
    fn from(answer: SpendAnswer) -> Self {
        match answer {
            SpendAnswer::Spent => Self::Spent,
            SpendAnswer::Unconfirmed => Self::Unconfirmed,
            SpendAnswer::NothingToReset => Self::NothingToReset,
            SpendAnswer::NoCredit => Self::NoCredit,
            SpendAnswer::AlreadyRedeemed => Self::AlreadyRedeemed,
        }
    }
}

impl ResetCardResult {
    /// 上游有没有收下这张卡：收下了（或可能收下了）就要重读额度。
    fn may_have_spent(self) -> bool {
        matches!(self, Self::Spent | Self::Unconfirmed)
    }
}

/// 每家的花卡答复：除了「上游收下了」，其余都是不花卡的回绝。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpendAnswer {
    /// 上游收下了，而且看到了它的结果：限额回满了，或者状态表记上了这次使用。
    Spent,
    /// 上游收下了，但没等到它的结果（ZCode 的处理是异步的）。
    Unconfirmed,
    /// 此刻没有需要重置的额度。
    NothingToReset,
    /// 没有可用的卡。
    NoCredit,
    /// 同一次请求已经花过一张了。
    AlreadyRedeemed,
}

/// 花卡的结果与账号的新视图。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UseResetCardOutcome {
    pub account: AccountView,
    pub result: ResetCardResult,
    /// 卡花了、之后的额度重读却没读回数字时的原因（上游或网络的原话）；读回来了就没有这一项。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 花卡能力分派：只有一条，花掉一张回满指定窗口的卡。
pub(crate) struct ResetCardDispatch {
    /// 问上游花一张。不花卡的三种回绝各自是一种 [`SpendAnswer`]；问不到、登录被拒、答复
    /// 认不出都是错误，原话交给用户，不替上游断言这一张花没花。
    pub(crate) spend: fn(&Credentials, ResetCardWindow) -> UsageResult<SpendAnswer>,
}

/// The provider calls one spend runs with, as function pointers so tests can
/// stand in for a provider that is refusing or unavailable.
struct Provider {
    renew: Renew,
    spend: fn(&str, &Credentials, ResetCardWindow) -> UsageResult<SpendAnswer>,
    reread: fn(&str, &Credentials) -> Result<UsageOutcome, UsageError>,
}

const LIVE: Provider = Provider {
    renew: crate::oauth::refresh,
    spend: send,
    reread: crate::usage::read,
};

fn send(agent: &str, creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    (dispatched(agent)?.spend)(creds, window)
}

fn dispatched(agent: &str) -> UsageResult<ResetCardDispatch> {
    dispatch_for(agent).map_err(|_| UsageError::UnsupportedAgent(agent.to_string()))
}

fn dispatch_for(agent: &str) -> AccountResult<ResetCardDispatch> {
    agents::spec(Agent::from_id(agent)?)
        .reset_card
        .ok_or_else(|| AccountError::UnsupportedAgent(format!("{agent} cannot spend a reset card")))
}

/// 花掉这个账号的一张重置卡，回满 `window`，交回账号的新视图。
pub(crate) fn use_reset_card(
    id: &str,
    window: ResetCardWindow,
) -> AccountResult<UseResetCardOutcome> {
    use_reset_card_with(id, window, &LIVE)
}

fn use_reset_card_with(
    id: &str,
    window: ResetCardWindow,
    provider: &Provider,
) -> AccountResult<UseResetCardOutcome> {
    let mut stored = store::get(id)?;
    // 这一家不能花卡就在这里拒掉：一把令牌都还没换。
    dispatch_for(&stored.agent)?;
    let tokens = crate::live_tokens::renewed(id, &mut stored, provider.renew)?;
    let creds = Credentials {
        tokens,
        credential_kind: stored.credential_kind,
        account_id: stored.account_id.clone(),
        provider_state: stored.provider_state()?,
        needs_identity: false,
        // 花卡不读订阅到期；花完那次重读自己带上账号上已有的日期。
        subscription_expires_at: None,
    };
    let agent = stored.agent.clone();
    let answer = match (provider.spend)(&agent, &creds, window) {
        Ok(answer) => answer,
        Err(error) => {
            let classified = AccountError::from(error);
            if matches!(classified, AccountError::AuthRequired(_)) {
                crate::service::mark_requires_reauth(id)?;
                return Err(classified);
            }
            // 请求发出去了才失败的，这张卡花没花说不准：重读一遍再报错，别让卡上的张数
            // 停在花之前的。重读自己的失败不盖住原本的原因。
            if let Err(reread) = refresh_after_spend(id, provider) {
                tracing::debug!(
                    target: "accounts",
                    agent = %agent,
                    account = %id,
                    error = %reread,
                    "the quota was not re-read after a failed reset-card spend"
                );
            }
            return Err(classified);
        }
    };
    let result = ResetCardResult::from(answer);
    // 上游回绝了：卡没花，也不用重读，账号原样交回去。
    if !result.may_have_spent() {
        return Ok(UseResetCardOutcome {
            account: crate::service::view_for(&stored),
            result,
            note: None,
        });
    }
    match refresh_after_spend(id, provider) {
        Ok(updated) => {
            // 重读没读回数字（上游忙、答复认不出）：那一次读取留着上一次的读数、在快照上
            // 写了原因。卡上的数字因此还是花之前的，把原因带到结果里，界面好说一句。
            let note = updated
                .usage
                .as_ref()
                .and_then(|usage| usage.error.clone());
            Ok(UseResetCardOutcome {
                account: crate::service::view_for(&updated),
                result,
                note,
            })
        }
        Err(error) => {
            tracing::warn!(
                target: "accounts",
                agent = %agent,
                account = %id,
                result = ?result,
                error = %error,
                "a reset card was spent but the quota could not be re-read"
            );
            // 卡已经花了，重读失败不撤回它（走到这里的失败已经把该标的标了，比如登录
            // 被拒）：交回此刻的记录，原因跟着走。
            let current = store::get(id)?;
            Ok(UseResetCardOutcome {
                account: crate::service::view_for(&current),
                result,
                note: Some(error.to_string()),
            })
        }
    }
}

/// The read after a card was spent: the same one a refresh makes, so the card
/// shows the quota as it stands now and not as it stood before the card went.
fn refresh_after_spend(id: &str, provider: &Provider) -> AccountResult<Account> {
    crate::service::refresh_record_with(id, provider.renew, provider.reread)
}

#[cfg(test)]
mod mod_tests;
