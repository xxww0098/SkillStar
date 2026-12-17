use super::*;
use crate::pages::my_skills::selection_bar::{
    LINK_AGENTS_VIEW_H, LINK_AGENTS_VISIBLE, SELECTION_BAR_INSET, select_all_face,
    targetable_agents, toggle_select_all, updates_in_selection,
};
use crate::theme::Token;

impl MySkillsPage {
    pub(super) fn selection_bar(
        &self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.mode;
        let count = self.state.selected_batch.len();
        let face = select_all_face(&self.state.current_filtered(), &self.state.selected_batch);
        let updates = updates_in_selection(&self.state.skills, &self.state.selected_batch);
        let busy = self.state.busy.as_deref();
        let open = self.state.link_menu_open && busy.is_none();
        let can_translate = !self.batch_translating
            && self
                .residual_actions
                .as_ref()
                .is_some_and(|actions| !self.untranslated_selection(actions.as_ref()).is_empty());
        let label = |key: &str| i18n::t(self.locale, key).to_string();
        let muted = Token::FgMuted.color(mode);
        let divider = || {
            div()
                .w(px(1.))
                .h(px(16.))
                .mx(px(2.))
                .flex_shrink_0()
                .bg(Token::BorderSoft.color(mode))
        };
        let button = |id: &'static str, enabled: bool| {
            div()
                .id(id)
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
                .text_color(Token::Fg.color(mode))
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                })
                .when(!enabled, |el| el.cursor_default().opacity(0.45))
                .test_support()
        };
        let mut link = div().relative().flex_shrink_0().child(
            button("batch-link-trigger", true)
                .when(open, |el| el.bg(Token::AccentSoft.color(mode)))
                .child(crate::icons::icon(
                    "link",
                    12.,
                    if open {
                        Token::AccentFg.color(mode)
                    } else {
                        muted
                    },
                ))
                .child(label("selectionBar.linkToAgent"))
                .child(crate::icons::icon("chevronUp", 11., muted))
                .on_click(cx.listener(|page, _, _, cx| {
                    if page.state.busy.is_none() {
                        page.state.link_menu_open = !page.state.link_menu_open;
                        cx.notify();
                    }
                })),
        );
        if open {
            // Consume the outside click before the board or sidebar can handle it.
            let dismiss = div()
                .id("selection-link-dismiss")
                .w(viewport.width)
                .h(viewport.height)
                .occlude()
                .on_click(cx.listener(|page, _, _, cx| {
                    cx.stop_propagation();
                    page.state.link_menu_open = false;
                    cx.notify();
                }))
                .test_support();
            link = link
                .child(
                    deferred(anchored().position(point(px(0.), px(0.))).child(dismiss))
                        .with_priority(1),
                )
                .child(
                    deferred(
                        div()
                            .absolute()
                            .left(px(0.))
                            .bottom(px(30.))
                            .occlude()
                            .shadow_lg()
                            .child(self.link_menu(cx)),
                    )
                    .with_priority(2),
                );
        }
        let pill = div()
            .id("selection-pill")
            .occlude()
            .flex()
            .flex_wrap()
            .max_w_full()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .pl(px(6.))
            .pr(px(8.))
            .py(px(6.))
            .rounded(px(999.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode))
            .child(
                div()
                    .id("selection-count")
                    .flex_shrink_0()
                    .px(px(10.))
                    .py(px(2.))
                    .rounded(px(999.))
                    .bg(Token::Accent.color(mode))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(14.))
                    .text_color(Token::OnAccent.color(mode))
                    .child(label("selectionBar.selected").replace("{{count}}", &count.to_string()))
                    .test_support(),
            )
            .child(
                button("select-all-toggle-btn", true)
                    .child(crate::icons::icon(
                        face.icon,
                        12.,
                        if face.all {
                            Token::Accent.color(mode)
                        } else {
                            muted
                        },
                    ))
                    .child(label(if face.all {
                        "common.deselectAll"
                    } else {
                        "common.selectAll"
                    }))
                    .on_click(cx.listener(|page, _, _, cx| {
                        let filtered = page.state.current_filtered();
                        toggle_select_all(&mut page.state.selected_batch, &filtered);
                        cx.notify();
                    })),
            )
            .child(divider())
            .child(
                button("batch-build-deck-btn", true)
                    .child(crate::icons::icon("layers", 12., muted))
                    .child(label("selectionBar.buildDeck"))
                    .on_click(cx.listener(|page, _, _, cx| {
                        if page.state.busy.is_none()
                            && !page.state.selected_batch.is_empty()
                            && let Some(bus) = &page.bus
                        {
                            let initial_members =
                                page.state.selected_batch.iter().cloned().collect();
                            bus.update(cx, |_, cx| {
                                cx.emit(crate::events::ShellEvent::RequestCreateGroup(
                                    crate::events::CreateGroupRequest { initial_members },
                                ))
                            });
                        }
                    })),
            )
            .child(link)
            .child(
                button("batch-translate-btn", can_translate)
                    .child(crate::icons::icon("languages", 12., muted))
                    .child(label("selectionBar.translateDescriptions"))
                    .when(can_translate, |el| {
                        el.on_click(cx.listener(|page, _, _, cx| page.run_batch_translate(cx)))
                    }),
            )
            .child(
                button("batch-update-btn", updates > 0)
                    .child(if busy == Some("batch_update") {
                        update_icon::face("selection", true, muted, cx)
                    } else {
                        crate::icons::icon("chevronsUp", 12., muted)
                    })
                    .child(label("common.update"))
                    .when(updates > 0, |el| {
                        el.child(
                            div()
                                .id("batch-update-count")
                                .px(px(6.))
                                .rounded(px(999.))
                                .bg(Token::AccentSoft.color(mode))
                                .text_color(Token::AccentFg.color(mode))
                                .font_weight(FontWeight::NORMAL)
                                .child(updates.to_string())
                                .test_support(),
                        )
                        .on_click(cx.listener(|page, _, _, cx| page.run_batch_update_selected(cx)))
                    }),
            )
            .child(
                button("batch-uninstall-btn", true)
                    .text_color(Token::Danger.color(mode))
                    .child(if busy == Some("batch_uninstall") {
                        update_icon::spin(
                            "batch-uninstalling".into(),
                            "trash",
                            12.,
                            Token::Danger.color(mode),
                            cx,
                        )
                    } else {
                        crate::icons::icon("trash", 12., Token::Danger.color(mode))
                    })
                    .child(label("common.uninstall"))
                    .on_click(cx.listener(|page, _, window, cx| {
                        if page.state.busy.is_some() {
                            return;
                        }
                        let names = page.state.selected_batch.clone();
                        crate::dialog::Confirm::uninstall(
                            page.locale,
                            crate::dialog::uninstall_title_count(page.locale, names.len()),
                        )
                        .open(
                            page.locale,
                            page.mode,
                            window,
                            cx,
                            move |page, cx| {
                                if names == page.state.selected_batch {
                                    page.run_batch_uninstall_selected(cx);
                                }
                            },
                        );
                    })),
            )
            .child(divider())
            .child(
                button("selection-clear", true)
                    .aria_label(label("common.clear"))
                    .tooltip(crate::chrome::tip(label("common.clear")))
                    .child(crate::icons::icon("x", 13., muted))
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.state.clear_batch();
                        cx.notify();
                    })),
            );
        div()
            .id("selection-bar")
            .absolute()
            .bottom(px(SELECTION_BAR_INSET))
            .left(px(0.))
            .right(px(0.))
            .flex()
            .justify_center()
            .child(pill.test_support())
            .test_support()
            .into_any_element()
    }

    fn link_menu(&self, cx: &Context<Self>) -> AnyElement {
        let mode = self.mode;
        let agents = targetable_agents(&self.state.profiles);
        let mut menu = div()
            .id("selection-link-menu")
            .w(px(224.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(6.))
            .rounded(px(12.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Card.color(mode))
            .text_size(px(11.))
            .line_height(px(14.))
            .text_color(Token::FgMuted.color(mode))
            .child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(i18n::t(self.locale, "selectionBar.linkToAgent").to_string()),
            );
        if agents.is_empty() {
            menu = menu.child(
                div()
                    .id("selection-link-empty")
                    .px(px(8.))
                    .py(px(6.))
                    .child(i18n::t(self.locale, "selectionBar.noAgents").to_string())
                    .test_support(),
            );
        } else {
            let scrollable = agents.len() > LINK_AGENTS_VISIBLE;
            let mut rows = div().flex().flex_col().gap(px(2.)).min_w(px(0.)).w_full();
            for agent in agents {
                let id = agent.id;
                let badge = crate::chrome::agent_rail::badge(&id, &agent.display_name, None, mode);
                rows =
                    rows.child(
                        div()
                            .id(format!("selection-link-agent-{id}"))
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(6.))
                            .px(px(8.))
                            .h(px(30.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_color(Token::Fg.color(mode))
                            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                            .child(badge)
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .flex_1()
                                    .truncate()
                                    .child(agent.display_name),
                            )
                            .on_click(cx.listener(move |page, _, _, cx| {
                                page.run_batch_link_to_agent(&id, cx)
                            }))
                            .test_support(),
                    );
            }
            let list = div()
                .id("selection-link-agents")
                .w_full()
                .min_w(px(0.))
                .flex_shrink_0();
            menu = menu.child(
                if scrollable {
                    list.h(px(LINK_AGENTS_VIEW_H)).child(
                        div()
                            .id("selection-link-agents-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .child(rows)
                            .test_support(),
                    )
                } else {
                    list.child(rows)
                }
                .test_support(),
            );
        }
        menu.child(
            div()
                .id("batch-unlink-all")
                .mt(px(4.))
                .pt(px(4.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(
                    div()
                        .id("batch-unlink-all-btn")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(Token::WarnHover.color(mode)))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Token::Warn.color(mode))
                        .child(crate::icons::icon("link2Off", 12., Token::Warn.color(mode)))
                        .child(i18n::t(self.locale, "selectionBar.unlinkAll").to_string())
                        .on_click(cx.listener(|page, _, _, cx| page.run_unlink_all(cx)))
                        .test_support(),
                )
                .test_support(),
        )
        .test_support()
        .into_any_element()
    }
}

use crate::pages::my_skills::{
    detail_facts::description_source,
    residual_actions::{DrawerTranslationReport, MySkillsResidualActions},
    selection_bar::{TranslationGate, translate_idle_names},
};

struct Descriptions<'a>(
    &'a dyn MySkillsResidualActions,
    &'a BTreeMap<String, String>,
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
    fn untranslated_selection(&self, actions: &dyn MySkillsResidualActions) -> Vec<String> {
        translate_idle_names(
            &self.state.skills,
            &self.state.selected_batch,
            &self.state.description_choices,
            actions.descriptions_enabled(),
            &Descriptions(actions, &self.drawer_lookup),
        )
    }

    fn run_batch_translate(&mut self, cx: &mut Context<Self>) {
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
                            super::super::drawer_translate::rejection_message(
                                page.locale,
                                &reason.model,
                                &reason.detail,
                            )
                        })
                        .or_else(|| {
                            empty.then(|| {
                                i18n::t(page.locale, "detailPanel.translationFailed").to_string()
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

    pub(in crate::pages::my_skills) fn fill_async(
        &mut self,
        actions: &dyn MySkillsResidualActions,
        sources: Vec<String>,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Result<DrawerTranslationReport, String>) + 'static,
    ) {
        let Some(worker) = actions.worker() else {
            done(self, actions.fill_descriptions(&sources));
            return;
        };
        crate::domain_task::run(
            cx,
            move || worker.fill_descriptions(&sources),
            move |page, result, _| done(page, result),
        );
    }
}
