//! 额度速览窗面板的骨架（Kit 的 `quota_popover_view.rs` + `view/{layout,group,alternates}`
//! 的页壳部分）：标题栏（告警 / 隐私 / 全部刷新 / 分享）、反馈条（错误 / 重启 / 通知）、
//! 分组列表、底栏（自动刷新 / 添加 / 工作台）。分组与行的画法在
//! [`super::super::quota_popover_rows`]，意图分发在 [`super::intents`]。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::super::auto_refresh::eligible_count;
use super::super::quota_popover::{
    PopoverAgentGroup, QUOTA_POPOVER_BODY_MAX_H, QUOTA_POPOVER_FOOTER_H, QUOTA_POPOVER_HEADER_H,
    QUOTA_POPOVER_MAX_H, QUOTA_POPOVER_W, build_popover_agent_groups, count_popover_alerts,
    first_popover_alert,
};
use super::super::quota_popover_view::{NoticeTone, PanelCx, QuotaPopoverPanel};
use super::intents::{QuotaIntent, forward_or_local};
use crate::i18n::{t, tf};
use crate::theme::{ThemeMode, Token};

/// 面板的整幅视图：标题栏 + 反馈条 + 分组列表 + 底栏（右键菜单锚在它那一行上）。
pub(super) fn panel_body(panel: &QuotaPopoverPanel, cx: &PanelCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let groups = panel.groups();
    let mut body = view()
        .test_id("quota-popover-panel")
        .text_color(Token::Fg.color(mode))
        .max_h(px(QUOTA_POPOVER_MAX_H))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .w(px(QUOTA_POPOVER_W))
        .rounded(px(16.0))
        .map(|el| crate::material::Surface::Modal.style(el, mode))
        .child(header(panel, &groups, cx));
    // 反馈条会来去（刷新失败的回包带进来、点叉或重试收走）：各占自己的区域，不参与面板
    // 这一列里无键兄弟的对位（[`Cx::transient`]）。直接做兄弟的话它一出现，下面的分组列表
    // 就被顶到别的节点上整块重来，滚回顶上。
    body = body.child(cx.transient(move |panel, cx| feedback(panel, cx, mode)));
    if groups.is_empty() {
        body = body.child(empty_body(panel, cx, mode));
    } else {
        let rows: Vec<AnyElement> = groups
            .iter()
            .map(|group| super::super::quota_popover_rows::group_el(panel, group, cx, mode))
            .collect();
        // 滚动容器照 Kit 的做法自己带着内边距、行距和高度上限，按内容定高：行滚到面板边上
        // 才被裁掉。外面再包一层只给上限不行——那一层塌不到内容上，列表会长出面板。
        // `flex_shrink(1)`：面板顶到上限时它让位（反馈条进来，列表短一截，底栏不挪窝）。
        // Kit 的 GPUI 默认 `flex-shrink: 1`，nsh 取 React Native 的默认值 0，不写死不让。
        body = body.child(
            crate::chrome::reorder::drag_scroll(
                rows,
                super::super::quota_popover_rows::POPOVER_ROWS,
                7.0,
            )
                .p(px(8.0))
                .max_h(px(QUOTA_POPOVER_BODY_MAX_H))
                .flex_shrink(1.0)
                .into_element(),
        );
    }
    // 开着的右键菜单不在这里画：它锚在被右键的那一行上（组卡、备选行各自经
    // `panel_row_menu` 挂），照 Kit 托盘速览窗的做法。
    body.child(footer(panel, cx, mode)).into_element()
}

impl QuotaPopoverPanel {
    pub(in crate::pages::accounts) fn groups(&self) -> Vec<PopoverAgentGroup> {
        build_popover_agent_groups(
            &self.state.agents,
            &self.state.accounts,
            &self.state.live,
            Some(&self.state.account_order),
        )
    }

    /// 面板的根视图（给 `Cx::view` 用）。
    pub(crate) fn panel_root(panel: &QuotaPopoverPanel, cx: &PanelCx) -> AnyElement {
        panel_body(panel, cx)
    }
}

/// ===== 页面一侧的浮层（遮罩 + 居中；Kit 的 quota_popover_layer）=====
///
/// 画遮罩的文件必须同文件铺 [`crate::material::Surface::Modal`]（`material.rs` 的守卫），
/// 所以这一段和 [`panel_body`] 同住一个文件。
impl super::super::view::AccountsPage {
    /// 页内浮层：居中的浮层 + 遮罩。分享态（nsh 降级里不存在）不收。
    ///
    /// 面板的内容直接画在挂它的那个渲染函数里（按位置对回去），不套面板自己的视图区域：
    /// 套在别的渲染函数里的子状态视图会跟着那一轮一轮重来
    /// （[`crate::page`] 的 `a_child_view_nested_in_a_render_…`），面板的滚动位置、展开着的
    /// 组每轮都丢。托盘那扇窗里面板是根，照旧走 [`QuotaPopoverPanel::panel_root`]。
    pub fn quota_popover_layer(&self, cx: &super::super::view::PageCx) -> AnyElement {
        let content = self
            .quota_panel
            .clone()
            .map(|panel| panel.read(|state| panel_body(state, &panel)));
        view()
            .test_id("quota-popover-layer")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                view()
                    .test_id("quota-popover-scrim")
                    .absolute()
                    .inset_0()
                    .child(crate::chrome::modal_backdrop())
                    .on_press(cx.listener(|page, cx, _: &PressEvent| {
                        if !page.quota_share_active() {
                            page.close_quota_popover(cx);
                        }
                    })),
            )
            .child(
                view()
                    .test_id("quota-popover-anchor")
                    .relative()
                    .child(content.unwrap_or_else(|| view().into_element())),
            )
            .into_element()
    }
}

/// 标题栏：标题 + 告警胶囊（跳到要关注的组）+ 隐私 + 全部刷新 + 分享。
fn header(panel: &QuotaPopoverPanel, groups: &[PopoverAgentGroup], cx: &PanelCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let locale = panel.locale;
    let alerts = count_popover_alerts(groups);
    let mut title = view()
        .flex()
        .items_center()
        .gap(px(6.0))
        .flex_1()
        .min_w(px(0.0))
        .child(crate::icons::icon("gauge", 14.0, Token::AccentFg.color(mode)))
        .child(
            view()
                .test_id("quota-popover-title")
                .min_w(px(0.0))
                .flex_1()
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .child(text(t(locale, "quotaPopover.title").to_owned()).truncate()),
        );
    if let Some(group) = first_popover_alert(groups)
        && let Some(account) = &group.primary
    {
        let id = account.id.clone();
        title = title.child(
            view()
                .test_id("quota-popover-alerts")
                .label(tf(
                    locale,
                    if alerts > 1 {
                        "quotaPopover.alertsJumpMany"
                    } else {
                        "quotaPopover.alertsJump"
                    },
                    &[("name", &group.agent_name), ("count", &alerts.to_string())],
                ))
                .cursor_pointer()
                .flex()
                .items_center()
                .flex_shrink_0()
                .rounded_full()
                .px(px(6.0))
                .h(px(18.0))
                .border_1()
                .bg(Token::DangerBg.color(mode))
                .border_color(Token::DangerBorder.color(mode))
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::DangerFg.color(mode))
                .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                    forward_or_local(panel, cx, QuotaIntent::Reveal(id.clone()));
                }))
                .child(tf(locale, "quotaPopover.alertsCount", &[("count", &alerts.to_string())])),
        );
    }
    let action = |id: &'static str| {
        view()
            .test_id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(transparent_black())
    };
    let muted = Token::FgMuted.color(mode);
    let masked = panel.state.privacy_mode;
    let privacy = action("quota-popover-privacy")
        .cursor_pointer()
        .when(masked, |el| {
            el.bg(Token::AccentSoft.color(mode))
                .border_color(Token::AccentSoftEdge.color(mode))
        })
        .child(crate::icons::icon(
            if masked { "eyeOff" } else { "eye" },
            14.0,
            if masked { Token::AccentFg.color(mode) } else { muted },
        ))
        .on_press(cx.listener(|panel, cx, _: &PressEvent| {
            panel.state.toggle_privacy();
            forward_or_local(panel, cx, QuotaIntent::Privacy);
        }));
    let busy = panel.state.batch_refreshing;
    let disabled = busy
        || panel.state.accounts.is_empty()
        || panel.state.busy_id.is_some()
        || panel.state.batch_busy.is_some();
    let refresh = action("quota-popover-refresh-all")
        .when(disabled && !busy, |el| el.opacity(0.45))
        .child(if busy {
            crate::icons::spin("quota-all-spin".to_owned(), "refresh", 14.0, muted)
        } else {
            crate::icons::icon("refresh", 14.0, muted)
        })
        .when(!disabled, |el| {
            el.cursor_pointer().on_press(cx.listener(|panel, cx, _: &PressEvent| {
                forward_or_local(panel, cx, QuotaIntent::RefreshAll);
            }))
        });
    let share = action("quota-popover-share-shot")
        .when(groups.is_empty() || panel.sharing, |el| el.opacity(0.45))
        .when(!panel.sharing && !groups.is_empty(), |el| {
            el.cursor_pointer()
                .on_press(cx.listener(|panel, cx, _: &PressEvent| panel.share_long_shot(cx)))
        })
        .child(crate::icons::icon("share", 14.0, muted));
    view()
        .test_id("quota-popover-header")
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(QUOTA_POPOVER_HEADER_H))
        .px(px(12.0))
        .flex_shrink_0()
        .border_b_1()
        .border_color(Token::BorderSoft.color(mode))
        .child(title)
        .child(
            view().flex().gap(px(4.0)).child(privacy).child(refresh).child(share),
        )
        .into_element()
}

/// 反馈条：错误横幅（带重试）、重启条（重启 + 关闭）、通知条（复制回话、长截图不支持的
/// 说明这类一次性的话，停一会儿自己收）。三条共用 [`strip`]，先后照 Kit，挂在标题栏下面。
fn feedback(panel: &QuotaPopoverPanel, cx: &PanelCx, mode: ThemeMode) -> Vec<AnyElement> {
    let mut bars = Vec::new();
    let banner = panel.state.banner.as_ref();
    // 横幅优先，没有横幅时退到账号快照上的错误（引导时索引读不出来那一种）。
    if let Some(message) = banner
        .map(|banner| &banner.text)
        .or(panel.state.error.as_ref())
        .filter(|message| !message.is_empty())
    {
        let retry = banner
            .and_then(|banner| banner.retry_id.as_deref())
            .filter(|id| !id.is_empty())
            .map(|_| {
                icon_button(
                    "quota-popover-error-retry",
                    t(panel.locale, "quotaPopover.retry"),
                    "refresh",
                    Token::DangerFg,
                    mode,
                )
                .on_press(cx.listener(|panel, cx, _: &PressEvent| panel.quota_retry_error(cx)))
            });
        bars.push(
            strip(
                "quota-popover-error",
                "quota-popover-error-text",
                message.clone(),
                true,
                "alertTriangle",
                mode,
            )
            .when_some(retry, |el, retry| el.child(retry))
            .child(
                icon_button(
                    "quota-popover-error-close",
                    t(panel.locale, "quotaPopover.dismissError"),
                    "x",
                    Token::DangerFg,
                    mode,
                )
                .on_press(cx.listener(|panel, cx, _: &PressEvent| {
                    forward_or_local(panel, cx, QuotaIntent::DismissError);
                })),
            )
            .into_element(),
        );
    }
    if let (Some(id), Some(client)) = (&panel.restart_account, &panel.restart_client) {
        let id = id.clone();
        let client = client.clone();
        // 正在重启的就是这个账号：按钮换成一枚转圈的刷新图标（Kit 的 `quota-restart-spin`）。
        let busy = panel.state.busy_id.as_deref() == Some(id.as_str());
        let restart = t(panel.locale, "accountsPage.restartClient").to_owned();
        let action = view()
            .test_id("quota-popover-restart-button")
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(22.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .font_weight(FontWeight::SEMIBOLD)
            .label(restart.clone());
        let action = if busy {
            action.child(crate::icons::spin(
                "quota-restart-spin".to_owned(),
                "refresh",
                12.0,
                Token::AccentFg.color(mode),
            ))
        } else {
            action
                .cursor_pointer()
                .hover(|s| s.bg(Token::PanelHover.color(mode)))
                .child(restart)
                .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                    forward_or_local(panel, cx, QuotaIntent::Restart(id.clone()));
                }))
        };
        bars.push(
            strip(
                "quota-popover-restart",
                "quota-popover-restart-text",
                tf(
                    panel.locale,
                    "accountsPage.restartHint",
                    &[("client", &client)],
                )
                .to_owned(),
                false,
                "refresh",
                mode,
            )
            .py(px(4.0))
            .pr(px(4.0))
            .child(action)
            .child(
                icon_button(
                    "quota-popover-restart-close",
                    t(panel.locale, "common.close"),
                    "x",
                    Token::AccentFg,
                    mode,
                )
                .on_press(cx.listener(|panel, cx, _: &PressEvent| {
                    forward_or_local(panel, cx, QuotaIntent::DismissRestart);
                })),
            )
            .into_element(),
        );
    }
    if let Some((notice, tone)) = panel.notice.as_ref() {
        bars.push(
            strip(
                "quota-popover-notice",
                "quota-popover-notice-text",
                notice.clone(),
                *tone == NoticeTone::Error,
                match tone {
                    NoticeTone::Error => "alertTriangle",
                    NoticeTone::Success => "checkCircle",
                    NoticeTone::Info => "info",
                },
                mode,
            )
            .into_element(),
        );
    }
    bars
}

/// 反馈条的骨架（Kit 的 `strip`）：左边一枚 12 的图标，右边一段最多两行的小字；圆角 8、
/// 1pt 描边。出错的三色取 Danger，其余取 Accent。
fn strip(
    id: &'static str,
    text_id: &'static str,
    message: String,
    error: bool,
    icon: &'static str,
    mode: ThemeMode,
) -> View {
    let (ink, edge, bg) = if error {
        (Token::DangerFg, Token::DangerBorder, Token::DangerBg)
    } else {
        (Token::AccentFg, Token::AccentSoftEdge, Token::AccentSoft)
    };
    view()
        .test_id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.0))
        .mx(px(8.0))
        .mt(px(6.0))
        .mb(px(2.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(edge.color(mode))
        .bg(bg.color(mode))
        .text_color(ink.color(mode))
        .text_size(px(10.0))
        .line_height(px(15.0))
        .child(crate::icons::icon(icon, 12.0, ink.color(mode)))
        .child(
            view()
                .test_id(text_id)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(2)
                .child(text(message)),
        )
}

/// 反馈条右端的图标小钮（Kit 的 `button`）：20×20、圆角 5、悬停换底；label 进无障碍树，
/// 也是它的提示条。
fn icon_button(
    id: &'static str,
    label: &str,
    icon: &'static str,
    ink: Token,
    mode: ThemeMode,
) -> View {
    let label = label.to_owned();
    view()
        .test_id(id)
        .label(label.clone())
        .tooltip(crate::chrome::tip(label))
        .size(px(20.0))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .rounded(px(5.0))
        .cursor_pointer()
        .hover(|s| s.bg(Token::PanelHover.color(mode)))
        .child(crate::icons::icon(
            icon,
            if icon == "refresh" { 11.0 } else { 12.0 },
            ink.color(mode),
        ))
}

/// 没有任何账号时的空态：说明 + 「打开工作台」。
fn empty_body(panel: &QuotaPopoverPanel, cx: &PanelCx, mode: ThemeMode) -> AnyElement {
    view()
        .test_id("quota-popover-empty")
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.0))
        .py(px(28.0))
        .text_size(px(11.0))
        .text_color(Token::FgMuted.color(mode))
        .child(text(t(panel.locale, "quotaPopover.emptyTitle")))
        .child(
            view()
                .test_id("quota-popover-empty-hint")
                .text_size(px(10.0))
                .text_color(Token::FgFaint.color(mode))
                .child(text(t(panel.locale, "quotaPopover.emptyHint"))),
        )
        .child(
            view()
                .test_id("quota-popover-empty-cta")
                .cursor_pointer()
                .mt(px(4.0))
                .h(px(24.0))
                .px(px(10.0))
                .rounded(px(7.0))
                .bg(Token::Accent.color(mode))
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::OnAccent.color(mode))
                .on_press(cx.listener(|panel, cx, _: &PressEvent| {
                    forward_or_local(panel, cx, QuotaIntent::Workbench);
                }))
                .child(t(panel.locale, "quotaPopover.workbenchShort")),
        )
        .into_element()
}

/// 底栏：自动刷新下拉 + 「添加」+「工作台」。
fn footer(panel: &QuotaPopoverPanel, cx: &PanelCx, mode: ThemeMode) -> AnyElement {
    let locale = panel.locale;
    let interval = panel.state.auto_refresh_interval;
    let menu = panel.auto_refresh_open.then(|| {
        let count = eligible_count(
            &panel.state.accounts,
            &panel.auto_refresh_slots,
            chrono::Utc::now().timestamp_millis(),
        );
        auto_refresh_menu(panel, cx, interval, count)
    });
    let ink = if interval.is_some() {
        Token::FgMuted
    } else {
        Token::FgFaint
    }
    .color(mode);
    let trigger = view()
        .test_id("quota-popover-auto-trigger")
        .flex()
        .items_center()
        .gap(px(4.0))
        .cursor_pointer()
        .h(px(24.0))
        .px(px(7.0))
        .rounded(px(6.0))
        .text_size(px(10.0))
        .text_color(ink)
        .font_weight(FontWeight::SEMIBOLD)
        .when(panel.auto_refresh_open, |el| {
            el.bg(Token::PanelActive.color(mode))
        })
        .child(crate::icons::icon("clock", 11.0, ink))
        .child(super::super::auto_refresh::auto_refresh_trigger_label(locale, interval))
        .child(crate::icons::icon("chevronDown", 10.0, Token::FgFaint.color(mode)))
        .on_press(cx.listener(|panel, cx, _: &PressEvent| {
            panel.auto_refresh_open = !panel.auto_refresh_open;
            cx.notify();
        }));
    view()
        .test_id("quota-popover-footer")
        .h(px(QUOTA_POPOVER_FOOTER_H))
        .px(px(10.0))
        .border_t_1()
        .border_color(Token::BorderSoft.color(mode))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(11.0))
        .flex_shrink_0()
        .child(crate::chrome::menu_at(
            trigger,
            menu,
            crate::chrome::Anchor::TopLeft,
            // 触发器 24 高。Kit 的面板离它 10，菜单在面板里再往下垫 4：菜单面离触发器 6。
            crate::chrome::menu_gap(crate::chrome::Anchor::TopLeft, 24.0) - 4.0,
            cx,
            |panel: &mut QuotaPopoverPanel| panel.auto_refresh_open = false,
        ))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    view()
                        .test_id("quota-popover-add")
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .h(px(24.0))
                        .px(px(7.0))
                        .rounded(px(6.0))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::FgMuted.color(mode))
                        .child(crate::icons::icon("plus", 11.0, Token::FgMuted.color(mode)))
                        .child(t(locale, "quotaPopover.addShort"))
                        .on_press(cx.listener(|panel, cx, _: &PressEvent| {
                            forward_or_local(panel, cx, QuotaIntent::Add);
                        })),
                )
                .child(
                    view()
                        .test_id("quota-popover-footer-workbench")
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .h(px(24.0))
                        .px(px(7.0))
                        .rounded(px(6.0))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::AccentFg.color(mode))
                        .child(t(locale, "quotaPopover.workbenchShort"))
                        .child(crate::icons::icon("chevronRight", 11.0, Token::AccentFg.color(mode)))
                        .on_press(cx.listener(|panel, cx, _: &PressEvent| {
                            forward_or_local(panel, cx, QuotaIntent::Workbench);
                        })),
                ),
        )
        .into_element()
}

/// 自动刷新的下拉菜单（Kit 的 `view::refresh_menu` 同款选项与预览）。
fn auto_refresh_menu(
    panel: &QuotaPopoverPanel,
    cx: &PanelCx,
    interval: Option<i64>,
    count: usize,
) -> AnyElement {
    let locale = panel.locale;
    let mode = crate::theme::mode().get();
    let mut menu = view()
        .test_id("quota-popover-auto-panel")
        .flex()
        .flex_col()
        .rounded(px(10.0))
        .overflow_hidden();
    for option in super::super::auto_refresh::AUTO_REFRESH_OPTIONS {
        let key = option.map_or_else(|| "off".to_string(), |ms| ms.to_string());
        let label = super::super::auto_refresh::format_auto_refresh_option(locale, option);
        menu = menu.child(
            view()
                .test_id(format!("quota-popover-auto-opt-{key}").as_str())
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(14.0))
                .w(px(190.0))
                .h(px(28.0))
                .px(px(10.0))
                .text_size(px(11.0))
                .when(interval == option, |el| {
                    el.bg(Token::PanelActive.color(mode))
                })
                .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                    panel.set_auto_refresh_interval(option, cx);
                }))
                .child(label)
                .when(interval == option, |el| {
                    el.child(crate::icons::icon("check", 12.0, Token::AccentFg.color(mode)))
                }),
        );
    }
    if interval.is_some() {
        let preview = super::super::auto_refresh::auto_refresh_preview_text(locale, interval, count);
        menu = menu.child(
            view()
                .test_id("quota-popover-auto-preview")
                .px(px(10.0))
                .py(px(6.0))
                .text_size(px(10.0))
                .text_color(Token::FgFaint.color(mode))
                .child(preview),
        );
    }
    menu.into_element()
}
