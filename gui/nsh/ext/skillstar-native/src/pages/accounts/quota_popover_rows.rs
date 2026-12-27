//! 托盘额度速览窗的行画法（Kit 的 `quota_popover_view/{group,alternates}.rs`）：
//! 一个 agent 一张品牌卡，卡上是主账号的身份徽章、在役 / 待切换、套餐、
//! 重授权条或额度井（统一额度窗口 [`crate::chrome::usage_meter`]、点数与读数、重置卡），
//! 多账号的 agent 可展开备选清单；整组可抓握拖动调序。

use nsh_core::prelude::*;

use super::display::{account_title_tip, can_switch, reset_card_count};
use super::money::reading_rows;
use super::equality::is_api_key;
use super::quota_popover::compact_identity;
use super::display::has_quota;
use super::logic::{format_credit_value, window_order};
use super::money::{reading_label, reading_value};
use super::quota_popover::PopoverAgentGroup;
use super::quota_popover_view::{PanelCx, QuotaIntent, QuotaPopoverPanel, forward_or_local};
use super::reset_card::{reset_card_tip, usable_reset_cards};
use super::types::AccountView;
use crate::chrome::reorder::{DragRow, List, draggable};
use crate::chrome::usage_meter::{MeterHost, window_meter};
use crate::i18n::{Locale, t, tf};
use crate::theme::{ThemeMode, Token};

/// 速览窗行容器的标识（`quota_popover_view/panel.rs` 建滚动容器时写的是同一个）：行声明
/// 自己所在的行容器，拖动的可视范围按它算。
pub(in crate::pages::accounts) const POPOVER_ROWS: &str = "quota-popover-scroll";
use crate::{agent_icons, icons};

/// 行内的刷新小按钮（转圈 = 这一账号正在刷；禁用 = 有别的忙事）。
fn refresh_control(panel: &QuotaPopoverPanel, id: &str, drawer: bool, cx: &PanelCx) -> AnyElement {
    let id = id.to_owned();
    let mode = crate::theme::mode().get();
    let ink = Token::FgMuted.color(mode);
    let active = panel.state.refreshing_ids.contains(&id);
    let disabled = active || panel.state.busy_id.is_some() || panel.state.batch_busy.is_some();
    let size = if drawer { 10.0 } else { 12.0 };
    let key = if drawer {
        format!("quota-refresh-expanded-{id}")
    } else {
        format!("quota-refresh-{id}")
    };
    let label = t(panel.locale, "common.refresh");
    view()
        .test_id(key.as_str())
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .text_color(ink)
        .child(if active {
            icons::spin(format!("quota-refresh-spin-{id}"), "refresh", size, ink)
        } else {
            icons::icon("refresh", size, ink)
        })
        .when(drawer, |el| {
            el.h(px(16.0)).px(px(5.0)).gap(px(3.0)).child(label)
        })
        .when(!drawer, |el| {
            el.size(px(20.0)).tooltip(crate::chrome::tip(label))
        })
        .when(disabled && !active, |el| el.opacity(0.45))
        .when(!disabled, |el| {
            el.cursor_pointer().on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                panel.quota_refresh(&id, cx);
            }))
        })
        .into_element()
}

/// 身份旁的小徽章：API key 与套餐。
fn badges(row: &AccountView, locale: Locale) -> Vec<AnyElement> {
    let mode = crate::theme::mode().get();
    let mut badges = Vec::new();
    if is_api_key(row) {
        badges.push(
            view()
                .test_id(format!("quota-credential-{}", row.id).as_str())
                .tooltip(crate::chrome::tip(t(locale, "accountsPage.apiKeyBadgeTip")))
                .flex_shrink_0()
                .rounded(px(5.0))
                .px(px(5.0))
                .text_size(px(10.0))
                .bg(Token::Well.color(mode))
                .child("API key")
                .into_element(),
        );
    }
    badges.extend(super::plan_badge::badge(
        row,
        mode,
        true,
        true,
        format!("quota-plan-{}", row.id),
    ));
    badges
}

/// 一个 agent 组：品牌卡 + 备选清单（展开时）+ 拖动手柄。
pub(super) fn group_el(
    panel: &QuotaPopoverPanel,
    group: &PopoverAgentGroup,
    cx: &PanelCx,
    mode: ThemeMode,
) -> AnyElement {
    let (idle_border, hover_border) =
        super::usage_backdrop::borders(&group.agent_id, false, group.primary_serving);
    let masked = panel.state.privacy_mode;
    let identity = match group.primary.as_ref() {
        Some(row) => compact_identity(row, masked),
        None => super::display::mask_account_text(
            group.untracked_identity.as_deref().unwrap_or_default(),
            masked,
        ),
    };
    let agent = group.agent_id.clone();
    let expanded = panel.expanded.contains(&agent);
    let can_expand = !group.alternates.is_empty();
    let mut header = view()
        .test_id(format!("quota-group-head-{agent}").as_str())
        .flex()
        .items_center()
        .gap(px(4.0))
        .h(px(if group.primary.is_none() {
            16.0
        } else if can_expand {
            18.0
        } else {
            20.0
        }))
        .w_full()
        .child(agent_icons::agent_icon_image(&agent, false, 16.0, false))
        .child(
            view()
                .test_id(format!("quota-group-identity-{agent}").as_str())
                .ml(px(2.0))
                .when(group.primary.is_none(), |el| {
                    el.text_color(Token::FgMuted.color(mode))
                })
                .min_w(px(0.0))
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .when_some(
                    group
                        .primary
                        .as_ref()
                        .and_then(|row| account_title_tip(row, masked)),
                    |el, tip| el.tooltip(crate::chrome::tip(tip)),
                )
                .child(text(identity).truncate()),
        );
    if let Some(primary) = group.primary.as_ref() {
        if group.primary_serving {
            header = header.child(
                view()
                    .test_id(format!("quota-serving-{agent}").as_str())
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .rounded_full()
                    .border_1()
                    .border_color(Token::OkBorder.color(mode))
                    .bg(Token::OkBg.color(mode))
                    .h(px(17.0))
                    .px(px(5.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(10.0))
                    .text_color(Token::Ok.color(mode))
                    .child(t(panel.locale, "accountsPage.current")),
            );
        }
        if !group.primary_serving && can_switch(primary) {
            let id = primary.id.clone();
            let enabled = panel.state.busy_id.is_none() && panel.state.batch_busy.is_none();
            header = header.child(
                view()
                    .test_id(format!("quota-standby-{id}").as_str())
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(3.0))
                    .px(px(6.0))
                    .h(px(18.0))
                    .rounded_full()
                    .border_1()
                    .border_color(Token::OkBorder.color(mode))
                    .bg(Token::OkBg.color(mode))
                    .text_color(Token::Ok.color(mode))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(10.0))
                    .child(icons::icon("play", 9.0, Token::Ok.color(mode)))
                    .child(t(panel.locale, "accountsPage.switch"))
                    .when(!enabled, |el| el.opacity(0.5))
                    .when(enabled, |el| {
                        el.cursor_pointer().on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                            panel.quota_activate(&id, cx);
                        }))
                    }),
            );
        }
        header = header.children(badges(primary, panel.locale));
        if !can_expand {
            header = header.child(refresh_control(panel, &primary.id, false, cx));
        }
    }
    if can_expand {
        let ink = if expanded {
            Token::AccentFg
        } else {
            Token::FgMuted
        }
        .color(mode);
        header = header
            .child(
                view()
                    .test_id(format!("quota-group-expand-{agent}").as_str())
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .px(px(5.0))
                    .h(px(18.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if expanded {
                        Token::AccentSoftEdge.color(mode)
                    } else {
                        rgba(0xffffff1f).to_hsla()
                    })
                    .bg(if expanded {
                        Token::AccentSoft.color(mode)
                    } else {
                        rgba(0x090b128f).to_hsla()
                    })
                    .text_color(ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(10.0))
                    .child(format!("1/{}", group.total_count))
                    // 箭头指内容所在：收起朝上（备选收在卡里），展开朝下（备选列在卡下）。
                    .child(icons::icon(
                        if expanded { "chevronDown" } else { "chevronUp" },
                        10.0,
                        ink,
                    )),
            )
            .cursor_pointer()
            .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                panel.last_expand = Some(std::time::Instant::now());
                panel.expanded.clear();
                if !expanded {
                    panel.expanded.insert(agent.clone());
                }
                cx.notify();
            }));
    }
    let mut card = view()
        .test_id(format!("quota-group-{}", group.agent_id).as_str())
        .relative()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(7.0))
        .py(px(9.0))
        .px(px(11.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if expanded { hover_border } else { idle_border })
        .bg(rgb(super::usage_backdrop::brand_card_bg(&group.agent_id)).to_hsla())
        .text_color(Token::Fg.color(mode))
        .text_size(px(11.0))
        .child(
            view()
                .test_id(format!("quota-backdrop-{}", group.agent_id).as_str())
                .absolute()
                .inset_0()
                .rounded(px(12.0))
                .overflow_hidden()
                .children(super::usage_backdrop::brand_artwork(&group.agent_id, 340.0)),
        )
        .child(header);
    if let Some(primary) = &group.primary {
        card = super::account_context_menu_view::with_panel_context(card, &primary.id, cx);
    }
    if group.untracked_identity.is_some() {
        let target = group.agent_id.clone();
        card = card.child(
            view()
                .test_id(format!("quota-untracked-{target}").as_str())
                .flex()
                .items_center()
                .justify_between()
                .h(px(27.0))
                .px(px(8.0))
                .rounded(px(9.0))
                .bg(rgba(0x090b128f).to_hsla())
                .border_1()
                .border_color(rgba(0xffffff21).to_hsla())
                .text_size(px(10.0))
                .text_color(Token::FgMuted.color(mode))
                .child(t(panel.locale, "quotaPopover.importToTrack"))
                .child(icons::icon("chevronRight", 12.0, Token::FgFaint.color(mode)))
                .cursor_pointer()
                .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                    forward_or_local(panel, cx, QuotaIntent::OpenAgent(target.clone()));
                })),
        );
    }
    if let Some(primary) = group.primary.as_ref().filter(|row| row.requires_reauth) {
        let id = primary.id.clone();
        if let Some(page) = panel.page.clone() {
            card = card.child(super::usage_section_view::reauth_bar(
                primary,
                panel.locale,
                mode,
                true,
                panel.state.row_busy(&id) || panel.state.busy_id.is_some(),
                move |page, cx| page.run_reauth(&id, cx),
                &page,
            ));
        } else {
            // 托盘窗口：重授权按钮直接在面板上转发（Kit 的 Intent::Reauth）。
            card = card.child(alternates_reauth_chip(panel, primary, cx, mode));
        }
    } else if let Some(primary) = group.primary.as_ref() {
        let mut well = view()
            .test_id(format!("quota-well-{}", primary.id).as_str())
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .gap(px(6.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(rgba(0xffffff21).to_hsla())
            .px(px(10.0))
            .py(px(8.0))
            .child(super::usage_backdrop::frosted_layer(
                &group.agent_id,
                &format!("quota-well-frost-{}", primary.id),
                34.0,
                11.0,
                340.0,
            ));
        if !has_quota(primary.usage.as_ref()) {
            let error = primary
                .usage
                .as_ref()
                .and_then(|u| u.error.as_deref())
                .map(str::trim)
                .filter(|e| !e.is_empty());
            well = well.child(
                view()
                    .test_id(format!("quota-empty-{}", primary.id).as_str())
                    .text_size(px(10.0))
                    .text_center()
                    .py(px(2.0))
                    .text_color(
                        if error.is_some() {
                            Token::DangerFg
                        } else {
                            Token::FgFaint
                        }
                        .color(mode),
                    )
                    .child(
                        error
                            .unwrap_or_else(|| t(panel.locale, "accountsPage.noQuota"))
                            .to_owned(),
                    ),
            );
        }
        if let Some(usage) = primary.usage.as_ref() {
            for window in &window_order(&usage.windows) {
                well = well.child(
                    view()
                        .test_id(format!("quota-window-{}", window.key).as_str())
                        .child(window_meter(
                            window,
                            panel.locale,
                            mode,
                            chrono::Utc::now().timestamp(),
                            MeterHost::Popover,
                        )),
                );
            }
            let has_windows = !usage.windows.is_empty();
            if let Some(credits) = usage.credits.as_ref() {
                well = well.child(credit_line(
                    "quota-credits",
                    format!("{}:", credit_label(panel.locale, credits)),
                    format_credit_value(credits, t(panel.locale, "accountsPage.unlimited")),
                    has_windows,
                    mode,
                ));
            }
            for (index, reading) in reading_rows(Some(usage)).iter().enumerate() {
                well = well.child(value_line(
                    format!("quota-reading-{index}"),
                    format!("{}:", reading_label(panel.locale, reading)),
                    reading_value(panel.locale, reading),
                    has_windows || usage.credits.is_some() || index > 0,
                    mode,
                ));
            }
        }
        if let Some(count) = reset_card_count(primary.usage.as_ref()) {
            let tip = reset_card_tip(
                panel.locale,
                primary.usage.as_ref(),
                chrono::Utc::now().timestamp(),
            )
            .map(|lines| lines.join("\n"));
            let usable = usable_reset_cards(panel.locale, Some(primary));
            let can_use = !usable.is_empty()
                && panel.state.busy_id.is_none()
                && panel.state.batch_busy.is_none()
                && !panel.state.refreshing_ids.contains(&primary.id);
            let id = primary.id.clone();
            well = well.child(
                view()
                    .flex()
                    .items_center()
                    .justify_between()
                    .when(
                        primary
                            .usage
                            .as_ref()
                            .is_some_and(|usage| {
                                !usage.windows.is_empty()
                                    || usage.credits.is_some()
                                    || !reading_rows(Some(usage)).is_empty()
                            }),
                        |el| {
                            el.pt(px(5.0))
                                .border_t_1()
                                .border_color(rgba(0xffffff21).to_hsla())
                        },
                    )
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .text_size(px(10.0))
                            .text_color(Token::FgMuted.color(mode))
                            .child(icons::icon("rotateCcw", 10.0, Token::FgMuted.color(mode)))
                            .child(format!(
                                "{}:",
                                t(panel.locale, "accountsPage.resetCards")
                            )),
                    )
                    .child(
                        view()
                            .test_id("quota-reset-cards")
                            .when_some(tip, |s, text_val| {
                                s.tooltip(crate::chrome::tip(text_val))
                            })
                            .when(can_use, |s| {
                                s.cursor_pointer()
                                    .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                                        forward_or_local(panel, cx, QuotaIntent::Reset(id.clone()));
                                    }))
                            })
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .rounded_full()
                            .bg(Token::Bg.color(mode))
                            .text_size(px(10.0))
                            .px(px(7.0))
                            .h(px(18.0))
                            .child(
                                view()
                                    .test_id("quota-reset-cards-count")
                                    .child(tf(
                                        panel.locale,
                                        "accountsPage.resetCardsCount",
                                        &[("count", &count.to_string())],
                                    )),
                            ),
                    ),
            );
        }
        card = card.child(well);
    }
    let mut stack = view()
        .test_id(format!("quota-stack-{}", group.agent_id).as_str())
        .flex()
        .flex_col()
        .gap(px(5.0))
        .w_full()
        .flex_shrink_0()
        .child(card);
    if expanded && can_expand {
        stack = stack.child(alternates(panel, group, cx, mode));
    }
    let _agent_for_drag = group.agent_id.clone();
    let stack = draggable(
        stack,
        DragRow {
            list: List::Groups,
            rows: POPOVER_ROWS,
            grip: format!("quota-grip-{}", group.agent_id).as_str(),
            id: &group.agent_id,
            title: group.agent_name.clone(),
        },
        mode,
        cx,
        move |panel, from, to, cx| {
            super::order::move_agent(&mut panel.state.agents, from, to);
            panel.commit_order(cx);
        },
    );
    // 右键菜单锚在组卡上（Kit 的托盘速览窗同款；主账号行）。
    match group.primary.as_ref() {
        Some(primary) => {
            let id = primary.id.clone();
            super::account_context_menu_view::panel_row_menu(stack, panel, cx, &id)
        }
        None => stack,
    }
    }

/// 展开的备选账号清单（紧凑读数 + 徽章 + 切换 / 重授权 / 刷新 / 抓握）。
fn alternates(
    panel: &QuotaPopoverPanel,
    group: &PopoverAgentGroup,
    cx: &PanelCx,
    mode: ThemeMode,
) -> AnyElement {
    let masked = panel.state.privacy_mode;
    let mut title = view()
        .flex()
        .items_center()
        .justify_between()
        .h(px(16.0))
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::FgFaint.color(mode))
        .child(t(
            panel.locale,
            if group.custom_account_order {
                "quotaPopover.alternatesHeaderCustom"
            } else {
                "quotaPopover.alternatesHeader"
            },
        ));
    if let Some(primary) = group.primary.as_ref() {
        title = title.child(refresh_control(panel, &primary.id, true, cx));
    }
    // 备选行自己的行容器（套在组卡这一行里）：备选行的框以它为参照系。
    let alts_id = format!("quota-alternates-{}", group.agent_id);
    let mut alts = crate::chrome::reorder::rows_container(alts_id.as_str())
        .test_id(alts_id.as_str())
        .flex()
        .flex_col()
        .gap(px(5.0))
        .rounded(px(11.0))
        .px(px(9.0))
        .py(px(7.0))
        .bg(rgb(0x14151c).to_hsla())
        .border_1()
        .border_color(rgba(0xffffff21).to_hsla())
        .text_color(Token::Fg.color(mode))
        .text_size(px(11.0))
        .flex()
        .flex_col()
        .child(title);
    for row in &group.alternates {
        let agent = group.agent_id.clone();
        let mut alt = view()
            .test_id(format!("quota-alt-{}", row.id).as_str())
            .flex()
            .items_center()
            .gap(px(6.0))
            .min_h(px(32.0))
            .pl(px(if group.alternates.len() > 1 { 13.0 } else { 7.0 }))
            .pr(px(7.0))
            .py(px(4.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(rgba(0xffffff21).to_hsla())
            .bg(rgba(0x090b128f).to_hsla())
            .child(
                view()
                    .test_id(format!("quota-alt-title-{}", row.id).as_str())
                    .flex_1()
                    .min_w(px(0.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when_some(account_title_tip(row, masked), |el, tip| {
                        el.tooltip(crate::chrome::tip(tip))
                    })
                    .child(text(compact_identity(row, masked)).truncate()),
            )
            .children(badges(row, panel.locale));
        if row.requires_reauth {
            let id = row.id.clone();
            alt = alt.child(
                view()
                    .test_id(format!("quota-alt-reauth-{}", row.id).as_str())
                    .cursor_pointer()
                    .px(px(6.0))
                    .h(px(20.0))
                    .rounded(px(5.0))
                    .bg(Token::DangerBg.color(mode))
                    .border_1()
                    .border_color(Token::DangerBorder.color(mode))
                    .flex()
                    .items_center()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::DangerFg.color(mode))
                    .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                        forward_or_local(panel, cx, QuotaIntent::Reauth(id.clone()));
                    }))
                    .child(t(panel.locale, super::equality::reauth_copy_keys(row).action).to_owned()),
            );
        } else {
            alt = alt.child(alternate_reading(row, panel.locale, mode));
        }
        // 切换钮（Kit 的 `quota-switch-{id}`）：不能切的行给「不支持」的提示覆盖层。
        let switchable = can_switch(row);
        let enabled = switchable
            && panel.state.busy_id.is_none()
            && panel.state.batch_busy.is_none();
        let tip = if switchable {
            t(panel.locale, "accountsPage.switch").to_owned()
        } else {
            super::display::switch_unsupported_tip(panel.locale, &group.agent_name)
        };
        let mut switch = view()
            .test_id(format!("quota-switch-{}", row.id).as_str())
            .label(tip.clone())
            .tooltip(crate::chrome::tip(tip.clone()))
            .relative()
            .size(px(24.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .border_1()
            .border_color(if switchable {
                Token::OkBorder
            } else {
                Token::Border
            }
            .color(mode))
            .bg(if switchable {
                Token::OkBg
            } else {
                Token::Well
            }
            .color(mode))
            .when(!enabled, |el| el.opacity(0.48))
            .child(crate::icons::icon(
                "play",
                11.0,
                if switchable {
                    Token::Ok
                } else {
                    Token::FgFaint
                }
                .color(mode),
            ));
        if enabled {
            let switch_id = row.id.clone();
            switch = switch.cursor_pointer().on_press(cx.listener(
                move |panel, cx, _: &PressEvent| {
                    panel.quota_activate(&switch_id, cx);
                },
            ));
        } else if !switchable {
            switch = switch.child(
                view()
                    .test_id(format!("quota-switch-tip-{}", row.id).as_str())
                    .label(tip)
                    .size(px(14.0))
                    .absolute()
                    .inset_0(),
            );
        }
        alt = alt.child(switch.into_element());
        alt = super::account_context_menu_view::with_panel_context(alt, &row.id, cx);
        let alt = if group.alternates.len() > 1 {
            draggable(
                alt,
                DragRow {
                    list: List::Alternates(agent.clone()),
                    rows: alts_id.as_str(),
                    grip: format!("quota-alt-grip-{}", row.id).as_str(),
                    id: &row.id,
                    title: compact_identity(row, masked).to_owned(),
                },
                mode,
                cx,
                move |panel, from, to, cx| {
                    if let Some(group) = panel.groups().into_iter().find(|g| g.agent_id == agent) {
                        let all: Vec<_> = group
                            .primary
                            .into_iter()
                            .chain(group.alternates.iter().cloned())
                            .collect();
                        let saved = panel.state.account_order.get(&agent).map(Vec::as_slice);
                        let ordered = super::order::apply_account_order(&all, saved);
                        panel.state.move_account(&agent, &ordered, &group.alternates, from, to, false);
                        panel.commit_order(cx);
                    }
                },
            )
        } else {
            alt.into_element()
        };
        alts = alts.child(super::account_context_menu_view::panel_row_menu(
            alt,
            panel,
            cx,
            &row.id,
        ));
    }
    alts.into_element()
}

/// 备选账号行的读数（Kit 的 `alternate_reading`）：最多两枚窗口胶囊
/// （`quota-alt-pill-{id}-{key}`），没有窗口时是可用积分 / 首条点数的一句
/// （`quota-alt-reading-{id}`）。
fn alternate_reading(row: &AccountView, locale: Locale, mode: ThemeMode) -> AnyElement {
    let mut line = view()
        .test_id(format!("quota-alt-reading-{}", row.id).as_str())
        .flex()
        .items_center()
        .gap(px(4.0))
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::FgMuted.color(mode));
    if let Some(usage) = row.usage.as_ref() {
        let windows: Vec<_> = usage.windows.iter().filter(|w| !w.disabled).take(2).collect();
        if !windows.is_empty() {
            for window in windows {
                let color = crate::chrome::usage_meter::meter_tone(window).color(mode);
                let text = super::logic::percent_text(window.remaining_percent);
                line = line.child(
                    view()
                        .test_id(format!("quota-alt-pill-{}-{}", row.id, window.key).as_str())
                        .label(text.clone())
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .px(px(5.0))
                        .h(px(18.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .text_color(color)
                        .child(view().size(px(5.0)).rounded_full().bg(color))
                        .child(text),
                );
            }
        } else if let Some(text) = usage
            .credits
            .as_ref()
            .map(|c| format_credit_value(c, t(locale, "accountsPage.unlimited")))
            .or_else(|| {
                super::money::reading_rows(Some(usage))
                    .first()
                    .map(|r| super::money::reading_value(locale, r))
            })
        {
            line = line.label(text.clone()).child(text);
        }
    }
    line.into_element()
}

fn credit_line(id: &str, label: String, value: String, divided: bool, mode: ThemeMode) -> AnyElement {
    view()
        .flex()
        .items_center()
        .gap(px(5.0))
        .w_full()
        .when(divided, |el| {
            el.pt(px(5.0)).border_t_1().border_color(rgba(0xffffff21).to_hsla())
        })
        .child(
            view()
                .test_id(format!("{id}-label").as_str())
                .min_w(px(0.0))
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Token::FgMuted.color(mode))
                .child(text(label).truncate()),
        )
        .child(
            view()
                .test_id(id)
                .flex_shrink_0()
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(Token::Fg.color(mode))
                .child(value),
        )
        .into_element()
}

fn value_line(id: String, label: String, value: String, divided: bool, mode: ThemeMode) -> AnyElement {
    view()
        .flex()
        .items_center()
        .gap(px(8.0))
        .justify_between()
        .w_full()
        .when(divided, |el| {
            el.pt(px(5.0)).border_t_1().border_color(rgba(0xffffff21).to_hsla())
        })
        .child(
            view()
                .min_w(px(0.0))
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Token::FgMuted.color(mode))
                .child(text(label).truncate()),
        )
        .child(
            view()
                .test_id(id.as_str())
                .flex_shrink_0()
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(Token::Fg.color(mode))
                .child(value),
        )
        .into_element()
}

fn credit_label(locale: Locale, credits: &super::types::Credits) -> String {
    let label = credits.label.trim();
    if label.is_empty() || label.eq_ignore_ascii_case("credits") {
        t(locale, "accountsPage.availableCredits").to_owned()
    } else {
        label.to_owned()
    }
}

/// 托盘窗口里的重授权小按钮（面板自己的转发，不落页面）。
fn alternates_reauth_chip(
    panel: &QuotaPopoverPanel,
    row: &AccountView,
    cx: &PanelCx,
    mode: ThemeMode,
) -> AnyElement {
    let id = row.id.clone();
    view()
        .test_id(format!("quota-reauth-{}", row.id).as_str())
        .cursor_pointer()
        .px(px(6.0))
        .h(px(20.0))
        .rounded(px(5.0))
        .bg(Token::DangerBg.color(mode))
        .border_1()
        .border_color(Token::DangerBorder.color(mode))
        .flex()
        .items_center()
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::DangerFg.color(mode))
        .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
            forward_or_local(panel, cx, QuotaIntent::Reauth(id.clone()));
        }))
        .child(t(panel.locale, super::equality::reauth_copy_keys(row).action).to_owned())
        .into_element()
}
