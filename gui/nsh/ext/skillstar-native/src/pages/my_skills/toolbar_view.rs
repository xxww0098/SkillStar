//! 技能页顶栏：范围切换（本地 / 共享频道）、搜索、agent 筛选、来源与排序菜单、
//! 更新 / 导入 / 刷新动作和视图切换（Kit 的 `view/toolbar.rs`）。

use nsh_core::prelude::*;

use super::{MySkillsPage, view::PageCx};
use crate::{
    i18n::{t, tf},
    pages::my_skills::{
        filters::{MySkillsScope, SORT_OPTIONS, SortOption},
        origin_menu::{origin_count, repo_label},
        origin_panel_view, toolbar_layout, update_icon,
    },
    theme::{Token, mode},
    toolbar::{
        BAR_CHEVRON, BAR_ICON, BAR_SEARCH_W, BarButtonTone, BarIconButtonProps, PageBarProps,
        icon_action, keyboard_target, page_bar, view_slot,
    },
};

fn sort_option_label_key(option: SortOption) -> &'static str {
    match option {
        SortOption::Smart => "toolbar.sortSmart",
        SortOption::Updated => "toolbar.updated",
        SortOption::Name => "toolbar.sortName",
    }
}

/// 顶栏整体：[`page_bar`] 组合壳，量到的高度写进页面的 `bar_height`。
pub(super) fn toolbar(page: &MySkillsPage, cx: &PageCx, focus_search: bool) -> AnyElement {
    let theme = mode().get();
    let locale = page.locale;
    let refresh_hint = t(
        locale,
        if page.state.manual_checking {
            "toolbar.checkingUpdates"
        } else {
            "toolbar.refreshAndCheck"
        },
    )
    .to_owned();
    let scoped_count = crate::pages::my_skills::filters::scoped_entries(
        &page.state.skills,
        &page.state.profiles,
        &page.state.query_state(),
    )
    .count();
    // 共享频道范围只有范围切换（Kit 的 toolbar 在 Channels 分支提前返回）。
    let local = page.state.scope == MySkillsScope::Local;
    page_bar(
        PageBarProps {
            drag_id: Some("my-skills".into()),
            title_extras: {
                let mut extras = vec![scope_switch(page, theme, cx).into_element()];
                if local {
                    extras.push(
                        view()
                            .test_id("my-skills-toolbar-divider")
                            .w(px(1.0))
                            .h(px(18.0))
                            .mx(px(4.0))
                            .flex_shrink_0()
                            .bg(Token::BorderSoft.color(theme))
                            .into_element(),
                    );
                }
                extras
            },
            search: local.then(|| search_box(page, cx, focus_search)),
            filters: {
                let mut filters: Vec<AnyElement> = Vec::new();
                if page.state.scope == MySkillsScope::Local {
                    let (strip, has_agents) = agent_filter_strip(page, theme, cx);
                    if has_agents {
                        filters.push(strip.into_element());
                    }
                    filters.push(origin_or_count(page, theme, cx, scoped_count));
                    filters.push(sort_menu(page, theme, cx));
                }
                filters
            },
            actions: if local {
                action_cluster(page, theme, cx, locale, refresh_hint)
            } else {
                Vec::new()
            },
        },
        theme,
        cx,
        |page| &mut page.bar_height,
    )
    .into_element()
}

/// 本地 / 共享频道的范围切换（`my-skills-scope-local` / `my-skills-scope-channels`）。
fn scope_switch(page: &MySkillsPage, theme: crate::theme::ThemeMode, cx: &PageCx) -> View {
    let mut track = view()
        .test_id("my-skills-scope-switch")
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(2.0))
        .h(px(32.0))
        .p(px(2.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme));
    for (id, target) in [
        ("my-skills-scope-local", MySkillsScope::Local),
        ("my-skills-scope-channels", MySkillsScope::Channels),
    ] {
        let selected = page.state.scope == target;
        let scope_label = t(
            page.locale,
            if target == MySkillsScope::Local {
                "mySkills.scopeLocal"
            } else {
                "mySkills.scopeChannels"
            },
        );
        let slot = keyboard_target(view().test_id(id), theme)
            .role(AccessibilityRole::Tab)
            .accessibility_state(AccessibilityState {
                selected,
                ..AccessibilityState::default()
            })
            .w(px(74.0))
            .h(px(26.0))
            .rounded(px(7.0))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .text_size(px(11.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if selected {
                Token::Fg.color(theme)
            } else {
                Token::FgMuted.color(theme)
            })
            .border_1();
        let slot = if selected {
            slot.bg(Token::SegmentSelected.color(theme))
                .border_color(Token::Border.color(theme))
        } else {
            slot.bg(Token::Well.color(theme))
                .border_color(transparent_black())
        };
        track = track.child(
            slot.child(crate::icons::icon(
                if target == MySkillsScope::Local {
                    "laptop"
                } else {
                    "users"
                },
                14.0,
                if selected {
                    Token::AccentFg.color(theme)
                } else {
                    Token::FgMuted.color(theme)
                },
            ))
            .child(scope_label.to_string())
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state.set_scope(target);
                if target == MySkillsScope::Channels && page.channels_bridge.is_some() {
                    page.run_channels_refresh(cx);
                }
                cx.notify();
            })),
        );
    }
    track
}

/// 来源检索框（`my-skills-search` / `my-skills-search-editor`）。
fn search_box(page: &MySkillsPage, cx: &PageCx, focus: bool) -> AnyElement {
    crate::chrome::field::field(
        cx,
        "my-skills-search-editor",
        &page.state.search_query,
        t(page.locale, "toolbar.searchPlaceholder"),
        |page, text, _cx| page.state.search_query = text,
    )
    .request_focus(focus)
    .toolbar_search("my-skills-search", mode().get(), page.locale)
    .min_w(px(112.))
    .max_w(px(BAR_SEARCH_W))
    .basis(px(BAR_SEARCH_W))
    .into_element()
}

/// targetable 之外按 enabled 出的 agent 筛选条（`agent-filter-all` / `agent-filter-{id}`）。
fn agent_filter_strip(
    page: &MySkillsPage,
    theme: crate::theme::ThemeMode,
    cx: &PageCx,
) -> (View, bool) {
    let enabled = page.state.enabled_profiles();
    if enabled.is_empty() {
        return (view(), false);
    }
    let mut strip = view()
        .test_id("agent-filter-strip")
        .flex()
        .items_center()
        .h(px(32.0))
        .flex_shrink_0()
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
        .child(
            view()
                .test_id("agent-filter-all")
                .flex()
                .items_center()
                .justify_center()
                .h(px(26.0))
                .px(px(8.0))
                .rounded(px(7.0))
                .cursor_pointer()
                .text_size(px(11.0))
                .text_color(if page.state.agent_filter.is_none() {
                    Token::Accent.color(theme)
                } else {
                    Token::FgMuted.color(theme)
                })
                .child(t(page.locale, "toolbar.all").to_string())
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.agent_filter = None;
                    cx.notify();
                })),
        );
    let mut lane = view()
        .test_id("agent-filter-lane")
        .flex()
        .items_center()
        .gap(px(2.0))
        .h(px(26.0));
    let overflow = enabled.len() > toolbar_layout::AGENT_FILTER_MAX_VISIBLE;
    for profile in enabled {
        let id = profile.id.clone();
        let active = page.state.agent_filter.as_deref() == Some(id.as_str());
        let mut slot = view()
            .test_id(&format!("agent-filter-{id}"))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(px(7.0))
            .cursor_pointer()
            .text_size(px(11.0))
            .text_color(if active {
                Token::Accent.color(theme)
            } else {
                Token::FgMuted.color(theme)
            });
        slot = if active {
            slot.bg(Token::AccentSoft.color(theme))
        } else {
            slot.opacity(0.6)
        };
        lane = lane.child(
            slot.label(profile.display_name.clone())
                .child(crate::agent_icons::agent_icon_image(
                    &profile.id,
                    theme.is_light(),
                    14.0,
                    false,
                ))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.state.agent_filter =
                        if page.state.agent_filter.as_deref() == Some(id.as_str()) {
                            None
                        } else {
                            Some(id.clone())
                        };
                    cx.notify();
                })),
        );
    }
    strip = if overflow {
        strip.child(
            crate::chrome::scroller()
                .test_id("agent-filter-viewport")
                .horizontal()
                .w(px(toolbar_layout::AGENT_FILTER_LANE_W))
                .h(px(26.0))
                .child(lane.flex_shrink_0()),
        )
    } else {
        strip.child(lane)
    };
    (strip, true)
}

/// 有来源技能时是来源下拉的触发器（`my-skills-origin-trigger`），否则是数量读数
/// 胶囊（`my-skills-count-chip`）。
fn origin_or_count(
    page: &MySkillsPage,
    theme: crate::theme::ThemeMode,
    cx: &PageCx,
    scoped_count: usize,
) -> AnyElement {
    let origin_active = page.state.source_filter
        != crate::pages::my_skills::filters::SourceFilter::All
        || page.state.repo_filter.is_some();
    let show_origin =
        page.state.skills.iter().any(|skill| skill.source.is_some()) || origin_active;
    if !show_origin {
        let icon = if theme.is_light() {
            Token::Accent
        } else {
            Token::AccentFg
        };
        return view()
            .test_id("my-skills-count-chip")
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(32.0))
            .px(px(10.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Well.color(theme))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(Token::Fg.color(theme))
            .child(crate::icons::icon("layers", 14.0, icon.color(theme)))
            .child(text(scoped_count.to_string()))
            .into_element();
    }
    let origin_tip = format!(
        "{} · {}",
        t(page.locale, "toolbar.source"),
        repo_label(
            page.locale,
            page.state.source_filter,
            page.state.repo_filter.as_deref()
        )
    );
    let mut trigger = view()
        .test_id("my-skills-origin-trigger")
        .tooltip(crate::chrome::tip(origin_tip))
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .cursor_pointer()
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::Fg.color(theme));
    trigger = if origin_active {
        trigger
            .border_color(Token::AccentSoftEdge.color(theme))
            .bg(Token::AccentSoft.color(theme))
    } else {
        trigger
            .border_color(Token::Border.color(theme))
            .bg(Token::Input.color(theme))
    };
    let trigger = trigger
        .child(crate::icons::icon("layers", 14.0, Token::FgMuted.color(theme)))
        .child(text(origin_count(scoped_count).to_string()))
        .child(crate::icons::icon(
            "chevronDown",
            BAR_CHEVRON,
            Token::FgMuted.color(theme),
        ))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.origin_menu_open = !page.origin_menu_open;
            cx.notify();
        }));
    let menu = page
        .origin_menu_open
        .then(|| origin_panel_view::origin_panel(page, cx));
    crate::chrome::dropdown(trigger, menu, false, cx, |page| page.origin_menu_open = false)
}

/// 排序菜单（`my-skills-sort-trigger` → `my-skills-sort-panel` 的三行）。
fn sort_menu(page: &MySkillsPage, theme: crate::theme::ThemeMode, cx: &PageCx) -> AnyElement {
    let locale = page.locale;
    let menu = page.sort_menu_open.then(|| {
        let mut panel = view()
            .test_id("my-skills-sort-panel")
            .w(px(148.))
            .text_size(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(6.0))
            .rounded(px(10.0))
            .map(|el| crate::material::Surface::Floating.style(el, theme));
        for option in SORT_OPTIONS {
            let selected = page.state.sort_by == option;
            panel = panel.child(
                keyboard_target(
                    view().test_id(&format!("sort-row-{}", option.as_str())),
                    theme,
                )
                .role(AccessibilityRole::Menuitem)
                .accessibility_state(AccessibilityState {
                    selected,
                    ..AccessibilityState::default()
                })
                .flex()
                .items_center()
                .gap(px(6.0))
                .h(px(28.0))
                .px(px(8.0))
                .rounded(px(7.0))
                .child(crate::icons::icon(
                    "check",
                    14.0,
                    if selected {
                        Token::Fg.color(theme)
                    } else {
                        Token::FgFaint.color(theme)
                    },
                ))
                .child(t(locale, sort_option_label_key(option)).to_string())
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.state.sort_by = option;
                    page.sort_menu_open = false;
                    cx.notify();
                })),
            );
        }
        panel.into_element()
    });
    let sort_active = page.state.sort_by != SortOption::Smart;
    let (edge, bg, ink, glyph_ink) = if sort_active {
        (
            Token::AccentSoftEdge,
            Token::AccentSoft,
            if theme.is_light() {
                Token::Accent
            } else {
                Token::Fg
            },
            if theme.is_light() {
                Token::Accent
            } else {
                Token::Fg
            },
        )
    } else {
        (
            Token::Border,
            Token::Input,
            Token::Fg,
            Token::FgMuted,
        )
    };
    let trigger = keyboard_target(view().test_id("my-skills-sort-trigger"), theme)
        .role(AccessibilityRole::Button)
        .label(format!(
            "{}: {}",
            t(locale, "toolbar.sort"),
            t(locale, sort_option_label_key(page.state.sort_by))
        ))
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(edge.color(theme))
        .bg(bg.color(theme))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink.color(theme))
        .child(crate::icons::icon("arrowUpDown", 14.0, glyph_ink.color(theme)))
        .child(t(locale, sort_option_label_key(page.state.sort_by)).to_string())
        .child(crate::icons::icon(
            "chevronDown",
            BAR_CHEVRON,
            glyph_ink.color(theme),
        ))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.sort_menu_open = !page.sort_menu_open;
            cx.notify();
        }));
    crate::chrome::dropdown(trigger, menu, false, cx, |page| page.sort_menu_open = false)
}

/// 右侧动作簇：更新全部（有待更新或更新中才挂）、导入、刷新、视图切换。
fn action_cluster(
    page: &MySkillsPage,
    theme: crate::theme::ThemeMode,
    cx: &PageCx,
    locale: crate::i18n::Locale,
    refresh_hint: String,
) -> Vec<AnyElement> {
    let mut actions: Vec<AnyElement> = Vec::new();
    let count = page.state.pending_update_count();
    let updating = page.state.busy.as_deref() == Some("update_all");
    if count > 0 || updating {
        let label = if updating {
            t(locale, "common.updating").to_owned()
        } else {
            tf(
                locale,
                "toolbar.updateAllHint",
                &[("count", &count.to_string())],
            )
        };
        actions.push(
            icon_action(
                BarIconButtonProps {
                    test_id: Some("my-skills-update-all".into()),
                    label: Some(label),
                    loading: updating,
                    disabled: page.state.busy.is_some(),
                    tone: BarButtonTone::Warn,
                    ..Default::default()
                },
                theme,
                |ink| update_icon::face("toolbar", updating, ink),
                cx.listener(|page, cx, _event: &PressEvent| page.run_update_all(cx)),
            ),
        );
    }
    actions.push(
        icon_action(
            BarIconButtonProps {
                test_id: Some("my-skills-import".into()),
                label: Some(t(locale, "toolbar.import").to_string()),
                ..Default::default()
            },
            theme,
            |ink| crate::icons::icon("download", BAR_ICON, ink),
            cx.listener(|page, cx, _event: &PressEvent| {
                page.open_import(None, false, cx);
                cx.notify();
            }),
        ),
    );
    let manual_checking = page.state.manual_checking;
    actions.push(
        icon_action(
            BarIconButtonProps {
                test_id: Some("my-skills-refresh".into()),
                label: Some(refresh_hint),
                loading: manual_checking,
                ..Default::default()
            },
            theme,
            move |ink| {
                if manual_checking {
                    crate::icons::spin(
                        "my-skills-refresh-spin".into(),
                        "refresh",
                        BAR_ICON,
                        ink,
                    )
                } else {
                    crate::icons::icon("refresh", BAR_ICON, ink)
                }
            },
            cx.listener(|page, cx, _event: &PressEvent| page.run_check_updates(cx)),
        ),
    );
    actions.push(
        view()
            .test_id("my-skills-view")
            .flex()
            .items_center()
            .gap(px(2.0))
            .h(px(32.0))
            .px(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Well.color(theme))
            .child(
                view_slot(
                    "my-skills-view-grid",
                    "layoutGrid",
                    t(locale, "toolbar.viewGrid").to_string(),
                    !page.state.view_list,
                    theme,
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if page.state.view_list {
                        // 看板的 `list` 按视图换了 key（canvas.rs）：新模式是一张新表，
                        // 回顶当拍就归位，不用再等下一帧。
                        page.state.set_view_list(false);
                        page.board_scroll.reset();
                        cx.notify();
                    }
                    cx.notify();
                }))
                .into_element(),
            )
            .child(
                view_slot(
                    "my-skills-view-list",
                    "list",
                    t(locale, "toolbar.viewList").to_string(),
                    page.state.view_list,
                    theme,
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if !page.state.view_list {
                        // 同上：`list` 按视图换了 key，回顶当拍归位。
                        page.state.set_view_list(true);
                        page.board_scroll.reset();
                        cx.notify();
                    }
                    cx.notify();
                }))
                .into_element(),
            )
            .into_element(),
    );
    actions
}
