//! 创建和编辑卡组共用的表单。筛选只改变候选列表，保留已选成员。
use super::{
    create_group_logic::{
        DeckSkillRow, EMOJI_OPTIONS, PICKER_VIEW_H, PICKER_VISIBLE, PILLS_VIEW_H, PILLS_VISIBLE,
        sorted_pill_members,
    },
    create_group_state::CreateGroupState,
    view::SkillCardsPage,
};
use crate::{
    chrome::field::field,
    i18n::{t, tf},
    icons::icon,
    theme::{ThemeMode, Token},
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};
use std::collections::HashSet;

fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap)).flex_shrink_0()
}
fn column(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap)).flex_shrink_0()
}
fn input(id: &'static str, m: ThemeMode) -> Stateful<Div> {
    row(0.)
        .id(id)
        .min_w(px(0.))
        .h(px(32.))
        .px(px(10.))
        .rounded(px(6.))
        .bg(Token::Input.color(m))
        .border_1()
        .border_color(Token::Border.color(m))
        .text_size(px(12.))
}
fn choose(p: &mut SkillCardsPage, name: &str, cx: &mut Context<SkillCardsPage>) {
    if let Some(s) = p.create_group_state_mut() {
        s.toggle(name);
        cx.notify();
    }
}

fn member(
    name: String,
    selected: bool,
    m: ThemeMode,
    owner: WeakEntity<SkillCardsPage>,
) -> AnyElement {
    let fg = if selected { Token::Accent } else { Token::Fg }.color(m);
    row(10.)
        .id(format!("pack-row-{name}"))
        .aria_label(name.clone())
        .aria_selected(selected)
        .w_full()
        .h(px(32.))
        .rounded(px(8.))
        .px(px(10.))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(if selected {
                Token::AccentSoft
            } else {
                Token::PanelHover
            }
            .color(m))
        })
        .when(selected, |s| s.bg(Token::Accent.color(m).opacity(0.05)))
        .child(
            row(0.)
                .justify_center()
                .size(px(16.))
                .border_1()
                .rounded(px(4.))
                .border_color(Token::Edge.color(m))
                .when(selected, |s| {
                    s.bg(Token::Accent.color(m))
                        .border_color(Token::Accent.color(m))
                        .child(icon("check", 12., Token::OnAccent.color(m)))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .text_color(fg)
                .when(selected, |el| el.font_weight(FontWeight::MEDIUM))
                .child(name.clone()),
        )
        .on_click(move |_, _, cx| {
            if let Some(p) = owner.upgrade() {
                p.update(cx, |p, cx| choose(p, &name, cx));
            }
        })
        .test_support()
        .into_any_element()
}
fn picker(
    page: &SkillCardsPage,
    s: &CreateGroupState,
    rows: Vec<DeckSkillRow>,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let (l, m) = (page.locale(), page.theme_mode());
    if rows.is_empty() {
        let key = if s.all.is_empty() {
            "skillCards.noSkillsInstalled"
        } else {
            "createGroupModal.noSkillsFound"
        };
        return div()
            .id("pack-empty")
            .text_center()
            .py(px(20.))
            .text_color(Token::FgMuted.color(m))
            .text_size(px(12.))
            .child(t(l, key))
            .test_support()
            .into_any_element();
    }
    let owner = cx.weak_entity();
    let selected = s.members.iter().cloned().collect::<HashSet<_>>();
    let count = rows.len();
    let render = move |i: usize| {
        let name = &rows[i].name;
        member(name.clone(), selected.contains(name), m, owner.clone())
    };
    let inner = column(0.).id("pack-picker").w_full();
    let list = if count > PICKER_VISIBLE {
        inner.h(px(PICKER_VIEW_H)).child(
            uniform_list("pack-member-list", count, move |range, _, _| {
                range.map(&render).collect()
            })
            .size_full()
            .py(px(4.)),
        )
    } else {
        inner.gap(px(2.)).children((0..count).map(render))
    };
    div()
        .id("pack-picker-viewport")
        .flex_shrink_0()
        .w_full()
        .child(list.test_support())
        .test_support()
        .into_any_element()
}
fn selected_members(
    page: &SkillCardsPage,
    s: &CreateGroupState,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let installed = s.installed_set();
    let m = page.theme_mode();
    let mut items = div()
        .id("pack-pills")
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .pr(px(4.))
        .when(s.members.len() > PILLS_VISIBLE, |s| {
            s.h(px(PILLS_VIEW_H)).overflow_y_scroll()
        });
    for name in sorted_pill_members(&s.members, &installed) {
        let missing = !installed.contains(&name);
        let fg = if missing {
            Token::Danger
        } else {
            Token::Accent
        };
        items = items.child(
            row(4.)
                .id(format!("pack-pill-{name}"))
                .cursor_pointer()
                .h(px(24.))
                .max_w(relative(1.))
                .px(px(8.))
                .rounded(px(6.))
                .bg(fg.color(m).opacity(0.1))
                .text_color(fg.color(m))
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(11.))
                .hover(move |s| s.bg(fg.color(m).opacity(0.18)))
                .aria_label(tf(
                    page.locale(),
                    "createGroupModal.removeMember",
                    &[("name", &name)],
                ))
                .child(
                    div()
                        .min_w(px(0.))
                        .truncate()
                        .when(missing, |s| s.line_through())
                        .child(name.clone()),
                )
                .child(icon("x", 12., fg.color(m)))
                .on_click(cx.listener(move |p, _, _, cx| choose(p, &name, cx)))
                .test_support(),
        );
    }
    div()
        .id("pack-pills-viewport")
        .w_full()
        .flex_shrink_0()
        .child(items.test_support())
        .test_support()
        .into_any_element()
}
fn emoji_picker(
    state: &CreateGroupState,
    m: ThemeMode,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let mut grid = div()
        .id("pack-icons")
        .absolute()
        .top(px(64.))
        .left(px(24.))
        .w(px(196.))
        .flex()
        .flex_wrap()
        .gap(px(2.))
        .p(px(8.))
        .occlude()
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .shadow_lg();
    for (index, emoji) in EMOJI_OPTIONS.into_iter().enumerate() {
        grid = grid.child(
            row(0.)
                .id(format!("pack-emoji-{index}"))
                .justify_center()
                .size(px(36.))
                .rounded(px(8.))
                .cursor_pointer()
                .when(state.icon == emoji, |s| s.bg(Token::AccentSoft.color(m)))
                .hover(move |s| s.bg(Token::PanelHover.color(m)))
                .text_size(px(17.))
                .child(emoji)
                .on_click(cx.listener(move |p, _, _, cx| {
                    if let Some(s) = p.create_group_state_mut() {
                        s.pick_emoji(emoji);
                        cx.notify();
                    }
                }))
                .test_support(),
        );
    }
    grid.test_support().into_any_element()
}
fn submit(p: &mut SkillCardsPage, cx: &mut Context<SkillCardsPage>) {
    p.submit_create_group(cx);
    cx.notify();
}
pub fn create_group_dialog_interactive(
    page: &SkillCardsPage,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let Some(s) = page.create_group_state() else {
        return div().into_any_element();
    };
    let (l, m) = (page.locale(), page.theme_mode());
    let editing = s.editing_id.is_some();
    let header = div()
        .id("pack-title")
        .line_height(px(18.))
        .flex_shrink_0()
        .px(px(24.))
        .pt(px(16.))
        .pb(px(12.))
        .border_b_1()
        .border_color(Token::BorderSoft.color(m))
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(t(
            l,
            if editing {
                "createGroupModal.editGroup"
            } else {
                "createGroupModal.newGroup"
            },
        ))
        .test_support();
    let identity = row(12.)
        .items_end()
        .child(
            row(0.)
                .id("pack-icon")
                .size(px(44.))
                .justify_center()
                .rounded(px(12.))
                .border_1()
                .border_color(
                    if s.emoji_open {
                        Token::Accent
                    } else if s.duplicate() {
                        Token::Danger
                    } else {
                        Token::Border
                    }
                    .color(m),
                )
                .bg(Token::Input.color(m))
                .cursor_pointer()
                .aria_label(t(l, "createGroupModal.icon").to_owned())
                .text_size(px(22.))
                .child(s.icon.clone())
                .on_click(cx.listener(|p, _, _, cx| {
                    if let Some(s) = p.create_group_state_mut()
                        && !s.busy
                    {
                        s.emoji_open = !s.emoji_open;
                        cx.notify();
                    }
                }))
                .test_support(),
        )
        .child(
            input("pack-name", m)
                .flex_1()
                .when(s.duplicate(), |s| s.border_color(Token::Danger.color(m)))
                .child(
                    field(
                        cx,
                        "pack-name-editor",
                        &s.name,
                        t(l, "createGroupModal.groupName"),
                        |p, value, _| {
                            if let Some(s) = p.create_group_state_mut() {
                                s.name = value;
                            }
                        },
                    )
                    .request_focus(page.focus_editor.take())
                    .disabled(s.busy)
                    .code_size(13.)
                    .on_submit(cx, submit),
                )
                .test_support(),
        );
    let desc = input("pack-desc", m)
        .child(
            field(
                cx,
                "pack-desc-editor",
                &s.description,
                t(l, "createGroupModal.description"),
                |p, value, _| {
                    if let Some(s) = p.create_group_state_mut() {
                        s.description = value;
                    }
                },
            )
            .disabled(s.busy)
            .code_size(13.)
            .on_submit(cx, submit),
        )
        .test_support();
    let rows = s.filtered();
    let search = row(8.)
        .child(
            div()
                .pl(px(4.))
                .mr(px(-4.))
                .child(icon("search", 14., Token::FgMuted.color(m))),
        )
        .child(
            input("pack-filter", m)
                .flex_1()
                .child(
                    field(
                        cx,
                        "pack-filter-editor",
                        &s.filter,
                        t(l, "createGroupModal.searchSkills"),
                        |p, value, _| {
                            if let Some(s) = p.create_group_state_mut() {
                                s.filter = value;
                            }
                        },
                    )
                    .disabled(s.busy)
                    .code_size(13.),
                )
                .test_support(),
        )
        .when(!rows.is_empty(), |bar| {
            bar.child(
                row(0.)
                    .id("pack-select-all")
                    .font_weight(FontWeight::MEDIUM)
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .bg(Token::Well.color(m))
                    .text_size(px(11.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .child(t(
                        l,
                        if s.is_all_marked() {
                            "common.deselectAll"
                        } else {
                            "common.selectAll"
                        },
                    ))
                    .on_click(cx.listener(|p, _, _, cx| {
                        if let Some(s) = p.create_group_state_mut() {
                            s.toggle_all();
                            cx.notify();
                        }
                    }))
                    .test_support(),
            )
        });
    let body = column(12.)
        .id("pack-body")
        .relative()
        .flex_shrink_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .px(px(24.))
        .py(px(16.))
        .child(identity)
        .when(s.duplicate(), |body| {
            body.child(
                div()
                    .id("pack-duplicate")
                    .flex()
                    .items_center()
                    .pl(px(56.))
                    .gap(px(6.))
                    .mt(px(-6.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(Token::Danger.color(m))
                    .child(icon("circleAlert", 14., Token::Danger.color(m)))
                    .child(t(l, "createGroupModal.nameExists"))
                    .test_support(),
            )
        })
        .child(desc)
        .when(!s.members.is_empty(), |body| {
            body.child(selected_members(page, s, cx))
        })
        .child(search)
        .child(picker(page, s, rows, cx))
        .when_some(s.error.clone(), |body, error| {
            body.child(
                div()
                    .id("pack-error")
                    .text_size(px(13.))
                    .text_color(Token::DangerFg.color(m))
                    .child(error)
                    .test_support(),
            )
        })
        .when(s.emoji_open, |body| {
            body.child(
                div()
                    .id("pack-icons-veil")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_click(cx.listener(|p, _, _, cx| {
                        if let Some(s) = p.create_group_state_mut() {
                            s.emoji_open = false;
                            cx.notify();
                        }
                    })),
            )
            .child(emoji_picker(s, m, cx))
        });
    let ready = s.create_enabled();
    let footer = row(8.)
        .justify_end()
        .px(px(24.))
        .py(px(14.))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .text_size(px(11.))
        .child(
            row(0.)
                .id("pack-cancel")
                .when(s.busy, |el| el.opacity(0.5).cursor_default())
                .cursor_pointer()
                .px(px(16.))
                .h(px(32.))
                .rounded(px(6.))
                .hover(move |s| s.bg(Token::PanelHover.color(m)))
                .child(t(l, "createGroupModal.cancel"))
                .on_click(cx.listener(|p, _, _, cx| p.dismiss_dialog(cx)))
                .test_support(),
        )
        .child(
            row(6.)
                .id("pack-create")
                .justify_center()
                .px(px(16.))
                .min_w(px(88.))
                .h(px(32.))
                .rounded(px(6.))
                .bg(Token::Well.color(m))
                .text_color(Token::FgMuted.color(m))
                .when(ready, |s| {
                    s.bg(Token::Accent.color(m))
                        .text_color(Token::OnAccent.color(m))
                        .cursor_pointer()
                        .hover(move |s| s.bg(Token::AccentHover.color(m)))
                        .on_click(cx.listener(|p, _, _, cx| submit(p, cx)))
                })
                .child(if s.busy {
                    crate::icons::spin(
                        "pack-submitting".into(),
                        "loader",
                        12.,
                        Token::FgMuted.color(m),
                        cx,
                    )
                } else {
                    icon(
                        "loader",
                        12.,
                        if ready {
                            Token::OnAccent
                        } else {
                            Token::FgMuted
                        }
                        .color(m),
                    )
                })
                .child(t(
                    l,
                    if editing {
                        "createGroupModal.save"
                    } else {
                        "createGroupModal.create"
                    },
                ))
                .test_support(),
        );
    column(0.)
        .id("pack-dialog")
        .occlude()
        .w(px(512.))
        .max_w(relative(1.))
        .max_h(relative(0.85))
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(m))
        .text_color(Token::Fg.color(m))
        .bg(Token::Card.color(m))
        .child(header)
        .child(body)
        .child(footer)
        .test_support()
        .into_any_element()
}
