//! 账号额度弹窗与脱敏长图共用的额度分组。
mod alternates;
mod group;
mod layout;
#[cfg(target_os = "macos")]
mod share_macos;
mod shot;

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::auto_refresh::{AutoRefreshSlot, auto_refresh_trigger_label, eligible_count};
use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::bridge::AccountsBridge;
use crate::pages::accounts::display::{can_switch, reset_card_count, switch_unsupported_tip};
use crate::pages::accounts::logic::format_credit_value;
use crate::pages::accounts::money::{reading_label, reading_rows, reading_value};
use crate::pages::accounts::quota_popover::{
    PopoverAgentGroup, build_popover_agent_groups, count_popover_alerts,
};
use crate::pages::accounts::state::AccountsState;
use crate::theme::Token;

pub(super) enum Intent {
    Reveal(String),
    OpenAgent(String),
    Reauth(String),
    Reset(String),
    Privacy(bool),
    OrderChanged,
    AutoRefresh(Option<i64>),
    Refresh(String),
    RefreshAll,
    Activate(String),
    Restart(String),
    DismissRestart,
    DismissError,
    #[cfg(target_os = "macos")]
    ShareDismissed,
    Workbench,
    Add,
}
impl EventEmitter<Intent> for QuotaPopoverView {}

#[derive(Default)]
pub struct QuotaPopoverView {
    pub state: AccountsState,
    pub mounted: bool,
    pub fit_window: bool,
    pub anchor_bottom: bool,
    pub body_scroll: ScrollHandle,
    pub panel_height: Rc<std::cell::Cell<f32>>,
    pub minute_clock: Option<Task<()>>,
    pub mode: crate::theme::ThemeMode,
    pub locale: Locale,
    pub expanded: BTreeSet<String>,
    pub last_expand: Option<std::time::Instant>,
    pub notice: Option<String>,
    pub notice_error: bool,
    pub restart_client: Option<String>,
    /// 重启按钮要重启的那个账号 id（`RestartOffer.accountId`）。
    pub restart_account: Option<String>,
    pub auto_refresh_open: bool,
    pub context_menu_account: Option<String>,
    pub context_menu_position: Point<Pixels>,
    pub auto_refresh_slots: std::collections::HashMap<String, AutoRefreshSlot>,
    pub capturing: bool,
    pub sharing: bool,
    pub share_copied: bool,
    pub share_feedback: Option<Task<()>>,
    pub share_request: Option<Task<()>>,
    pub share_picker_open: bool,
    pub capture_height: Rc<std::cell::Cell<f32>>,
    pub capture_offset: f32,
    pub bridge: Option<Rc<dyn AccountsBridge>>,
}

impl QuotaPopoverView {
    fn commit_order(&self, cx: &mut Context<Self>) {
        if self.mounted {
            cx.emit(Intent::OrderChanged);
        } else {
            self.state.persist_order(self.bridge.as_deref());
        }
    }

    fn groups(&self) -> Vec<PopoverAgentGroup> {
        build_popover_agent_groups(
            &self.state.agents,
            &self.state.accounts,
            &self.state.live,
            Some(&self.state.account_order),
        )
    }
}

impl Render for QuotaPopoverView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.capturing {
            let height = self.capture_height.clone();
            let mut long = div()
                .id("quota-popover-long")
                .absolute()
                .top(px(-self.capture_offset))
                .left(px(0.))
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(12.))
                .bg(Token::Panel.color(self.mode))
                .text_color(Token::Fg.color(self.mode))
                .child(
                    canvas(
                        move |bounds, _, _| height.set(f32::from(bounds.size.height)),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );
            for group in &self.groups() {
                long = long.child(self.group_el(group, cx));
            }
            return long.test_support().into_any_element();
        }
        if self.state.accounts.iter().any(|account| {
            account.usage.as_ref().is_some_and(|usage| {
                usage
                    .windows
                    .iter()
                    // 停用的窗口也画牌与匀速线，一样要按分钟重画。
                    .any(|window| window.resets_at.is_some())
            })
        }) {
            self.minute_clock
                .get_or_insert_with(|| super::usage_section_view::minute_clock(cx));
        } else {
            self.minute_clock = None;
        }
        let locale = self.locale;
        let groups = self.groups();
        let mode = self.mode;
        let mut panel = div()
            .text_color(Token::Fg.color(mode))
            .id("quota-popover-panel")
            .max_h(px(super::quota_popover::QUOTA_POPOVER_MAX_H))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .w(px(super::quota_popover::QUOTA_POPOVER_W))
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Card.color(mode))
            .child(self.header(&groups, cx));
        panel = panel.children(self.feedback(cx));
        if groups.is_empty() {
            panel = panel.child(self.empty(cx));
        } else {
            let mut scroll = div()
                .id("quota-popover-scroll")
                .p(px(8.))
                .gap(px(7.))
                .max_h(px(super::quota_popover::QUOTA_POPOVER_BODY_MAX_H))
                .min_h(px(0.))
                .overflow_y_scroll()
                .track_scroll(&self.body_scroll)
                .relative()
                .child(crate::chrome::reorder::scroll_body(&self.body_scroll, cx))
                .flex()
                .flex_col();
            for group in &groups {
                scroll = scroll.child(self.group_el(group, cx));
            }
            panel = panel.child(scroll.test_support());
        }
        let interval = self.state.auto_refresh_interval;
        let menu = self.auto_refresh_open.then(|| {
            let count = eligible_count(
                &self.state.accounts,
                &self.auto_refresh_slots,
                chrono::Utc::now().timestamp_millis(),
            );
            super::view::refresh_menu(
                ("quota-popover-auto", self.menu_height()),
                mode,
                locale,
                interval,
                count,
                cx,
                Self::set_auto_refresh_interval,
            )
        });
        let ink = if interval.is_some() {
            Token::FgMuted
        } else {
            Token::FgFaint
        }
        .color(mode);
        let trigger = div()
            .id("quota-popover-auto-trigger")
            .flex()
            .items_center()
            .gap(px(4.))
            .cursor_pointer()
            .h(px(24.))
            .px(px(7.))
            .rounded(px(6.))
            .text_size(px(10.))
            .text_color(ink)
            .font_weight(FontWeight::SEMIBOLD)
            .when(self.auto_refresh_open, |el| {
                el.bg(Token::PanelActive.color(mode))
            })
            .when(!self.auto_refresh_open, |el| {
                el.hover(move |s| s.bg(Token::PanelHover.color(mode)))
            })
            .child(crate::icons::icon("clock", 11., ink))
            .child(auto_refresh_trigger_label(locale, interval))
            .child(crate::icons::icon(
                "chevronDown",
                10.,
                Token::FgFaint.color(mode),
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.auto_refresh_open = !this.auto_refresh_open;
                cx.notify();
            }))
            .test_support();
        let footer = div()
            .id("quota-popover-footer")
            .h(px(super::quota_popover::QUOTA_POPOVER_FOOTER_H))
            .px(px(10.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(mode))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(11.))
            .flex_shrink_0()
            .child(crate::chrome::menu_at(
                trigger,
                menu.map(|menu| div().relative().top(px(4.)).child(menu)),
                Anchor::TopLeft,
                cx,
                |p| p.auto_refresh_open = false,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        footer_action("quota-popover-add", Token::FgMuted, mode)
                            .child(crate::icons::icon("plus", 11., Token::FgMuted.color(mode)))
                            .child(t(locale, "quotaPopover.addShort"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Intent::Add)))
                            .test_support(),
                    )
                    .child(
                        footer_action("quota-popover-footer-workbench", Token::AccentFg, mode)
                            .child(t(locale, "quotaPopover.workbenchShort"))
                            .child(crate::icons::icon(
                                "chevronRight",
                                11.,
                                Token::AccentFg.color(mode),
                            ))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Intent::Workbench)))
                            .test_support(),
                    ),
            )
            .test_support();
        panel = panel.child(footer);
        if let Some(id) = self.context_menu_account.as_deref() {
            panel = panel.children(super::account_context_menu_view::overlay(
                self,
                id,
                self.context_menu_position,
                cx,
            ));
        }
        self.fit_panel(panel.test_support(), cx)
    }
}

fn footer_action(id: &'static str, token: Token, mode: crate::theme::ThemeMode) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(3.))
        .h(px(24.))
        .px(px(7.))
        .rounded(px(6.))
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(token.color(mode))
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
}

impl QuotaPopoverView {
    fn header(&self, groups: &[PopoverAgentGroup], cx: &mut Context<Self>) -> AnyElement {
        let mode = self.mode;
        let locale = self.locale;
        let alerts = count_popover_alerts(groups);
        let mut title = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .flex_1()
            .min_w(px(0.))
            .child(crate::icons::icon(
                "gauge",
                14.,
                Token::AccentFg.color(mode),
            ))
            .child(
                div()
                    .id("quota-popover-title")
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .child(t(locale, "quotaPopover.title"))
                    .test_support(),
            );
        if let Some(group) = super::quota_popover::first_popover_alert(groups)
            && let Some(account) = &group.primary
        {
            let id = account.id.clone();
            let tip = tf(
                locale,
                if alerts > 1 {
                    "quotaPopover.alertsJumpMany"
                } else {
                    "quotaPopover.alertsJump"
                },
                &[("name", &group.agent_name), ("count", &alerts.to_string())],
            );
            title = title.child(
                div()
                    .id("quota-popover-alerts")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .rounded_full()
                    .px(px(6.))
                    .h(px(18.))
                    .border_1()
                    .bg(Token::DangerBg.color(mode))
                    .border_color(Token::DangerBorder.color(mode))
                    .aria_label(tip.clone())
                    .tooltip(crate::chrome::tip(tip))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Intent::Reveal(id.clone()))))
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::DangerFg.color(mode))
                    .child(tf(
                        locale,
                        "quotaPopover.alertsCount",
                        &[("count", &alerts.to_string())],
                    ))
                    .test_support(),
            );
        }
        let action = |id: &'static str, label| {
            div()
                .id(id)
                .aria_label(label)
                .tooltip(crate::chrome::tip(label))
                .flex()
                .items_center()
                .justify_center()
                .size(px(26.))
                .rounded(px(7.))
                .border_1()
                .border_color(transparent_black())
        };
        let muted = Token::FgMuted.color(mode);
        let masked = self.state.privacy_mode;
        let privacy = action(
            "quota-popover-privacy",
            t(
                locale,
                if masked {
                    "accountsPage.privacyShow"
                } else {
                    "accountsPage.privacyHide"
                },
            ),
        )
        .cursor_pointer()
        .when(masked, |el| {
            el.bg(Token::AccentSoft.color(mode))
                .border_color(Token::AccentSoftEdge.color(mode))
        })
        .when(!masked, |el| {
            el.hover(move |s| s.bg(Token::PanelHover.color(mode)))
        })
        .child(crate::icons::icon(
            if masked { "eyeOff" } else { "eye" },
            14.,
            if masked {
                Token::AccentFg.color(mode)
            } else {
                muted
            },
        ))
        .on_click(cx.listener(|view, _, _, cx| {
            view.state.toggle_privacy();
            cx.emit(Intent::Privacy(view.state.privacy_mode));
            cx.notify();
        }))
        .test_support();
        let busy = self.state.batch_refreshing;
        let disabled = busy
            || self.state.accounts.is_empty()
            || self.state.busy_id.is_some()
            || self.state.batch_busy.is_some();
        let refresh = action(
            "quota-popover-refresh-all",
            t(
                locale,
                if busy {
                    "accountsPage.refreshingAll"
                } else {
                    "accountsPage.refreshAll"
                },
            ),
        )
        .when(disabled && !busy, |el| el.opacity(0.45))
        .child(if busy {
            crate::icons::spin("quota-all-spin".into(), "refresh", 14., muted, cx)
        } else {
            crate::icons::icon("refresh", 14., muted)
        })
        .when(!disabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .on_click(cx.listener(|view, _, _, cx| {
                    if view.mounted {
                        cx.emit(Intent::RefreshAll);
                        return;
                    }
                    let ids: Vec<_> = view
                        .state
                        .accounts
                        .iter()
                        .map(|row| row.id.clone())
                        .collect();
                    for id in ids {
                        view.quota_refresh(&id, cx);
                    }
                }))
        })
        .test_support();
        let share = action(
            "quota-popover-share-shot",
            t(locale, "quotaPopover.shareLongShot"),
        )
        .when(
            groups.is_empty()
                || (self.sharing && cx.reduce_motion())
                || (self.share_picker_open && !self.share_copied),
            |el| el.opacity(0.45),
        )
        .when(
            !self.sharing && !self.share_picker_open && !groups.is_empty(),
            |el| {
                el.cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    .on_click(
                        cx.listener(|view, _, window, cx| view.share(window.window_handle(), cx)),
                    )
            },
        )
        .child(if self.share_copied {
            crate::icons::icon("check", 14., Token::Ok.color(mode))
        } else if self.sharing && !cx.reduce_motion() {
            div()
                .child(crate::icons::icon("share", 14., muted))
                .with_animation(
                    "quota-share-pulse",
                    Animation::new(std::time::Duration::from_millis(1200))
                        .repeat()
                        .with_max_fps(20.),
                    |el, phase| el.opacity(0.7 + 0.3 * (phase * std::f32::consts::TAU).cos()),
                )
                .into_any_element()
        } else {
            crate::icons::icon("share", 14., muted)
        })
        .test_support();
        div()
            .id("quota-popover-header")
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(super::quota_popover::QUOTA_POPOVER_HEADER_H))
            .px(px(12.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(Token::BorderSoft.color(mode))
            .child(title)
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .child(privacy)
                    .child(refresh)
                    .child(share),
            )
            .test_support()
            .into_any_element()
    }
}
