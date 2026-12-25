//! 相等性、快照合并、补丁、upsert 与对账。

use std::collections::{HashMap, HashSet};

use crate::pages::accounts::display::is_serving;
use crate::pages::accounts::types::{AccountView, AgentLive, CredentialKind};

pub fn is_api_key(account: &AccountView) -> bool {
    account.credential_kind == Some(CredentialKind::ApiKey)
}

pub struct ReauthCopyKeys {
    pub needed: &'static str,
    pub action: &'static str,
}

pub fn reauth_copy_keys(account: &AccountView) -> ReauthCopyKeys {
    if is_api_key(account) {
        ReauthCopyKeys {
            needed: "accountsPage.reauthNeededApiKey",
            action: "accountsPage.rePasteApiKey",
        }
    } else {
        ReauthCopyKeys {
            needed: "accountsPage.reauthNeeded",
            action: "accountsPage.reauthorize",
        }
    }
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
/// 账号视图逐列比较（签到答案、自动开关、supportsResetCard 等归一比较）。
pub fn account_view_equal(a: &AccountView, b: &AccountView) -> bool {
    a.id == b.id
        && a.agent == b.agent
        && a.display_name == b.display_name
        && a.email == b.email
        && a.account_id == b.account_id
        && a.plan == b.plan
        && a.created_at == b.created_at
        && a.last_used_at == b.last_used_at
        && a.requires_reauth == b.requires_reauth
        && a.is_active == b.is_active
        && (a.supports_check_in == Some(true)) == (b.supports_check_in == Some(true))
        && (a.supports_reset_card == Some(true)) == (b.supports_reset_card == Some(true))
        && (a.supports_switch == Some(false)) == (b.supports_switch == Some(false))
        && (a.auto_check_in == Some(true)) == (b.auto_check_in == Some(true))
        && is_api_key(a) == is_api_key(b)
        && a.check_in == b.check_in
        && a.usage == b.usage
}

#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/accounts/equality.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn accounts_equal(a: &[AccountView], b: &[AccountView]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| account_view_equal(x, y))
}

#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/accounts/equality.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn live_equal(a: &[AgentLive], b: &[AgentLive]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.agent == y.agent
                && x.identity == y.identity
                && x.display_name == y.display_name
                && x.account_id == y.account_id
                && x.source == y.source
        })
}

#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/accounts/equality.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn merge_account_snapshots(prev: &[AccountView], next: &[AccountView]) -> Vec<AccountView> {
    if prev.is_empty() {
        return next.to_vec();
    }
    if accounts_equal(prev, next) {
        return prev.to_vec();
    }
    let prev_by_id: HashMap<&str, &AccountView> =
        prev.iter().map(|row| (row.id.as_str(), row)).collect();
    next.iter()
        .map(|row| match prev_by_id.get(row.id.as_str()) {
            Some(existing) if account_view_equal(existing, row) => (*existing).clone(),
            _ => row.clone(),
        })
        .collect()
}

#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/accounts/equality.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn apply_account_patches(
    rows: &[AccountView],
    patches: &[(String, AccountView)],
) -> Vec<AccountView> {
    rows.iter()
        .map(|row| match patches.iter().find(|(id, _)| id == &row.id) {
            Some((_, patch)) if !account_view_equal(row, patch) => patch.clone(),
            _ => row.clone(),
        })
        .collect()
}

pub fn upsert_account_row(rows: &[AccountView], created: &AccountView) -> Vec<AccountView> {
    let mut found = false;
    let mut next: Vec<AccountView> = rows
        .iter()
        .map(|row| {
            if row.id == created.id {
                found = true;
                created.clone()
            } else if created.is_active && row.agent == created.agent && row.is_active {
                let mut standby = row.clone();
                standby.is_active = false;
                standby
            } else {
                row.clone()
            }
        })
        .collect();
    if !found {
        next.push(created.clone());
    }
    next
}

pub fn upsert_live_from_account(
    live_rows: &[AgentLive],
    account: &AccountView,
    source: Option<&str>,
) -> Vec<AgentLive> {
    let existing_index = live_rows
        .iter()
        .position(|entry| entry.agent == account.agent);
    let existing = existing_index.map(|i| &live_rows[i]);
    let updated = AgentLive {
        agent: account.agent.clone(),
        identity: Some(
            account
                .email
                .clone()
                .or_else(|| account.account_id.clone())
                .unwrap_or_else(|| account.display_name.clone()),
        ),
        display_name: Some(account.display_name.clone()),
        account_id: Some(account.id.clone()),
        source: source
            .map(str::to_string)
            .or_else(|| existing.map(|e| e.source.clone()))
            .unwrap_or_else(|| "switch".to_string()),
    };
    let Some(index) = existing_index else {
        let mut next = live_rows.to_vec();
        next.push(updated);
        return next;
    };
    if let Some(existing) = existing
        && existing.identity == updated.identity
        && existing.display_name == updated.display_name
        && existing.account_id == updated.account_id
        && existing.source == updated.source
    {
        return live_rows.to_vec();
    }
    let mut next = live_rows.to_vec();
    next[index] = updated;
    next
}

pub fn order_accounts_serving_first<'a>(
    rows: &'a [AccountView],
    live_rows: &[AgentLive],
) -> Vec<&'a AccountView> {
    let live_by_agent: HashMap<&str, &AgentLive> = live_rows
        .iter()
        .map(|row| (row.agent.as_str(), row))
        .collect();
    let mut serving = Vec::new();
    let mut standby = Vec::new();
    for row in rows {
        if is_serving(row, live_by_agent.get(row.agent.as_str()).copied()) {
            serving.push(row);
        } else {
            standby.push(row);
        }
    }
    serving.extend(standby);
    serving
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
pub fn find_rolled_back_account_ids(
    prev_rows: &[AccountView],
    next_rows: &[AccountView],
) -> Vec<String> {
    if prev_rows.is_empty() || next_rows.is_empty() {
        return Vec::new();
    }
    let prev_by_id: HashMap<&str, &AccountView> =
        prev_rows.iter().map(|row| (row.id.as_str(), row)).collect();
    let mut rolled_back = Vec::new();
    for next_row in next_rows {
        let Some(prev_row) = prev_by_id.get(next_row.id.as_str()) else {
            continue;
        };
        let prev_fetched = prev_row.usage.as_ref().map(|u| u.fetched_at);
        let next_fetched = next_row.usage.as_ref().map(|u| u.fetched_at).unwrap_or(0);
        let error_cleared = !prev_row
            .usage
            .as_ref()
            .and_then(|u| u.error.as_deref())
            .unwrap_or("")
            .is_empty()
            && next_row
                .usage
                .as_ref()
                .and_then(|u| u.error.as_deref())
                .unwrap_or("")
                .is_empty();
        if prev_fetched.is_some_and(|f| f > next_fetched) || error_cleared {
            rolled_back.push(next_row.id.clone());
        }
    }
    rolled_back
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
pub fn take_next_distinct_agent_account(
    queue: &mut Vec<AccountView>,
    in_flight_agents: &HashSet<String>,
) -> Option<AccountView> {
    let index = queue
        .iter()
        .position(|candidate| !in_flight_agents.contains(&candidate.agent))?;
    Some(queue.remove(index))
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
pub fn with_requires_reauth(rows: &[AccountView], account_id: &str) -> Option<AccountView> {
    let row = rows.iter().find(|entry| entry.id == account_id)?;
    if row.requires_reauth {
        return None;
    }
    let mut next = row.clone();
    next.requires_reauth = true;
    Some(next)
}

#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/accounts/equality.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn counts_equal(
    a: &std::collections::BTreeMap<String, i64>,
    b: &std::collections::BTreeMap<String, i64>,
) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::accounts::types::UsageSnapshot;

    fn acct(id: &str, agent: &str, active: bool) -> AccountView {
        AccountView {
            id: id.into(),
            agent: agent.into(),
            is_active: active,
            ..Default::default()
        }
    }

    #[test]
    fn account_view_equal_normalizes_optional_true_flags() {
        let a = AccountView {
            supports_check_in: Some(false),
            ..Default::default()
        };
        let b = AccountView::default();
        assert!(account_view_equal(&a, &b));
        let c = AccountView {
            supports_switch: Some(false),
            ..Default::default()
        };
        assert!(!account_view_equal(&c, &b));
        assert!(!account_view_equal(
            &acct("a", "x", true),
            &acct("a", "x", false)
        ));
        assert!(!is_api_key(&a));
    }

    #[test]
    fn upsert_account_row_deactivates_same_agent() {
        let rows = vec![acct("a", "claude", true), acct("b", "other", true)];
        let created = acct("c", "claude", true);
        let next = upsert_account_row(&rows, &created);
        assert_eq!(next.len(), 3);
        assert!(!next[0].is_active);
        let replanned = upsert_account_row(&rows, &acct("a", "claude", true));
        assert!(replanned[0].is_active);
    }

    #[test]
    fn live_upsert_and_serving_order() {
        let account = AccountView {
            id: "1".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            ..Default::default()
        };
        let live = upsert_live_from_account(&[], &account, None);
        assert_eq!(live[0].source, "switch");
        assert_eq!(live[0].identity.as_deref(), Some("Alice"));
        assert_eq!(live, upsert_live_from_account(&live, &account, None));
        let rows = vec![acct("other", "codex", false), acct("1", "claude", false)];
        let ordered = order_accounts_serving_first(&rows, &live);
        assert_eq!(ordered[0].id, "1");
    }

    #[test]
    fn rolled_back_and_queue_helpers() {
        let prev = vec![AccountView {
            id: "1".into(),
            usage: Some(UsageSnapshot {
                fetched_at: 100,
                error: Some("e".into()),
                ..Default::default()
            }),
            ..Default::default()
        }];
        let next = vec![AccountView {
            id: "1".into(),
            usage: Some(UsageSnapshot {
                fetched_at: 50,
                ..Default::default()
            }),
            ..Default::default()
        }];
        assert_eq!(
            find_rolled_back_account_ids(&prev, &next),
            vec!["1".to_string()]
        );
        let mut queue = vec![acct("a", "claude", false), acct("b", "codex", false)];
        let queue_before = queue.clone();
        let in_flight: HashSet<String> = ["claude".to_string()].into_iter().collect();
        assert_eq!(
            take_next_distinct_agent_account(&mut queue, &in_flight)
                .unwrap()
                .id,
            "b"
        );
        assert!(
            with_requires_reauth(&queue_before, "b")
                .unwrap()
                .requires_reauth
        );
    }
}
