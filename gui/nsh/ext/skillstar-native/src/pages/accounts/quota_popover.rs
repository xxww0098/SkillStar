//! 全局额度下拉窗纯计算层：分组过滤、备选号配额排序、托盘弹出定位。

use std::collections::BTreeMap;

use crate::pages::accounts::display::{
    account_name, has_quota, is_serving, login_line, mask_account_text, overall_quota,
};
use crate::pages::accounts::order::{apply_account_order, has_active_account_order};
use crate::pages::accounts::types::{AccountView, AgentLive, AgentRow};

pub const QUOTA_POPOVER_W: f32 = 340.0;
pub const QUOTA_POPOVER_HEADER_H: f32 = 40.0;
pub const QUOTA_POPOVER_BODY_MAX_H: f32 = 392.0;
pub const QUOTA_POPOVER_FOOTER_H: f32 = 34.0;
pub const QUOTA_POPOVER_MAX_H: f32 =
    QUOTA_POPOVER_HEADER_H + QUOTA_POPOVER_BODY_MAX_H + QUOTA_POPOVER_FOOTER_H + 2.0;
/// 估高：算落位时面板还没量出来，先按它估（窗开了以后高度跟着面板走）。
pub const QUOTA_POPOVER_ESTIMATED_H: f32 = 420.0;
const SCREEN_MARGIN: f32 = 8.0;
const TRAY_OFFSET: f32 = 6.0;
const TRANSIENT_USAGE_ERROR_PREFIX: &str = "provider temporarily unavailable:";

#[derive(Clone, Debug)]
pub struct PopoverAgentGroup {
    pub agent_id: String,
    pub agent_name: String,
    pub primary: Option<AccountView>,
    pub primary_serving: bool,
    pub untracked_identity: Option<String>,
    pub alternates: Vec<AccountView>,
    pub custom_account_order: bool,
    pub total_count: usize,
    pub has_alert: bool,
}

/// 「需关注」只数账号出了问题的异常：需重新授权、读不出读数的读取失败。额度用完不算。
pub fn account_needs_attention(account: Option<&AccountView>) -> bool {
    let Some(account) = account else { return false };
    if account.requires_reauth {
        return true;
    }
    let error = account
        .usage
        .as_ref()
        .and_then(|usage| usage.error.as_deref())
        .unwrap_or("")
        .trim();
    if error.is_empty() {
        return false;
    }
    !(error.starts_with(TRANSIENT_USAGE_ERROR_PREFIX) && has_quota(account.usage.as_ref()))
}

pub fn compact_identity(account: &AccountView, masked: bool) -> String {
    let name = account_name(account);
    let raw = if name.is_empty() {
        login_line(account)
    } else {
        name
    };
    mask_account_text(&raw, masked)
}

fn live_identity(live: Option<&AgentLive>) -> String {
    let Some(live) = live else {
        return String::new();
    };
    live.identity
        .as_deref()
        .or(live.display_name.as_deref())
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn build_popover_agent_groups(
    agents: &[AgentRow],
    accounts: &[AccountView],
    live: &[AgentLive],
    account_order: Option<&BTreeMap<String, Vec<String>>>,
) -> Vec<PopoverAgentGroup> {
    let mut agent_list: Vec<AgentRow> = agents.to_vec();
    if agent_list.is_empty() {
        let mut seen: Vec<String> = Vec::new();
        for row in accounts {
            if !seen.contains(&row.agent) {
                seen.push(row.agent.clone());
            }
        }
        agent_list = seen
            .into_iter()
            .map(|id| AgentRow {
                display_name: id.clone(),
                id,
                ..Default::default()
            })
            .collect();
    }
    let mut groups = Vec::new();
    for agent in &agent_list {
        let rows: Vec<AccountView> = accounts
            .iter()
            .filter(|row| row.agent == agent.id)
            .cloned()
            .collect();
        let live_row = live.iter().find(|row| row.agent == agent.id);
        let identity = live_identity(live_row);
        if rows.is_empty() && identity.is_empty() {
            continue;
        }
        if rows.is_empty() {
            groups.push(PopoverAgentGroup {
                agent_id: agent.id.clone(),
                agent_name: agent.display_name.clone(),
                primary: None,
                primary_serving: false,
                untracked_identity: Some(identity),
                alternates: Vec::new(),
                custom_account_order: false,
                total_count: 0,
                has_alert: false,
            });
            continue;
        }
        let saved: Option<&[String]> = account_order
            .and_then(|order| order.get(&agent.id))
            .map(|ids| ids.as_slice());
        let custom = has_active_account_order(&rows, saved);
        let ordered = if custom {
            apply_account_order(&rows, saved)
        } else {
            rows.clone()
        };
        let serving = ordered
            .iter()
            .find(|row| is_serving(row, live_row))
            .cloned();
        let primary = serving.clone().or_else(|| ordered.first().cloned());
        let primary_id = primary
            .as_ref()
            .map(|row| row.id.clone())
            .unwrap_or_default();
        let mut by_quota: Vec<AccountView> = ordered
            .iter()
            .filter(|row| row.id != primary_id)
            .cloned()
            .collect();
        by_quota.sort_by(|a, b| {
            overall_quota(b)
                .cmp(&overall_quota(a))
                .then(a.created_at.cmp(&b.created_at))
        });
        let alternates = if custom {
            apply_account_order(&by_quota, saved)
        } else {
            by_quota
        };
        groups.push(PopoverAgentGroup {
            agent_id: agent.id.clone(),
            agent_name: agent.display_name.clone(),
            primary_serving: serving.is_some(),
            has_alert: account_needs_attention(primary.as_ref()),
            primary,
            untracked_identity: None,
            alternates,
            custom_account_order: custom,
            total_count: rows.len(),
        });
    }
    groups
}

pub fn count_popover_alerts(groups: &[PopoverAgentGroup]) -> usize {
    groups.iter().filter(|group| group.has_alert).count()
}

pub fn first_popover_alert(groups: &[PopoverAgentGroup]) -> Option<&PopoverAgentGroup> {
    groups.iter().find(|group| group.has_alert)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PopoverRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PopoverPoint {
    pub x: f32,
    pub y: f32,
}

/// 系统没说显示器可用区时按它算（一块 1440×900 的屏）。
fn assumed_area() -> PopoverRect {
    PopoverRect {
        x: 0.0,
        y: 0.0,
        width: 1440.0,
        height: 900.0,
    }
}

/// 托盘在窗的下面（图标在屏幕下半边：Windows 的任务栏贴着底边）：窗往上开、底边钉在图标
/// 上方。macOS 的菜单栏在顶上，一律往下开。
fn opens_upwards(tray: Option<PopoverRect>, visible_bounds: Option<PopoverRect>, platform: &str) -> bool {
    let Some(icon) = tray else {
        return false;
    };
    let area = visible_bounds.unwrap_or_else(assumed_area);
    let icon_center_y = icon.y + icon.height / 2.0;
    platform != "macos" && icon_center_y > area.y + area.height / 2.0
}

/// 根据托盘图标 bounds 与显示器可用工作区 visibleBounds 算弹出窗左上角坐标。
pub fn compute_tray_popover_origin(
    tray_bounds: Option<PopoverRect>,
    visible_bounds: Option<PopoverRect>,
    panel_width: Option<f32>,
    panel_height: Option<f32>,
    platform: &str,
) -> PopoverPoint {
    let width = panel_width.unwrap_or(QUOTA_POPOVER_W);
    let height = panel_height.unwrap_or(QUOTA_POPOVER_ESTIMATED_H);
    let area = visible_bounds.unwrap_or_else(assumed_area);
    let min_x = area.x + SCREEN_MARGIN;
    let max_x = min_x.max(area.x + area.width - width - SCREEN_MARGIN);
    let min_y = if tray_bounds.is_some() {
        area.y
    } else {
        area.y + SCREEN_MARGIN
    };
    let max_y = min_y.max(area.y + area.height - height - SCREEN_MARGIN);
    let Some(icon) = tray_bounds else {
        return PopoverPoint { x: max_x, y: min_y };
    };
    let centered_x = (icon.x + icon.width / 2.0 - width / 2.0).round();
    let x = centered_x.max(min_x).min(max_x);
    let open_downwards = !opens_upwards(Some(icon), Some(area), platform);
    let raw_y = if open_downwards {
        (icon.y + icon.height + TRAY_OFFSET).round()
    } else {
        (icon.y - height - TRAY_OFFSET).round()
    };
    let y = raw_y.max(min_y).min(max_y);
    PopoverPoint { x, y }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplayRect {
    pub bounds: PopoverRect,
    pub visible_bounds: PopoverRect,
    pub primary: bool,
}

/// 托盘点落在哪块屏 → 该屏；否则 primary，再否则首屏。
pub fn find_target_display(
    tray_bounds: Option<PopoverRect>,
    displays: &[DisplayRect],
) -> Option<usize> {
    if displays.is_empty() {
        return None;
    }
    if let Some(tray) = tray_bounds {
        let cx = tray.x + tray.width / 2.0;
        let cy = tray.y + tray.height / 2.0;
        for (index, display) in displays.iter().enumerate() {
            let b = display.bounds;
            if cx >= b.x && cx <= b.x + b.width && cy >= b.y && cy <= b.y + b.height {
                return Some(index);
            }
        }
    }
    displays
        .iter()
        .position(|display| display.primary)
        .or(Some(0))
}

/// 托盘速览窗开在哪里：左上角，和往上开时钉住的底边（屏幕坐标）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrayPlacement {
    pub origin: PopoverPoint,
    pub bottom: Option<f32>,
}

/// 速览窗的落位：图标落在哪块屏就按那块屏的可用区算；图标在屏幕下半边的，窗往上开、底边
/// 钉在图标上方（估高：窗开了以后高度跟着面板走，壳再按真实高度挪顶边）。
pub fn tray_window_placement(
    tray: Option<PopoverRect>,
    displays: &[DisplayRect],
    platform: &str,
) -> TrayPlacement {
    let index = find_target_display(tray, displays).unwrap_or(0);
    let visible = displays.get(index).map(|display| display.visible_bounds);
    let origin = compute_tray_popover_origin(tray, visible, None, None, platform);
    let bottom = opens_upwards(tray, visible, platform).then_some(origin.y + QUOTA_POPOVER_ESTIMATED_H);
    TrayPlacement { origin, bottom }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::accounts::types::UsageSnapshot;

    fn account(id: &str, agent: &str, quota: i64) -> AccountView {
        AccountView {
            id: id.into(),
            agent: agent.into(),
            display_name: id.into(),
            created_at: quota,
            usage: Some(UsageSnapshot {
                windows: vec![crate::pages::accounts::types::UsageWindow {
                    key: "five_hour".into(),
                    remaining_percent: quota as f64,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn needs_attention_counts_reauth_and_real_errors_only() {
        let mut row = account("a", "codex", 50);
        assert!(!account_needs_attention(Some(&row)));
        row.requires_reauth = true;
        assert!(account_needs_attention(Some(&row)));
        row.requires_reauth = false;
        row.usage.as_mut().unwrap().error = Some("provider temporarily unavailable: 503".into());
        assert!(!account_needs_attention(Some(&row)));
        row.usage.as_mut().unwrap().error = Some("bad".into());
        assert!(account_needs_attention(Some(&row)));
        assert!(!account_needs_attention(None));
    }

    #[test]
    fn popover_groups_sort_alternates_by_quota_and_count_alerts() {
        let agents = vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }];
        let accounts = vec![
            account("a", "codex", 20),
            account("b", "codex", 90),
            account("c", "codex", 50),
        ];
        let groups = build_popover_agent_groups(&agents, &accounts, &[], None);
        assert_eq!(groups.len(), 1);
        let group = &groups[0];
        assert_eq!(group.total_count, 3);
        assert_eq!(group.primary.as_ref().unwrap().id, "a");
        assert_eq!(
            group
                .alternates
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            vec!["b", "c"]
        );
        assert_eq!(count_popover_alerts(&groups), 0);
        assert!(first_popover_alert(&groups).is_none());
    }

    #[test]
    fn tray_origin_centers_clamps_and_flips_by_side() {
        let area = PopoverRect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 800.0,
        };
        let tray = PopoverRect {
            x: 900.0,
            y: 0.0,
            width: 40.0,
            height: 24.0,
        };
        let point = compute_tray_popover_origin(Some(tray), Some(area), None, None, "macos");
        assert_eq!(point.x, 1000.0 - 340.0 - 8.0);
        assert_eq!(point.y, 24.0 + 6.0);
        let none = compute_tray_popover_origin(None, Some(area), None, None, "linux");
        assert_eq!(none.x, 1000.0 - 340.0 - 8.0);
        assert_eq!(none.y, 8.0);
    }
    /// 菜单栏在顶上（macOS）：窗开在图标下面、贴着它那一块屏的可用区；图标在右上角时往左
    /// 让到屏里。任务栏在底上（Windows）：窗开在图标上面，底边钉在图标上方。
    #[test]
    fn tray_window_placement_opens_below_a_top_bar_and_above_a_bottom_bar() {
        let area = |x: f32, width: f32| DisplayRect {
            bounds: PopoverRect {
                x,
                y: 0.0,
                width,
                height: 1080.0,
            },
            visible_bounds: PopoverRect {
                x,
                y: 24.0,
                width,
                height: 1056.0,
            },
            primary: x == 0.0,
        };
        let displays = [area(0.0, 1920.0), area(1920.0, 1440.0)];
        let top_right = PopoverRect {
            x: 3300.0,
            y: 0.0,
            width: 24.0,
            height: 24.0,
        };
        let below = tray_window_placement(Some(top_right), &displays, "macos");
        assert_eq!(below.bottom, None, "a top bar: the window grows downwards");
        // 第二块屏的可用区从 1920 起：右缘 3300 + 12 - 170 = 3142，让到 3360 - 340 - 8 = 3012。
        assert_eq!(below.origin, PopoverPoint { x: 3012.0, y: 30.0 });

        let taskbar = PopoverRect {
            x: 900.0,
            y: 1040.0,
            width: 24.0,
            height: 40.0,
        };
        let above = tray_window_placement(Some(taskbar), &displays, "windows");
        // 图标中心 1060 在屏的下半边：往上开。估高 420：顶 1040 - 420 - 6 = 614，落在 [24, 660] 里。
        assert_eq!(above.origin, PopoverPoint { x: 742.0, y: 614.0 });
        assert_eq!(above.bottom, Some(1034.0), "the bottom edge sits 6 above the icon");

        // 系统没说图标在哪（Linux、全局快捷键）：主屏的右上角。
        let unknown = tray_window_placement(None, &displays, "linux");
        assert_eq!(
            unknown,
            TrayPlacement {
                origin: PopoverPoint {
                    x: 1920.0 - 340.0 - 8.0,
                    y: 24.0 + 8.0
                },
                bottom: None,
            }
        );
        assert_eq!(tray_window_placement(None, &[], "macos").bottom, None);
    }

    #[test]
    fn find_target_display_hits_tray_display_then_primary() {
        let left = DisplayRect {
            bounds: PopoverRect {
                x: 0.0,
                y: 0.0,
                width: 1000.0,
                height: 800.0,
            },
            visible_bounds: PopoverRect::default(),
            primary: false,
        };
        let right = DisplayRect {
            bounds: PopoverRect {
                x: 1000.0,
                y: 0.0,
                width: 1000.0,
                height: 800.0,
            },
            visible_bounds: PopoverRect::default(),
            primary: true,
        };
        let displays = vec![left, right];
        assert_eq!(find_target_display(None, &displays), Some(1));
        assert_eq!(
            find_target_display(
                Some(PopoverRect {
                    x: 10.0,
                    y: 10.0,
                    width: 20.0,
                    height: 20.0
                }),
                &displays
            ),
            Some(0)
        );
        assert_eq!(
            find_target_display(
                Some(PopoverRect {
                    x: 1500.0,
                    y: 10.0,
                    width: 20.0,
                    height: 20.0
                }),
                &displays
            ),
            Some(1)
        );
        assert_eq!(find_target_display(None, &[]), None);
    }
}
