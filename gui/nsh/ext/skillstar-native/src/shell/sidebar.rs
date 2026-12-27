//! 侧栏：品牌、Skills / Accounts 两层的切换、Skills 导航、归页面的两块（账号页的供应商
//! rail、技能页的 GitHub 入口）和底部的收起 / 主题 / 设置。

use nsh_core::prelude::*;

use crate::{
    caption,
    chrome,
    i18n,
    icons::icon,
    layout::{NAV_GAP, NAV_ROW_H, NAV_STRIDE, RAIL_COLLAPSED_W, RAIL_W, SHELL_GAP},
    motion::DURATION_SM,
    nav::{PageId, RailMode, SKILLS_NAV},
    page::Cx,
    shell::Shell,
    theme::{ThemeMode, Token},
};
use crate::desktop_shell::view_menu_checked;

/// 品牌标点了打开的仓库。
pub(super) const REPOSITORY_URL: &str = "https://github.com/xxww0098/SkillStar";

thread_local! {
    /// 品牌标编好的 `data:` URI：Kit 里那同一张 PNG（这份图的 SVG 用了滤镜和遮罩，
    /// nsh 的 SVG 渲染器不画）。侧栏每回重画都要用，编一次就够。
    static BRAND: SharedString = crate::embedded_image::raster_uri(include_bytes!(
        "../../../../assets/brand/skillstar.png"
    ))
    .unwrap_or_default();
}

/// 红绿灯车道比侧栏内边距多出来的那一点：品牌标贴着车道下沿。
const LANE_TRIM: f32 = 1.5;

/// 侧栏整条。
pub(super) fn render(shell: &Shell, cx: &Cx<Shell>) -> AnyElement {
    let mode = crate::theme::mode().get();
    let state = &shell.state;
    let collapsed = state.collapsed;
    let rail_w = if collapsed { RAIL_COLLAPSED_W } else { RAIL_W };
    let lane = caption::lane();
    let mut rail = view()
        .flex()
        .flex_col()
        .w(px(rail_w))
        .h_full()
        .ml(px(SHELL_GAP))
        .p(px(SHELL_GAP))
        .gap(px(2.0))
        .text_color(Token::Fg.color(mode));
    if lane > 0.0 {
        rail = rail.child(
            view()
                .test_id("sidebar-top-drag")
                .window_drag(true)
                .flex_shrink_0()
                .h(px((lane - SHELL_GAP - LANE_TRIM).max(0.0)))
                .w_full(),
        );
    }
    rail = rail
        .child(brand(shell))
        .child(switcher(shell, cx))
        .child(nav(shell, cx));
    let accounts = shell
        .pages
        .iter()
        .find(|page| page.id == PageId::Accounts)
        .and_then(|page| page.host.rail(collapsed))
        .unwrap_or_else(|| view().into_element());
    // 供应商多的时侯这一栏只在留给它的高度里滚：nsh 的滚动容器不像 Kit 的 `div` 那样自己
    // 让位，不给它弹性高度的话它长到内容那么高，把 GitHub 入口和页脚整个挤出窗外。
    let accounts_mode = state.rail_mode == RailMode::Accounts;
    let accounts_slot = crate::chrome::scroller()
        .test_id("sidebar-accounts-slot")
        .min_h(px(0.0))
        .mt(px(8.0))
        .map(|slot| {
            if accounts_mode {
                slot.flex_1()
            } else {
                slot.hidden()
            }
        })
        .child(accounts);
    rail = rail.child(accounts_slot);
    if !accounts_mode {
        // Skills 模式下那一栏不占位：留一块弹性的空白，把 GitHub 入口和页脚顶到底。
        rail = rail.child(view().flex_1());
    }
    if let Some(entry) = shell
        .pages
        .iter()
        .find_map(|page| page.host.sidebar_entry(collapsed))
    {
        rail = rail.child(entry);
    }
    rail.child(footer(shell, cx)).into_element()
}

/// 品牌：一行拖动区（整行能拖窗口），左边的标点了打开仓库。
fn brand(shell: &Shell) -> AnyElement {
    let mode = crate::theme::mode().get();
    let state = &shell.state;
    let collapsed = state.collapsed;
    let tagline = i18n::t(shell.locale, "sidebar.tagline").to_string();
    let brand_tip = i18n::t(shell.locale, "sidebar.openRepository").to_string();
    let mark = view()
        .test_id("sidebar-brand-mark")
        .role(AccessibilityRole::Button)
        .label(brand_tip.clone())
        .tooltip(chrome::tip(brand_tip))
        .cursor_pointer()
        .on_press(|_event: &PressEvent| {
            // 打开浏览器是平台的事，结果不用等。
            let _opened = open_url(REPOSITORY_URL);
        })
        .size(px(32.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .overflow_hidden()
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(
            // 图比框大一圈再往上提：和 Kit 侧栏一样只露中间八成。
            image(BRAND.with(Clone::clone))
                .w(px(40.0))
                .h(px(40.0))
                .flex_shrink_0()
                .mt(px(-4.0)),
        );
    let mut row = view()
        .window_drag(true)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .relative()
        .left(px(if state.current_page == PageId::PublisherDetail {
            4.0
        } else {
            0.0
        }))
        .px(px(if collapsed { 0.0 } else { 12.0 }))
        .pb(px(4.0))
        .child(mark);
    if !collapsed {
        row = row.child(
            view()
                .flex()
                .flex_col()
                .child(
                    text("SkillStar")
                        .text_size(px(13.0))
                        .font_weight(FontWeight::BOLD),
                )
                .child(
                    text(tagline)
                        .relative()
                        .top(px(-4.5))
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(mode)),
                ),
        );
    }
    row.into_element()
}

/// Skills / Accounts 两层的切换：轨道里一块滑动的胶囊，和两个模式按钮。
fn switcher(shell: &Shell, cx: &Cx<Shell>) -> AnyElement {
    let mode = crate::theme::mode().get();
    let state = &shell.state;
    let collapsed = state.collapsed;
    let rail_w = if collapsed { RAIL_COLLAPSED_W } else { RAIL_W };
    let track_w = rail_w - if collapsed { 12.0 } else { 24.0 };
    let slot_w = if collapsed {
        track_w - 10.0
    } else {
        (track_w - 12.0) / 2.0
    };
    let slot = if state.rail_mode == RailMode::Accounts { 1.0 } else { 0.0 };
    // 胶囊固定在轨道左上角，位置全靠位移：样式值一变，过渡从屏幕上的位置接着滑过去。
    let capsule = view()
        .test_id("mode-switch-motion")
        .absolute()
        .left(px(4.0))
        .top(px(4.0))
        .translate_x(px(if collapsed { 0.0 } else { (slot_w + 2.0) * slot }))
        .translate_y(px(if collapsed { 34.0 * slot } else { 0.0 }))
        .w(px(slot_w))
        .h(px(32.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::SegmentSelected.color(mode))
        .transition_transform()
        .duration(DURATION_SM as f32)
        .ease_in_out();
    let track = view()
        .relative()
        .flex()
        .map(|track| {
            if collapsed {
                track.flex_col().ml(px(-2.0))
            } else {
                track.ml(px(4.0))
            }
        })
        .w(px(track_w))
        .p(px(4.0))
        .gap(px(2.0))
        .h(px(if collapsed { 76.0 } else { 42.0 }))
        .flex_shrink_0()
        .rounded(px(21.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Well.color(mode))
        .child(capsule)
        .child(mode_button(
            shell,
            cx,
            "mode-skills",
            "sidebar.modeSkills",
            RailMode::Skills,
        ))
        .child(mode_button(
            shell,
            cx,
            "mode-accounts",
            "sidebar.modeAccounts",
            RailMode::Accounts,
        ));
    track.into_element()
}

fn mode_button(
    shell: &Shell,
    cx: &Cx<Shell>,
    id: &'static str,
    label_key: &'static str,
    target: RailMode,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let state = &shell.state;
    let collapsed = state.collapsed;
    let active = state.rail_mode == target;
    let label = i18n::t(shell.locale, label_key).to_string();
    let mut button = view()
        .test_id(id)
        .role(AccessibilityRole::Tab)
        .accessibility_state(AccessibilityState {
            selected: active,
            ..AccessibilityState::default()
        })
        .label(label.clone())
        .flex_1()
        .h(px(32.0))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .rounded(px(16.0))
        .text_size(px(11.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active {
            Token::Fg.color(mode)
        } else {
            Token::FgMuted.color(mode)
        })
        .cursor_pointer();
    if collapsed {
        button = button.tooltip(chrome::tip(label.clone()));
    }
    button
        .child(icon(
            if target == RailMode::Skills {
                "layoutGrid"
            } else {
                "users"
            },
            if collapsed { 16.0 } else { 14.0 },
            if active {
                Token::AccentFg.color(mode)
            } else {
                Token::FgMuted.color(mode)
            },
        ))
        .map(|button| {
            if collapsed {
                button
            } else {
                button.child(text(label))
            }
        })
        .on_press(cx.listener(move |shell, cx, _event: &PressEvent| {
            shell.state.set_rail_mode(target);
            cx.notify();
        }))
        .into_element()
}

/// Skills 导航：五条入口，选中盒滑到当前页那一行。
fn nav(shell: &Shell, cx: &Cx<Shell>) -> AnyElement {
    let mode = crate::theme::mode().get();
    let state = &shell.state;
    let collapsed = state.collapsed;
    let mut list = view()
        .relative()
        .flex()
        .flex_col()
        .gap(px(NAV_GAP))
        .w_full()
        .mt(px(8.0));
    if collapsed {
        list = list.w(px(44.0)).ml(px(-2.0));
    }
    if crate::nav::nav_box_shown(state.current_page) {
        list = list.child(
            view()
                .test_id("skills-nav-box")
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .translate_y(px(NAV_STRIDE * state.nav_slot as f32))
                .w_full()
                .h(px(NAV_ROW_H))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::SidebarBorder.color(mode))
                .bg(Token::PanelActive.color(mode))
                .transition_transform()
                .duration(DURATION_SM as f32)
                .ease_in_out(),
        );
    }
    for item in SKILLS_NAV {
        let selected = view_menu_checked(state.current_page, item.id);
        let label = i18n::t(shell.locale, item.label_key).to_string();
        let mut row = view()
            .test_id(item.dom_id)
            .role(AccessibilityRole::Tab)
            .accessibility_state(AccessibilityState {
                selected,
                ..AccessibilityState::default()
            })
            .label(label.clone())
            .h(px(NAV_ROW_H))
            .w_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .rounded(px(8.0))
            .text_size(px(13.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if selected {
                Token::Fg.color(mode)
            } else {
                Token::FgMuted.color(mode)
            });
        if collapsed {
            row = row
                .justify_center()
                .tooltip(chrome::tip(label.clone()));
        } else {
            row = row.gap(px(10.0)).px(px(10.0));
        }
        if !selected {
            row = row.hover(move |style| style.bg(Token::PanelHover.color(mode)));
        }
        row = row.child(icon(
            item.icon,
            if collapsed { 18.0 } else { 16.0 },
            if selected {
                item.icon_color.color(mode)
            } else {
                Token::FgMuted.color(mode)
            },
        ));
        if !collapsed {
            row = row.child(text(label));
        }
        list = list.child(
            row.on_press(cx.listener(move |shell, cx, _event: &PressEvent| {
                shell.state.set_current_page(item.id);
                cx.notify();
            })),
        );
    }
    // Accounts 模式下整块导航让位给供应商 rail（布局位置留着，不跳）。
    let list = if state.rail_mode == RailMode::Accounts {
        list.hidden()
    } else {
        list
    };
    list.into_element()
}

/// 底部三个按钮：收起 / 展开侧栏、换主题、设置。
fn footer(shell: &Shell, cx: &Cx<Shell>) -> AnyElement {
    let mode = crate::theme::mode().get();
    let state = &shell.state;
    let collapsed = state.collapsed;
    let detail = state.current_page == PageId::PublisherDetail;
    let collapse_label = i18n::t(
        shell.locale,
        if collapsed {
            "sidebar.expand"
        } else {
            "sidebar.collapse"
        },
    )
    .to_string();
    let collapse = rail_button("sidebar-collapse", collapse_label, mode)
        .relative()
        .left(px(if collapsed { 0.0 } else { -8.0 }))
        .size(px(28.0))
        .child(icon(
            if collapsed {
                "panelLeftOpen"
            } else {
                "panelLeftClose"
            },
            15.0,
            Token::FgMuted.color(mode),
        ))
        .on_press(cx.listener(|shell, cx, _event: &PressEvent| {
            shell.state.collapsed = !shell.state.collapsed;
            cx.notify();
        }));
    let theme = rail_button(
        "sidebar-theme",
        i18n::t(shell.locale, "settings.backgroundStyle").to_string(),
        mode,
    )
    .relative()
    .left(px(if collapsed {
        0.0
    } else if detail {
        4.0
    } else {
        0.0
    }))
    .size(px(28.0))
    .child(icon(
        if mode.is_light() { "sun" } else { "moon" },
        15.0,
        Token::FgMuted.color(mode),
    ))
    .on_press(cx.listener(|shell, cx, _event: &PressEvent| {
        let next = crate::theme::mode().get().toggled();
        shell.switch_theme(next, cx);
        cx.notify();
    }));
    let settings = rail_button(
        "sidebar-settings",
        i18n::t(shell.locale, "sidebar.settings").to_string(),
        mode,
    )
    .relative()
    .left(px(if collapsed {
        0.0
    } else if detail {
        16.0
    } else {
        8.0
    }))
    .size(px(28.0))
    .map(|button| {
        if state.settings_open {
            button.bg(Token::PanelActive.color(mode))
        } else {
            button
        }
    })
    .child(icon(
        "settings",
        15.0,
        if state.settings_open {
            Token::Fg.color(mode)
        } else {
            Token::FgMuted.color(mode)
        },
    ))
    .on_press(cx.listener(|shell, cx, _event: &PressEvent| {
        shell.open_settings();
        cx.notify();
    }));
    let footer = view()
        .flex()
        .flex_shrink_0()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(4.0))
        .pt(px(8.0))
        .pb(px(16.0))
        .border_t_1()
        .border_color(Token::Border.color(mode));
    let footer = if collapsed {
        footer.flex_col_reverse().gap(px(2.0))
    } else {
        footer
    };
    footer
        .child(collapse)
        .child(theme)
        .child(settings)
        .into_element()
}

/// 侧栏的小方块按钮：悬停、按下换底色，带提示条。
fn rail_button(id: &'static str, label: String, mode: ThemeMode) -> View {
    view()
        .test_id(id)
        .role(AccessibilityRole::Button)
        .label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded(px(6.0))
        .hover(move |style| style.bg(Token::PanelHover.color(mode)))
        .active(move |style| style.bg(Token::PanelActive.color(mode)))
        .tooltip(chrome::tip(label))
}
