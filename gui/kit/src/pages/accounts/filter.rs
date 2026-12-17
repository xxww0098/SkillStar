//! AccountFilter / AccountSortBy / filterAndSortAccounts。

use crate::pages::accounts::display::{PlanKind, overall_quota, plan_kind, plan_of};
use crate::pages::accounts::order::{apply_account_order, has_active_account_order};
use crate::pages::accounts::types::AccountView;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountFilter {
    #[default]
    All,
    Ultra,
    Pro,
    Plus,
    Lite,
    Team,
    Enterprise,
    Free,
    Reauth,
    Error,
}

impl AccountFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Ultra => "ultra",
            Self::Pro => "pro",
            Self::Plus => "plus",
            Self::Lite => "lite",
            Self::Team => "team",
            Self::Enterprise => "enterprise",
            Self::Free => "free",
            Self::Reauth => "reauth",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountSortBy {
    #[default]
    Default,
    Quota,
    LastUsed,
    CreatedAt,
}

impl AccountSortBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Quota => "quota",
            Self::LastUsed => "last_used",
            Self::CreatedAt => "created_at",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortDirection {
    #[default]
    Desc,
    Asc,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountViewMode {
    #[default]
    Compact,
    List,
    Grid,
}

impl AccountViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::List => "list",
            Self::Grid => "grid",
        }
    }
}

pub fn matches_account_filter(row: &AccountView, filter: AccountFilter) -> bool {
    match filter {
        AccountFilter::All => true,
        AccountFilter::Reauth => row.requires_reauth,
        AccountFilter::Error => !row
            .usage
            .as_ref()
            .and_then(|u| u.error.as_deref())
            .unwrap_or("")
            .trim()
            .is_empty(),
        _ => plan_filter(row) == Some(filter),
    }
}

fn plan_filter(row: &AccountView) -> Option<AccountFilter> {
    Some(match plan_kind(Some(&plan_of(row))) {
        PlanKind::Ultra | PlanKind::UltraLite => AccountFilter::Ultra,
        PlanKind::Pro => AccountFilter::Pro,
        PlanKind::Plus => AccountFilter::Plus,
        PlanKind::Lite => AccountFilter::Lite,
        PlanKind::Team => AccountFilter::Team,
        PlanKind::Enterprise => AccountFilter::Enterprise,
        PlanKind::Free => AccountFilter::Free,
        PlanKind::ProLite | PlanKind::None => return None,
    })
}

pub(super) fn filter_counts(rows: &[AccountView]) -> Vec<(AccountFilter, usize)> {
    use AccountFilter::*;
    let mut counts = [
        (Ultra, 0),
        (Pro, 0),
        (Plus, 0),
        (Lite, 0),
        (Team, 0),
        (Enterprise, 0),
        (Free, 0),
    ];
    let (mut reauth, mut errors) = (0, 0);
    for row in rows {
        if let Some(filter) = plan_filter(row)
            && let Some((_, n)) = counts.iter_mut().find(|(k, _)| *k == filter)
        {
            *n += 1;
        }
        reauth += usize::from(matches_account_filter(row, Reauth));
        errors += usize::from(matches_account_filter(row, Error));
    }
    let mut options = vec![(All, rows.len())];
    options.extend(counts.into_iter().filter(|(_, n)| *n > 0));
    options.extend([(Reauth, reauth), (Error, errors)]);
    options
}

fn matches_needle(row: &AccountView, needle: &str) -> bool {
    row.display_name.to_lowercase().contains(needle)
        || row
            .email
            .as_deref()
            .is_some_and(|email| email.to_lowercase().contains(needle))
        || row
            .account_id
            .as_deref()
            .is_some_and(|id| id.to_lowercase().contains(needle))
        || row.id.to_lowercase().contains(needle)
        || plan_of(row).to_lowercase().contains(needle)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FilterSortOptions<'a> {
    pub query: &'a str,
    pub filter: AccountFilter,
    pub sort_by: AccountSortBy,
    pub sort_dir: SortDirection,
    pub serving_id: Option<&'a str>,
    pub custom_order: Option<&'a [String]>,
}

/// 先按筛选与关键字过滤，再排序（在役优先，再按配额/最近使用/创建时间）。
pub fn filter_and_sort_accounts(
    rows: &[AccountView],
    opts: &FilterSortOptions<'_>,
) -> Vec<AccountView> {
    let needle = opts.query.trim().to_lowercase();
    let has_filter = opts.filter != AccountFilter::All;
    let has_needle = !needle.is_empty();
    let filtered: Vec<AccountView> = rows
        .iter()
        .filter(|row| !has_filter || matches_account_filter(row, opts.filter))
        .filter(|row| !has_needle || matches_needle(row, &needle))
        .cloned()
        .collect();
    if filtered.len() <= 1 {
        return filtered;
    }

    if opts.sort_by == AccountSortBy::Default
        && has_active_account_order(&filtered, opts.custom_order)
    {
        let mut default_sorted: Vec<(usize, &AccountView)> = filtered.iter().enumerate().collect();
        default_sorted.sort_by(|(ia, a), (ib, b)| {
            let ra = if opts.serving_id == Some(a.id.as_str()) {
                0
            } else {
                1
            };
            let rb = if opts.serving_id == Some(b.id.as_str()) {
                0
            } else {
                1
            };
            ra.cmp(&rb)
                .then(b.created_at.cmp(&a.created_at))
                .then(ia.cmp(ib))
        });
        let default_sorted: Vec<AccountView> =
            default_sorted.into_iter().map(|(_, r)| r.clone()).collect();
        let ordered = apply_account_order(&default_sorted, opts.custom_order);
        if opts.sort_dir == SortDirection::Asc {
            let mut reversed = ordered;
            reversed.reverse();
            return reversed;
        }
        return ordered;
    }

    let dir_mul: i64 = if opts.sort_dir == SortDirection::Desc {
        -1
    } else {
        1
    };
    let need_quota = opts.sort_by == AccountSortBy::Quota;
    let decorated: Vec<(usize, &AccountView, i64, i64)> = filtered
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let serving_rank = if opts.serving_id == Some(row.id.as_str()) {
                0
            } else {
                1
            };
            let quota = if need_quota { overall_quota(row) } else { 0 };
            (index, row, serving_rank, quota)
        })
        .collect();
    let mut decorated = decorated;
    decorated.sort_by(|(ia, a, arank, aquota), (ib, b, brank, bquota)| {
        if opts.sort_by == AccountSortBy::Default {
            if arank != brank {
                return arank.cmp(brank);
            }
            if a.created_at != b.created_at {
                let diff = (a.created_at - b.created_at)
                    * if opts.sort_dir == SortDirection::Asc {
                        1
                    } else {
                        -1
                    };
                return diff.cmp(&0);
            }
            return ia.cmp(ib);
        }
        if opts.sort_by == AccountSortBy::Quota {
            if *aquota < 0 && *bquota >= 0 {
                return std::cmp::Ordering::Greater;
            }
            if *bquota < 0 && *aquota >= 0 {
                return std::cmp::Ordering::Less;
            }
            if aquota != bquota {
                let diff = (aquota - bquota) * dir_mul;
                return diff.cmp(&0);
            }
        } else if opts.sort_by == AccountSortBy::LastUsed {
            let ta = a.last_used_at.unwrap_or(a.created_at);
            let tb = b.last_used_at.unwrap_or(b.created_at);
            if ta != tb {
                let diff = (ta - tb) * dir_mul;
                return diff.cmp(&0);
            }
        } else if opts.sort_by == AccountSortBy::CreatedAt && a.created_at != b.created_at {
            let diff = (a.created_at - b.created_at) * dir_mul;
            return diff.cmp(&0);
        }
        if arank != brank {
            return arank.cmp(brank);
        }
        if a.created_at != b.created_at {
            return a.created_at.cmp(&b.created_at);
        }
        ia.cmp(ib)
    });
    decorated
        .into_iter()
        .map(|(_, row, _, _)| row.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, plan: &str, created: i64) -> AccountView {
        AccountView {
            id: id.into(),
            plan: Some(plan.into()),
            created_at: created,
            display_name: format!("name-{id}"),
            ..Default::default()
        }
    }

    #[test]
    fn filter_matches_plan_kinds() {
        let r = row("a", "Claude Team", 0);
        assert!(matches_account_filter(&r, AccountFilter::Team));
        assert!(!matches_account_filter(&r, AccountFilter::Pro));
        let u = row("b", "Ultra Lite", 0);
        assert!(matches_account_filter(&u, AccountFilter::Ultra));
        assert!(matches_account_filter(&r, AccountFilter::All));
    }

    #[test]
    fn filter_and_sort_serving_first_and_quota() {
        let mut a = row("a", "Pro", 30);
        let mut b = row("b", "Pro", 10);
        let c = row("c", "Pro", 20);
        a.usage = Some(crate::pages::accounts::types::UsageSnapshot {
            windows: vec![crate::pages::accounts::types::UsageWindow {
                remaining_percent: 10.0,
                ..Default::default()
            }],
            ..Default::default()
        });
        b.usage = Some(crate::pages::accounts::types::UsageSnapshot {
            windows: vec![crate::pages::accounts::types::UsageWindow {
                remaining_percent: 90.0,
                ..Default::default()
            }],
            ..Default::default()
        });
        let rows = vec![a, b, c];
        let opts = FilterSortOptions {
            query: "",
            filter: AccountFilter::All,
            sort_by: AccountSortBy::Quota,
            sort_dir: SortDirection::Desc,
            serving_id: None,
            custom_order: None,
        };
        let sorted = filter_and_sort_accounts(&rows, &opts);
        assert_eq!(sorted[0].id, "b");
        let opts = FilterSortOptions {
            query: "name-b",
            ..opts
        };
        let filtered = filter_and_sort_accounts(&rows, &opts);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "b");
    }
}
