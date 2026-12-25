//! 创建和编辑卡组共用的表单。筛选只改变候选列表，保留已选成员。
use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    chrome,
    i18n::{t, tf},
    pages::skill_cards::{
        create_group_logic::{
            DeckSkillRow, EMOJI_OPTIONS, PICKER_VIEW_H, PICKER_VISIBLE, PILLS_VIEW_H,
            PILLS_VISIBLE, sorted_pill_members,
        },
        create_group_state::CreateGroupState,
        view::PageCx,
    },
    theme::{ThemeMode, Token},
};

fn row(gap: f32) -> View {
    view().flex().items_center().gap(px(gap)).flex_shrink_0()
}
fn column(gap: f32) -> View {
    view().flex().flex_col().gap(px(gap)).flex_shrink_0()
}
fn input(id: &'static str, m: ThemeMode) -> View {
    row(0.0)
        .test_id(id)
        .min_w(px(0.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .bg(Token::Input.color(m))
        .border_1()
        .border_color(Token::Border.color(m))
        .text_size(px(12.0))
}
fn choose(page: &mut crate::pages::skill_cards::view::SkillCardsPage, name: &str) {
    if let Some(s) = page.create_group.as_mut() {
        s.toggle(name);
    }
}

fn member(
    name: String,
    selected: bool,
    m: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let fg = if selected { Token::Accent } else { Token::Fg }.color(m);
    let mut line = row(10.0)
        .test_id(&format!("pack-row-{name}"))
        .label(name.clone())
        .accessibility_state(AccessibilityState {
            selected,
            ..AccessibilityState::default()
        })
        .w_full()
        .h(px(32.0))
        .rounded(px(8.0))
        .px(px(10.0))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(
                if selected {
                    Token::AccentSoft
                } else {
                    Token::PanelHover
                }
                .color(m),
            )
        })
        .child(
            row(0.0)
                .justify_center()
                .size(px(16.0))
                .border_1()
                .rounded(px(4.0))
                .border_color(Token::Edge.color(m))
                .children(selected.then(|| {
                    view()
                        .size_full()
                        .justify_center()
                        .bg(Token::Accent.color(m))
                        .border_color(Token::Accent.color(m))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .child(crate::icons::icon("check", 12.0, Token::OnAccent.color(m)))
                })),
        )
        .child(
            view().flex_1().min_w(px(0.0)).child(
                text(name.clone())
                    .truncate()
                    .text_size(px(13.0))
                    .text_color(fg)
                    .font_weight(if selected {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    }),
            ),
        );
    if selected {
        line = line.bg(Token::Accent.color(m).opacity(0.05));
    }
    line.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
        choose(page, &name);
        cx.notify();
    }))
    .into_element()
}

fn picker(
    locale: crate::i18n::Locale,
    m: ThemeMode,
    s: &CreateGroupState,
    rows: Vec<DeckSkillRow>,
    cx: &PageCx,
) -> AnyElement {
    if rows.is_empty() {
        let key = if s.all.is_empty() {
            "skillCards.noSkillsInstalled"
        } else {
            "createGroupModal.noSkillsFound"
        };
        return text(t(locale, key))
            .test_id("pack-empty")
            .text_center()
            .py(px(20.0))
            .text_color(Token::FgMuted.color(m))
            .text_size(px(12.0))
            .into_element();
    }
    let selected: std::collections::HashSet<String> = s.members.iter().cloned().collect();
    let count = rows.len();
    // 行闭包要活过这次渲染：行数据快照与句柄克隆一份再 move 进去。
    let rows = Rc::new(rows);
    let row_cx = cx.clone();
    let picker_view = if count > PICKER_VISIBLE {
        // 格子的内容只建一次：格子回收去显示别的行时引擎只重跑读了 `at.index()` 的绑定，
        // 所以行包在 `dynamic` 里、下标在里面读。
        let render = move |at: Position| {
            let rows = rows.clone();
            let row_cx = row_cx.clone();
            let selected = selected.clone();
            dynamic(move || {
                let name = rows[at.index()].name.clone();
                let on = selected.contains(&name);
                member(name, on, m, &row_cx)
            })
        };
        column(0.0)
            .test_id("pack-picker")
            .w_full()
            .child(
                list(count, render)
                    .estimated_item_size(px(32.0))
                    .h(px(PICKER_VIEW_H))
                    .py(px(4.0)),
            )
    } else {
        let items: Vec<AnyElement> = (0..count)
            .map(|i| {
                let name = rows[i].name.clone();
                let on = selected.contains(&name);
                member(name, on, m, cx)
            })
            .collect();
        column(0.0)
            .test_id("pack-picker")
            .w_full()
            .gap(px(2.0))
            .children(items)
    };
    view()
        .test_id("pack-picker-viewport")
        .flex_shrink_0()
        .w_full()
        .child(picker_view)
        .into_element()
}

fn selected_members(
    locale: crate::i18n::Locale,
    m: ThemeMode,
    s: &CreateGroupState,
    cx: &PageCx,
) -> View {
    let installed = s.installed_set();
    let mut items = view()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(6.0))
        .pr(px(4.0));
    for name in sorted_pill_members(&s.members, &installed) {
        let missing = !installed.contains(&name);
        let fg = if missing { Token::Danger } else { Token::Accent };
        let pill_name = name.clone();
        let pill = row(4.0)
            .test_id(&format!("pack-pill-{name}"))
            .label(tf(locale, "createGroupModal.removeMember", &[("name", &name)]))
            .cursor_pointer()
            .h(px(24.0))
            .max_w(relative(1.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .bg(fg.color(m).opacity(0.1))
            .text_color(fg.color(m))
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(11.0))
            .hover(move |s| s.bg(fg.color(m).opacity(0.18)))
            .child(if missing {
                view()
                    .min_w(px(0.0))
                    .flex_1()
                    .child(text(name.clone()).truncate().text_size(px(11.0)).line_through())
            } else {
                view()
                    .min_w(px(0.0))
                    .flex_1()
                    .child(text(name.clone()).truncate().text_size(px(11.0)))
            })
            .child(crate::icons::icon("x", 12.0, fg.color(m)))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                choose(page, &pill_name);
                cx.notify();
            }));
        items = items.child(pill);
    }
    // 超过一屏才滚动（Kit 的 PILLS_VISIBLE / PILLS_VIEW_H）。
    let pills = if s.members.len() > PILLS_VISIBLE {
        crate::chrome::scroller()
            .test_id("pack-pills")
            .h(px(PILLS_VIEW_H))
            .w_full()
            .child(items)
            .into_element()
    } else {
        view().test_id("pack-pills").w_full().child(items).into_element()
    };
    view()
        .test_id("pack-pills-viewport")
        .w_full()
        .flex_shrink_0()
        .child(pills)
}

fn emoji_picker(
    state: &CreateGroupState,
    m: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let grid = view()
        .test_id("pack-icons")
        .absolute()
        .top(px(64.0))
        .left(px(24.0))
        .w(px(196.0))
        .flex()
        .flex_wrap()
        .gap(px(2.0))
        .p(px(8.0))
        .rounded(px(12.0));
    let grid = crate::material::Surface::Floating.style(grid, m);
    let mut out = grid;
    for (index, emoji) in EMOJI_OPTIONS.into_iter().enumerate() {
        let mut cell = row(0.0)
            .test_id(&format!("pack-emoji-{index}"))
            .justify_center()
            .size(px(36.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .text_size(px(17.0))
            .child(text(emoji));
        if state.icon == emoji {
            cell = cell.bg(Token::AccentSoft.color(m));
        }
        out = out.child(
            cell.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                if let Some(s) = page.create_group.as_mut() {
                    s.pick_emoji(emoji);
                    cx.notify();
                }
            })),
        );
    }
    out.into_element()
}

fn submit(page: &mut crate::pages::skill_cards::view::SkillCardsPage, cx: &PageCx) {
    page.submit_create_group(cx);
}

/// 新建 / 编辑卡组的卡片（壳的 pane 弹窗层里居中）。`focus_editor` 是 host 取走的
/// 那一轮焦点旗（编辑器打开的那一次）。
pub(super) fn create_group_dialog(
    page: &crate::pages::skill_cards::view::SkillCardsPage,
    cx: &PageCx,
    focus_editor: bool,
) -> AnyElement {
    let Some(s) = page.create_group.as_ref() else {
        return view().into_element();
    };
    let (l, m) = (page.locale, crate::theme::mode().get());
    let editing = s.editing_id.is_some();
    let header = text(t(
        l,
        if editing {
            "createGroupModal.editGroup"
        } else {
            "createGroupModal.newGroup"
        },
    ))
    .test_id("pack-title")
    .line_height(px(18.0))
    .flex_shrink_0()
    .px(px(24.0))
    .pt(px(16.0))
    .pb(px(12.0))
    .text_size(px(15.0))
    .font_weight(FontWeight::SEMIBOLD);
    let identity = row(12.0)
        .items_end()
        .child(
            view()
                .test_id("pack-icon")
                .size(px(44.0))
                .justify_center()
                .rounded(px(12.0))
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
                .flex()
                .items_center()
                .label(t(l, "createGroupModal.icon"))
                .text_size(px(22.0))
                .child(text(s.icon.clone()))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if let Some(s) = page.create_group.as_mut()
                        && !s.busy
                    {
                        s.emoji_open = !s.emoji_open;
                        cx.notify();
                    }
                })),
        )
        .child(
            {
                let mut frame = input("pack-name", m).flex_1();
                if s.duplicate() {
                    frame = frame.border_color(Token::Danger.color(m));
                }
                frame.child(
                    chrome::field::field(
                        cx,
                        "pack-name-editor",
                        &s.name,
                        t(l, "createGroupModal.groupName"),
                        |p, value, _cx| {
                            if let Some(s) = p.create_group.as_mut() {
                                s.name = value;
                            }
                        },
                    )
                    .code_size(13.0)
                    .request_focus(focus_editor)
                    .disabled(s.busy)
                    .on_submit(submit),
                )
            }
            .into_element(),
        );
    let desc = input("pack-desc", m)
        .child(
            chrome::field::field(
                cx,
                "pack-desc-editor",
                &s.description,
                t(l, "createGroupModal.description"),
                |p, value, _cx| {
                    if let Some(s) = p.create_group.as_mut() {
                        s.description = value;
                    }
                },
            )
            .code_size(13.0)
            .disabled(s.busy)
            .on_submit(submit),
        )
        .into_element();
    let rows = s.filtered();
    let mut search = row(8.0).child(
        view()
            .pl(px(4.0))
            .mr(px(-4.0))
            .child(crate::icons::icon("search", 14.0, Token::FgMuted.color(m))),
    );
    let mut filter_frame = input("pack-filter", m).flex_1();
    filter_frame = filter_frame.child(
        chrome::field::field(
            cx,
            "pack-filter-editor",
            &s.filter,
            t(l, "createGroupModal.searchSkills"),
            |p, value, _cx| {
                if let Some(s) = p.create_group.as_mut() {
                    s.filter = value;
                }
            },
        )
        .code_size(13.0)
        .disabled(s.busy),
    );
    search = search.child(filter_frame);
    if !rows.is_empty() {
        search = search.child(
            view()
                .test_id("pack-select-all")
                .font_weight(FontWeight::MEDIUM)
                .h(px(32.0))
                .px(px(12.0))
                .rounded(px(6.0))
                .bg(Token::Well.color(m))
                .text_size(px(11.0))
                .cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(m)))
                .child(text(t(
                    l,
                    if s.is_all_marked() {
                        "common.deselectAll"
                    } else {
                        "common.selectAll"
                    },
                )))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if let Some(s) = page.create_group.as_mut() {
                        s.toggle_all();
                        cx.notify();
                    }
                })),
        );
    }
    // 重名提示挂在名称那一行自己的格子里，已选成员条挂在描述框自己的格子里（都接在格子
    // 末尾）：它们来去只动各自格子的末尾，后面的筛选框和候选表在兄弟里的位置不变。nsh 的
    // 无键元素按「下一个同类旧元素」对位，这两条要是作为兄弟插在前面，后面的描述框、筛选框、
    // 候选表会被顶到别的节点上整块重建——真机上输入框丢焦点，候选表的滚动位置回到顶上
    // （见 `a_scrolled_picker_shows_the_row_it_lands_on`）。
    let mut identity_cell = column(0.0).child(identity.into_element());
    if s.duplicate() {
        identity_cell = identity_cell.child(
            view()
                .test_id("pack-duplicate")
                .flex()
                .items_center()
                .pl(px(56.0))
                .gap(px(6.0))
                .mt(px(6.0))
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(Token::Danger.color(m))
                .child(crate::icons::icon("circleAlert", 14.0, Token::Danger.color(m)))
                .child(text(t(l, "createGroupModal.nameExists"))),
        );
    }
    let mut desc_cell = column(0.0).child(desc);
    if !s.members.is_empty() {
        desc_cell = desc_cell.child(selected_members(l, m, s, cx).mt(px(12.0)));
    }
    let mut body = column(12.0)
        .test_id("pack-body")
        .flex_shrink(1.0)
        .min_h(px(0.0))
        .px(px(24.0))
        .py(px(16.0))
        .child(identity_cell)
        .child(desc_cell)
        .child(search)
        .child(picker(l, m, s, rows, cx));
    if let Some(error) = s.error.clone() {
        body = body.child(
            text(error)
                .test_id("pack-error")
                .text_size(px(13.0))
                .text_color(Token::DangerFg.color(m)),
        );
    }
    if s.emoji_open {
        body = body.child(
            view()
                .absolute()
                .inset_0()
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if let Some(s) = page.create_group.as_mut() {
                        s.emoji_open = false;
                        cx.notify();
                    }
                })),
        );
        // emoji 网格盖在遮罩上：absolute 坐标随正文滚动（Kit 同款）。
        body = body.child(emoji_picker(s, m, cx));
    }
    let body = crate::chrome::scroller().flex_shrink(1.0).min_h(px(0.0)).child(
        view().relative().child(body.into_element()),
    );
    let ready = s.create_enabled();
    let mut cancel = view()
        .test_id("pack-cancel")
        .cursor_pointer()
        .px(px(16.0))
        .h(px(32.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .flex_shrink_0()
        .hover(move |s| s.bg(Token::PanelHover.color(m)))
        .child(text(t(l, "createGroupModal.cancel")));
    if s.busy {
        cancel = cancel.opacity(0.5);
    }
    let mut create = row(6.0)
        .test_id("pack-create")
        .justify_center()
        .px(px(16.0))
        .min_w(px(88.0))
        .h(px(32.0))
        .rounded(px(6.0))
        .bg(Token::Well.color(m))
        .text_color(Token::FgMuted.color(m))
        .flex_shrink_0()
        .child(if s.busy {
            crate::icons::spin("pack-submitting".into(), "loader", 12.0, Token::FgMuted.color(m))
        } else {
            crate::icons::icon(
                "plus",
                12.0,
                if ready {
                    Token::OnAccent
                } else {
                    Token::FgMuted
                }
                .color(m),
            )
        })
        .child(text(t(
            l,
            if editing {
                "createGroupModal.save"
            } else {
                "createGroupModal.create"
            },
        )));
    if ready {
        create = create
            .bg(Token::Accent.color(m))
            .text_color(Token::OnAccent.color(m))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::AccentHover.color(m)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| submit(page, cx)));
    }
    let footer = row(8.0)
        .justify_end()
        .px(px(24.0))
        .py(px(14.0))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .text_size(px(11.0))
        .flex_shrink_0()
        .child(
            cancel.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                page.dismiss_dialog(cx);
            })),
        )
        .child(create);
    // Kit 的卡片写 `max_w(relative(1.))`、`max_h(relative(0.85))`，是对着面板算的；nsh 里照
    // chrome 的写法按遮罩量到的大小收（`chrome::pane_fit`）。
    let dialog = chrome::pane_fit(
        column(0.0)
            .test_id("pack-dialog")
            .w(px(512.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(Token::Border.color(m))
            .text_color(Token::Fg.color(m))
            .bg(Token::Card.color(m))
            .overflow_hidden()
            .child(header)
            .child(body)
            .child(footer),
        0.85,
    )
    .on_press(|_event: &PressEvent| {});
    dialog.into_element()
}
