//! 智能体顺序随界面初始化，账号记录和本机身份在同一次后台读取中返回。

use serde_json::Value;

use crate::pages::accounts::order::apply_agent_order;
use crate::pages::accounts::prefs::{sanitize_account_order, sanitize_agent_order};
use crate::pages::accounts::state::AccountsState;
use crate::pages::accounts::types as ui;
use crate::pages::accounts::types::OAuthModeOption;
use ss_accounts::{Agent, CheckInOutcome, CredentialKind, UsageUnit};

fn read_prefs() -> Value {
    let path = ss_core::infra::paths::config_dir().join("gui_prefs.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Value::Null;
    };
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn oauth_modes(agent: Agent) -> Option<Vec<OAuthModeOption>> {
    match agent {
        Agent::Kiro => Some(vec![
            OAuthModeOption {
                id: "portal".into(),
                label: "Kiro Portal".into(),
                option_key: Some("leg".into()),
                fields: Some(Vec::new()),
            },
            OAuthModeOption {
                id: "idc".into(),
                label: "AWS IdC".into(),
                option_key: Some("leg".into()),
                fields: Some(vec!["idcRegion".into(), "idcStartUrl".into()]),
            },
        ]),
        Agent::Zcode => Some(vec![
            OAuthModeOption {
                id: "zai".into(),
                label: "Z.ai".into(),
                option_key: Some("provider".into()),
                fields: Some(Vec::new()),
            },
            OAuthModeOption {
                id: "bigmodel".into(),
                label: "BigModel".into(),
                option_key: Some("provider".into()),
                fields: Some(Vec::new()),
            },
        ]),
        _ => None,
    }
}

fn agent_row(agent: Agent) -> ui::AgentRow {
    ui::AgentRow {
        id: agent.id().to_string(),
        display_name: agent.display_name().to_string(),
        supports_oauth: Some(agent.supports_oauth()),
        supports_api_key: Some(agent.supports_api_key()),
        local_source: Some(agent.local_source().to_string()),
        oauth_modes: oauth_modes(agent),
    }
}

fn usage_unit(unit: UsageUnit) -> ui::UsageUnit {
    match unit {
        UsageUnit::Percent => ui::UsageUnit::Percent,
        UsageUnit::Count => ui::UsageUnit::Count,
        UsageUnit::UsdCents => ui::UsageUnit::UsdCents,
    }
}

fn usage_window(w: &ss_accounts::UsageWindow) -> ui::UsageWindow {
    ui::UsageWindow {
        key: w.key.clone(),
        label: w.label.clone(),
        remaining_percent: f64::from(w.remaining_percent),
        used: w.used,
        total: w.total,
        unit: usage_unit(w.unit),
        resets_at: w.resets_at,
        starts_at: w.starts_at,
        expiring: w.expiring,
        disabled: w.disabled,
    }
}

fn usage_snapshot(u: &ss_accounts::UsageSnapshot) -> ui::UsageSnapshot {
    ui::UsageSnapshot {
        fetched_at: u.fetched_at,
        windows: u.windows.iter().map(usage_window).collect(),
        plan: u.plan.clone(),
        credits: u.credits.as_ref().map(|c| ui::Credits {
            label: c.label.clone(),
            remaining: c.remaining,
            unlimited: c.unlimited,
            unit: usage_unit(c.unit),
        }),
        reset_credits: u.reset_credits.map(|n| n as u32),
        reset_credits_expires_at: u.reset_credits_expires_at,
        reset_credit_kinds: u.reset_credit_kinds.as_ref().map(|kinds| {
            kinds
                .iter()
                .map(|k| ui::ResetCardKind {
                    key: k.key.clone(),
                    count: k.count as u32,
                    expires_at: k.expires_at,
                    expires_at_per_card: if k.expires_at_per_card.is_empty() {
                        None
                    } else {
                        Some(k.expires_at_per_card.clone())
                    },
                })
                .collect()
        }),
        error: u.error.clone(),
        action: u.action.as_ref().map(|a| ui::UsageAction {
            label: a.label.clone(),
            url: a.url.clone(),
        }),
        subscription_expires_at: u.subscription_expires_at,
        money_readings: if u.money_readings.is_empty() {
            None
        } else {
            Some(
                u.money_readings
                    .iter()
                    .map(|m| ui::MoneyReading {
                        key: m.key.clone(),
                        label: m.label.clone(),
                        amounts: m
                            .amounts
                            .iter()
                            .map(|a| ui::MoneyAmount {
                                amount: a.amount,
                                currency: a.currency.clone(),
                            })
                            .collect(),
                        count: m.count,
                    })
                    .collect(),
            )
        },
    }
}

fn check_in_state(c: &ss_accounts::CheckInState) -> ui::CheckInState {
    let outcome = match c.outcome {
        CheckInOutcome::Claimed => ui::CheckInOutcome::Claimed,
        CheckInOutcome::Done => ui::CheckInOutcome::Done,
        CheckInOutcome::NotYet => ui::CheckInOutcome::NotYet,
        CheckInOutcome::Unavailable => ui::CheckInOutcome::Unavailable,
        CheckInOutcome::Failed => ui::CheckInOutcome::Failed,
    };
    ui::CheckInState {
        outcome,
        at: c.at,
        credit: c.credit,
        ask_again_at: c.ask_again_at,
        message: c.message.clone(),
        streak: c.streak.map(|n| n as u32),
    }
}

pub fn account_view(a: &ss_accounts::AccountView) -> ui::AccountView {
    ui::AccountView {
        id: a.id.clone(),
        agent: a.agent.clone(),
        display_name: a.display_name.clone(),
        email: a.email.clone(),
        account_id: a.account_id.clone(),
        plan: a.plan.clone(),
        created_at: a.created_at,
        last_used_at: a.last_used_at,
        requires_reauth: a.requires_reauth,
        is_active: a.is_active,
        supports_switch: Some(a.supports_switch),
        usage: a.usage.as_ref().map(usage_snapshot),
        supports_check_in: Some(a.supports_check_in),
        supports_reset_card: Some(a.supports_reset_card),
        auto_check_in: Some(a.auto_check_in),
        check_in: a.check_in.as_ref().map(check_in_state),
        credential_kind: Some(credential_kind(a.credential_kind)),
    }
}

fn live_view(live: &ss_accounts::AgentLive) -> ui::AgentLive {
    ui::AgentLive {
        agent: live.agent.clone(),
        identity: live.identity.clone(),
        display_name: live.display_name.clone(),
        account_id: live.account_id.clone(),
        source: live.source.clone(),
    }
}

pub fn activate_outcome(outcome: &ss_accounts::ActivateOutcome) -> ui::ActivateOutcome {
    ui::ActivateOutcome {
        account: account_view(&outcome.account),
        previous: outcome.previous.clone(),
        target: outcome.target.clone(),
        client_restart: outcome
            .client_restart
            .as_ref()
            .map(|offer| ui::RestartOffer {
                agent: offer.agent.clone(),
                client: offer.client.clone(),
            }),
    }
}

pub fn restart_outcome(outcome: &ss_accounts::RestartOutcome) -> ui::RestartOutcome {
    ui::RestartOutcome {
        restarted: outcome.restarted,
        reapplied: outcome.reapplied,
        warning: outcome.warning.clone(),
    }
}

pub fn login_start(start: &ss_accounts::LoginStart) -> ui::LoginStart {
    ui::LoginStart {
        login_id: start.login_id.clone(),
        flow: match start.flow {
            ss_accounts::LoginFlow::LocalCallback => ui::LoginFlow::LocalCallback,
            ss_accounts::LoginFlow::RemotePoll => ui::LoginFlow::RemotePoll,
            ss_accounts::LoginFlow::SchemePaste => ui::LoginFlow::SchemePaste,
            ss_accounts::LoginFlow::Immediate => ui::LoginFlow::Immediate,
        },
        auth_url: start.auth_url.clone(),
        user_code: start.user_code.clone(),
        verification_uri: start.verification_uri.clone(),
        interval_secs: start.interval_secs,
        expires_at: start.expires_at,
    }
}

pub fn use_reset_card_outcome(
    outcome: &ss_accounts::UseResetCardOutcome,
) -> ui::UseResetCardOutcome {
    ui::UseResetCardOutcome {
        account: account_view(&outcome.account),
        result: match outcome.result {
            ss_accounts::ResetCardResult::Spent => ui::ResetCardResult::Spent,
            ss_accounts::ResetCardResult::Unconfirmed => ui::ResetCardResult::Unconfirmed,
            ss_accounts::ResetCardResult::NothingToReset => ui::ResetCardResult::NothingToReset,
            ss_accounts::ResetCardResult::NoCredit => ui::ResetCardResult::NoCredit,
            ss_accounts::ResetCardResult::AlreadyRedeemed => ui::ResetCardResult::AlreadyRedeemed,
        },
        note: outcome.note.clone(),
    }
}

/// 页面的池子 → 域层的池子。两个枚举一一对应。
pub(super) fn pool_source(source: ui::PoolSource) -> ss_accounts::PoolSource {
    match source {
        ui::PoolSource::CliProxyApi => ss_accounts::PoolSource::CliProxyApi,
        ui::PoolSource::Sub2Api => ss_accounts::PoolSource::Sub2Api,
    }
}

pub(super) fn pool_scan(scan: &ss_accounts::PoolScan) -> ui::PoolScan {
    let source = |source: ss_accounts::PoolSource| match source {
        ss_accounts::PoolSource::CliProxyApi => ui::PoolSource::CliProxyApi,
        ss_accounts::PoolSource::Sub2Api => ui::PoolSource::Sub2Api,
    };
    ui::PoolScan {
        source: source(scan.source),
        candidates: scan
            .candidates
            .iter()
            .map(|candidate| ui::PoolCandidate {
                key: candidate.key.clone(),
                source: source(candidate.source),
                agent: candidate.agent.clone(),
                label: candidate.label.clone(),
                plan: candidate.plan.clone(),
                credential_kind: credential_kind(candidate.credential_kind),
                already_imported: candidate.already_imported,
                origin: candidate.origin.clone(),
            })
            .collect(),
        skipped: scan
            .skipped
            .iter()
            .map(|skipped| ui::PoolSkipped {
                origin: skipped.origin.clone(),
                reason: match skipped.reason {
                    ss_accounts::PoolSkipReason::UnsupportedAgent => "unsupported-agent",
                    ss_accounts::PoolSkipReason::UnsupportedKind => "unsupported-kind",
                    ss_accounts::PoolSkipReason::Unreadable => "unreadable",
                }
                .to_string(),
                detail: skipped.detail.clone(),
            })
            .collect(),
    }
}

fn credential_kind(kind: CredentialKind) -> ui::CredentialKind {
    match kind {
        CredentialKind::OAuth => ui::CredentialKind::Oauth,
        CredentialKind::ApiKey => ui::CredentialKind::ApiKey,
    }
}

/// 首帧只装载顺序偏好与智能体名册。
pub(crate) fn initial_state() -> AccountsState {
    let mut state = AccountsState::default();
    let prefs = read_prefs();
    let order = sanitize_agent_order(&prefs["accounts_agent_order"]);
    let all_agents: Vec<ui::AgentRow> = Agent::supported().iter().copied().map(agent_row).collect();
    state.agents = apply_agent_order(&all_agents, &order);
    state.selected = state.agents.first().map(|row| row.id.clone());
    state.account_order = sanitize_account_order(&prefs["accounts_card_order"]);
    state.auto_refresh_interval = crate::pages::accounts::prefs::load_auto_refresh_ms();
    state
}

pub(super) struct Snapshot {
    pub accounts: Vec<ui::AccountView>,
    pub live: Vec<ui::AgentLive>,
}

pub(super) fn snapshot() -> Result<Snapshot, String> {
    let data = ss_accounts::list_with_live().map_err(|err| err.to_string())?;
    Ok(Snapshot {
        accounts: data.accounts.iter().map(account_view).collect(),
        live: data.live.iter().map(live_view).collect(),
    })
}

pub(super) fn reconcile_live() -> Result<Vec<ui::AgentLive>, String> {
    ss_accounts::reconcile()
        .map(|live| live.iter().map(live_view).collect())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Agent, agent_row};

    #[test]
    fn managed_account_rows_preserve_capabilities() {
        let profiles = ss_skills::agents::list_profile_specs();
        for agent in Agent::supported() {
            let row = agent_row(*agent);
            assert_eq!(row.id, agent.id());
            assert_eq!(row.display_name, agent.display_name());
            assert_eq!(row.supports_oauth, Some(agent.supports_oauth()));
            assert_eq!(row.supports_api_key, Some(agent.supports_api_key()));
            assert_eq!(row.local_source.as_deref(), Some(agent.local_source()));
            assert!(!agent.local_source().trim().is_empty(), "{}", row.id);
            assert!(
                ss_skills::agents::find_profile(&profiles, &row.id).is_ok(),
                "{}",
                row.id
            );
        }
    }
}
