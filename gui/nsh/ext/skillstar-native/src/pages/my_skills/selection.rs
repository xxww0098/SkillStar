//! 批量选择胶囊（`selection-bar`）与「连接到 agent」菜单（Kit 的 `view/selection.rs`）。

use std::collections::BTreeSet;

use nsh_core::prelude::*;

use super::{MySkillsPage, view::PageCx};
use crate::{
    i18n::t,
    pages::my_skills::{
        detail_facts::description_source,
        selection_bar::{
            LINK_AGENTS_VISIBLE, LINK_AGENTS_VIEW_H, SELECTION_BAR_INSET, TranslationGate,
            select_all_face, targetable_agents, toggle_select_all, translate_idle_names,
            updates_in_selection,
        },
    },
    theme::{Token, mode},
};

struct Descriptions<'a>(
    &'a dyn crate::pages::my_skills::residual_actions::MySkillsResidualActions,
    &'a std::collections::BTreeMap<String, String>,
);

impl TranslationGate for Descriptions<'_> {
    fn needs_translation(&self, source: &str) -> bool {
        self.0.needs_translation(source)
    }
    fn cached_translation(&self, source: &str) -> Option<String> {
        self.1
            .get(source)
            .cloned()
            .or_else(|| self.0.description_lookup(source))
    }
}

impl MySkillsPage {
    fn untranslated_selection(
        &self,
        actions: &dyn crate::pages::my_skills::residual_actions::MySkillsResidualActions,
    ) -> Vec<String> {
        translate_idle_names(
            &self.state.skills,
            &self.state.selected_batch,
            &self.state.description_choices,
            actions.descriptions_enabled(),
            &Descriptions(actions, &self.drawer_lookup),
        )
    }

    /// `batch-translate-btn`：把选中技能的未译描述记成「用译文」，缺的补一次 fill。
    pub(super) fn run_batch_translate(&mut self, cx: &PageCx) {
        if self.batch_translating || self.state.busy.is_some() {
            return;
        }
        let Some(actions) = self.residual_actions.clone() else {
            return;
        };
        let names = self.untranslated_selection(actions.as_ref());
        if names.is_empty() {
            return;
        }
        if let Err(error) = actions.set_description_choices(&names) {
            crate::events::toast(error, crate::events::ToastTone::Error);
        }
        let mut sources = BTreeSet::new();
        for name in names {
            if self.state.selected_skill.as_ref() == Some(&name) {
                self.drawer_show_translation = true;
            }
            if let Some(source) = self
                .state
                .skills
                .iter()
                .find(|skill| skill.name == name)
                .and_then(description_source)
                && !self.drawer_lookup.contains_key(&source)
            {
                if let Some(translated) = actions.description_lookup(&source) {
                    self.drawer_lookup.insert(source, translated);
                } else {
                    sources.insert(source);
                }
            }
            self.state.description_choices.insert(name, true);
        }
        cx.notify();
        if sources.is_empty() {
            return;
        }
        let sources: Vec<_> = sources.into_iter().collect();
        self.batch_translating = true;
        self.fill_async(actions.as_ref(), sources, cx, |page, result| {
            page.batch_translating = false;
            let error = match result {
                Ok(report) => {
                    let empty = report.done.is_empty();
                    page.drawer_lookup.extend(report.done);
                    report
                        .rejection
                        .map(|reason| {
                            crate::pages::my_skills::drawer_translate::rejection_message(
                                page.locale,
                                &reason.model,
                                &reason.detail,
                            )
                        })
                        .or_else(|| {
                            empty.then(|| {
                                t(page.locale, "detailPanel.translationFailed").to_string()
                            })
                        })
                }
                Err(error) => Some(error),
            };
            if let Some(error) = error {
                crate::events::toast(error, crate::events::ToastTone::Error);
            }
        });
    }
}

/// 底部居中的选择胶囊：全选 / 建卡组 / 连 agent / 批量翻译 / 批量更新 / 卸载 / 清除。
pub(super) fn selection_bar(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let theme = mode().get();
    let locale = page.locale;
    let count = page.state.selected_batch.len();
    let face = select_all_face(&page.state.current_filtered(), &page.state.selected_batch);
    let updates = updates_in_selection(&page.state.skills, &page.state.selected_batch);
    let busy = page.state.busy.as_deref();
    let open = page.state.link_menu_open && busy.is_none();
    let can_translate = !page.batch_translating
        && page
            .residual_actions
            .as_ref()
            .is_some_and(|actions| !page.untranslated_selection(actions.as_ref()).is_empty());
    let label = |key: &str| t(locale, key).to_string();
    let muted = Token::FgMuted.color(theme);
    let divider = || {
        view()
            .w(px(1.))
            .h(px(16.))
            .mx(px(2.))
            .flex_shrink_0()
            .bg(Token::BorderSoft.color(theme))
    };
    let link_button = || {
        button(theme, "batch-link-trigger", true)
            .child(crate::icons::icon("link", 12., muted))
            .child(text(label("selectionBar.linkToAgent")))
            .child(crate::icons::icon("chevronUp", 11., muted))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                if page.state.busy.is_none() {
                    page.state.link_menu_open = !page.state.link_menu_open;
                    cx.notify();
                }
            }))
    };
    let link: AnyElement = if open {
        // Kit 把菜单的下沿放在连 agent 钮下沿之上 30，钮 24 高：离钮的上沿 6。
        crate::chrome::menu_at(
            link_button(),
            Some(link_menu(page, theme, cx)),
            crate::chrome::Anchor::TopLeft,
            6.0,
            cx,
            |page| page.state.link_menu_open = false,
        )
    } else {
        link_button().into_element()
    };
    let mut pill = view()
        .test_id("selection-pill")
        .flex()
        .flex_wrap()
        .max_w(relative(1.0))
        .items_center()
        .justify_center()
        .gap(px(4.))
        .pl(px(6.))
        .pr(px(8.))
        .py(px(6.))
        .rounded(px(999.))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
        .shadow(crate::material::Surface::Floating.shadow(theme))
        .child(
            view()
                .test_id("selection-count")
                .flex_shrink_0()
                .px(px(10.))
                .py(px(2.))
                .rounded(px(999.))
                .bg(Token::Accent.color(theme))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(14.))
                .text_color(Token::OnAccent.color(theme))
                .child(text(
                    label("selectionBar.selected").replace("{{count}}", &count.to_string()),
                )),
        )
        .child(
            button(theme, "select-all-toggle-btn", true)
                .child(crate::icons::icon(
                    face.icon,
                    12.,
                    if face.all {
                        Token::Accent.color(theme)
                    } else {
                        muted
                    },
                ))
                .child(text(label(if face.all {
                    "common.deselectAll"
                } else {
                    "common.selectAll"
                })))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    let filtered = page.state.current_filtered();
                    toggle_select_all(&mut page.state.selected_batch, &filtered);
                    cx.notify();
                })),
        )
        .child(divider())
        .child(
            button(theme, "batch-build-deck-btn", true)
                .child(crate::icons::icon("layers", 12., muted))
                .child(text(label("selectionBar.buildDeck")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if page.state.busy.is_none() && !page.state.selected_batch.is_empty() {
                        let initial_members = page.state.selected_batch.iter().cloned().collect();
                        cx.emit(crate::events::ShellEvent::RequestCreateGroup(
                            crate::events::CreateGroupRequest { initial_members },
                        ));
                    }
                })),
        )
        .child(link)
        .child(
            button(theme, "batch-translate-btn", can_translate)
                .child(crate::icons::icon("languages", 12., muted))
                .child(text(label("selectionBar.translateDescriptions")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.run_batch_translate(cx);
                })),
        );
    {
        let mut update_button = button(theme, "batch-update-btn", updates > 0)
            .child(if busy == Some("batch_update") {
                crate::pages::my_skills::update_icon::face("selection", true, muted)
            } else {
                crate::icons::icon("chevronsUp", 12., muted)
            })
            .child(text(label("common.update")));
        if updates > 0 {
            update_button = update_button
                .child(
                    view()
                        .test_id("batch-update-count")
                        .px(px(6.))
                        .rounded(px(999.))
                        .bg(Token::AccentSoft.color(theme))
                        .text_color(Token::AccentFg.color(theme))
                        .font_weight(FontWeight::NORMAL)
                        .child(text(updates.to_string())),
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.run_batch_update_selected(cx);
                }));
        }
        pill = pill.child(update_button);
    }
    pill = pill
        .child(
            button(theme, "batch-uninstall-btn", true)
                .text_color(Token::Danger.color(theme))
                .child(if busy == Some("batch_uninstall") {
                    crate::icons::spin(
                        "batch-uninstalling".into(),
                        "trash",
                        12.,
                        Token::Danger.color(theme),
                    )
                } else {
                    crate::icons::icon("trash", 12., Token::Danger.color(theme))
                })
                .child(text(label("common.uninstall")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if page.state.busy.is_some() {
                        return;
                    }
                    let names = page.state.selected_batch.clone();
                    crate::dialog::Confirm::uninstall(
                        page.locale,
                        crate::dialog::uninstall_title_count(page.locale, names.len()),
                    )
                    .open(cx, move |page, cx| {
                        if names == page.state.selected_batch {
                            page.run_batch_uninstall_selected(cx);
                        }
                    });
                })),
        )
        .child(divider())
        .child(
            button(theme, "selection-clear", true)
                .label(label("common.clear"))
                .tooltip(crate::chrome::tip(label("common.clear")))
                .child(crate::icons::icon("x", 13., muted))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.clear_batch();
                    cx.notify();
                })),
        );
    view()
        .test_id("selection-bar")
        .absolute()
        .bottom(px(SELECTION_BAR_INSET))
        .left(px(0.))
        .right(px(0.))
        .flex()
        .justify_center()
        .child(pill)
        .into_element()
}

/// 胶囊里的一颗小按钮（enabled 才接按压；灰的那颗只摆样子）。
fn button(theme: crate::theme::ThemeMode, id: &'static str, enabled: bool) -> nsh_core::element::View {
    let base = view()
        .test_id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(24.))
        .px(px(8.))
        .rounded(px(999.))
        .text_size(px(11.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::Fg.color(theme));
    if enabled {
        base.cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(theme)))
    } else {
        base.cursor(Cursor::Default).opacity(0.45)
    }
}

/// 「连接到 agent」菜单：标题、targetable agent 行（超过 6 个在 198 高的滚区里）、
/// 全部取消连接（Kit 的 `link_menu`）。
fn link_menu(page: &MySkillsPage, theme: crate::theme::ThemeMode, cx: &PageCx) -> AnyElement {
    let locale = page.locale;
    let agents = targetable_agents(&page.state.profiles);
    let mut menu = view()
        .test_id("selection-link-menu")
        .w(px(224.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(6.))
        .rounded(px(12.))
        .map(|el| crate::material::Surface::Floating.style(el, theme))
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(Token::FgMuted.color(theme))
        .child(
            view()
                .px(px(8.))
                .py(px(4.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(t(locale, "selectionBar.linkToAgent").to_string())),
        );
    if agents.is_empty() {
        menu = menu.child(
            view()
                .test_id("selection-link-empty")
                .px(px(8.))
                .py(px(6.))
                .child(text(t(locale, "selectionBar.noAgents").to_string())),
        );
    } else {
        let scrollable = agents.len() > LINK_AGENTS_VISIBLE;
        let mut rows = view().flex().flex_col().gap(px(2.)).min_w(px(0.)).w_full();
        for agent in agents {
            let id = agent.id;
            let badge = crate::chrome::agent_rail::badge(&id, &agent.display_name, None, theme);
            rows = rows.child(
                view()
                    .test_id(&format!("selection-link-agent-{id}"))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .h(px(30.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_color(Token::Fg.color(theme))
                    .hover(move |s| s.bg(Token::PanelHover.color(theme)))
                    .child(badge)
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .child(text(agent.display_name).truncate()),
                    )
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.run_batch_link_to_agent(&id, cx);
                    })),
            );
        }
        let list = view()
            .test_id("selection-link-agents")
            .w_full()
            .min_w(px(0.))
            .flex_shrink_0();
        let rows_block = if scrollable {
            list.h(px(LINK_AGENTS_VIEW_H)).child(
                crate::chrome::scroller()
                    .test_id("selection-link-agents-scroll")
                    .size_full()
                    .child(rows),
            )
        } else {
            list.child(rows)
        };
        menu = menu.child(rows_block);
    }
    menu.child(
        view()
            .test_id("batch-unlink-all")
            .mt(px(4.))
            .pt(px(4.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(theme))
            .child(
                view()
                    .test_id("batch-unlink-all-btn")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::WarnHover.color(theme)))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::Warn.color(theme))
                    .child(crate::icons::icon("link2Off", 12., Token::Warn.color(theme)))
                    .child(text(t(locale, "selectionBar.unlinkAll").to_string()))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.run_unlink_all(cx);
                    })),
            ),
    )
    .into_element()
}
