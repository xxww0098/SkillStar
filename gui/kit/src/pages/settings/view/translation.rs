use super::controls::Reveal;
use super::*;
use crate::icons::icon;
use crate::pages::settings::{actions, parts::StatusTone, translation_state::TranslationEngine};
use gpui_kit::base::FocusTrapElement as _;
impl SettingsPage {
    pub(super) fn translation_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let config = &self.state.translation;
        let mut scope = self.preference_group("settings.group.translationScope");
        for (id, title, hint, tone, enabled) in [
            (
                "tran-descriptions",
                "settings.tranDescriptions",
                "settings.tranDescriptionsHint",
                StatusTone::Cyan,
                config.translate_descriptions,
            ),
            (
                "tran-skill-md",
                "settings.tranSkillMd",
                "settings.tranSkillMdHint",
                StatusTone::Accent,
                config.translate_skill_md,
            ),
        ] {
            let descriptions = id == "tran-descriptions";
            scope = scope.child(
                self.preference_row(title, hint, "fileText", tone, !descriptions)
                    .child(
                        self.setting_switch(id, title, enabled)
                            .on_click(cx.listener(move |page, _, _, cx| {
                                if descriptions {
                                    actions::toggle_translation_descriptions(page);
                                } else {
                                    actions::toggle_translation_skill_md(page);
                                }
                                cx.notify();
                            }))
                            .test_support(),
                    ),
            );
        }
        let languages = ss_core::translation::TRANSLATION_LANGUAGES;
        let selected = languages
            .iter()
            .position(|l| config.target_lang.starts_with(l.code))
            .unwrap_or(0);
        scope = scope.child(
            self.preference_row(
                "settings.tranTarget",
                "settings.tranTargetHint",
                "globe",
                StatusTone::Info,
                true,
            )
            .child(
                self.text_slider(
                    "tran-target-motion",
                    selected,
                    languages
                        .iter()
                        .map(|l| (format!("tran-target-{}", l.code).into(), l.label.into())),
                    move |page, index, _| {
                        if let Some(language) = languages.get(index) {
                            page.state.translation.target_lang = language.code.into();
                            actions::save_translation(page);
                        }
                    },
                    cx,
                ),
            ),
        );
        let llm = config.engine == TranslationEngine::Llm;
        let engine = self
            .preference_row(
                "settings.tranEngine",
                if llm {
                    "settings.tranEngineLlmHint"
                } else {
                    "settings.tranEngineMachineHint"
                },
                "sparkle",
                StatusTone::Amber,
                false,
            )
            .child(
                self.text_slider(
                    "tran-engine-motion",
                    usize::from(llm),
                    [
                        (
                            "tran-engine-machine".into(),
                            st(self.locale, "settings.tranEngineMachine").into(),
                        ),
                        (
                            "tran-engine-llm".into(),
                            st(self.locale, "settings.tranEngineLlm").into(),
                        ),
                    ]
                    .into_iter(),
                    |page, index, _| {
                        page.state.translation.engine = if index == 1 {
                            TranslationEngine::Llm
                        } else {
                            TranslationEngine::Machine
                        };
                        page.state.translation_model_menu_open = false;
                        actions::save_translation(page);
                    },
                    cx,
                ),
            );
        let group = self
            .preference_group("settings.group.translationEngine")
            .child(engine)
            .when(llm, |el| el.child(self.llm_block(cx)));
        div()
            .id("settings-translation-section")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(scope)
            .child(group)
            .test_support()
    }

    fn llm_block(&self, cx: &mut Context<Self>) -> Div {
        let m = self.mode;
        let saved = self.state.llm_key_saved;
        let config = &self.state.translation;
        let heading = |key| {
            div()
                .flex()
                .items_center()
                .h(px(22.))
                .gap(px(6.))
                .child(div().flex_1().child(st(self.locale, key)))
        };
        let column = || div().flex().flex_col().flex_1().min_w(px(0.)).gap(px(6.));
        let field = |id: &'static str, value: &str, hint: &str| {
            self.reveal_group(
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .h(px(36.))
                    .px(px(8.))
                    .rounded(px(10.))
                    .bg(Token::Input.color(m))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .font_family(
                        gpui_kit::component::Theme::global(cx)
                            .mono_font_family
                            .clone(),
                    )
                    .child(self.editor(id, value, hint, cx).code_size(12.)),
            )
        };
        let base = column()
            .child(heading("settings.tranLlmBaseUrl"))
            .child(field(
                "tran-llm-base-url",
                &config.llm_base_url,
                ss_core::translation::DEFAULT_LLM_URL,
            ));
        let pill = |id: &'static str| {
            div()
                .id(id)
                .h(px(22.))
                .px(px(7.))
                .rounded_full()
                .border_1()
                .flex()
                .items_center()
                .gap(px(3.))
                .text_size(px(10.))
        };
        let key = column()
            .child(heading("settings.tranLlmKey").when(saved, |row| {
                row.child(
                    pill("tran-llm-key-state")
                        .bg(Token::OkBg.color(m))
                        .border_color(Token::OkBorder.color(m))
                        .text_color(Token::Ok.color(m))
                        .child(icon("check", 11., Token::Ok.color(m)))
                        .child(st(self.locale, "settings.tranLlmKeySaved"))
                        .test_support(),
                )
                .child(
                    pill("tran-llm-key-clear")
                        .role(Role::Button)
                        .aria_label(st(self.locale, "common.clear"))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.border_color(Token::Accent.color(m)))
                        .cursor_pointer()
                        .border_color(Token::Border.color(m))
                        .hover(move |s| {
                            s.bg(Token::DangerBg.color(m))
                                .border_color(Token::DangerBorder.color(m))
                        })
                        .child(icon("x", 11., Token::FgMuted.color(m)))
                        .child(st(self.locale, "common.clear"))
                        .on_click(cx.listener(|page, _, _, cx| {
                            actions::clear_llm_key(page);
                            cx.notify();
                        }))
                        .test_support(),
                )
            }))
            .child(field(
                "tran-llm-key",
                "",
                if saved {
                    "••••••••"
                } else {
                    "API Key"
                },
            ));
        let count = self.state.translation_models.len();
        let hint = if count > 0 {
            stf(
                self.locale,
                "settings.tranLlmModelCount",
                &[("count", &count.to_string())],
            )
        } else {
            st(self.locale, "settings.tranLlmModelHint")
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px(px(18.))
            .pt(px(14.))
            .pb(px(16.))
            .w_full()
            .text_size(px(11.))
            .text_color(Token::FgMuted.color(m))
            .bg(Token::Well.color(m))
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .child(div().flex().gap(px(12.)).child(base).child(key))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .line_height(px(12.))
                            .child(st(self.locale, "settings.tranLlmModel")),
                    )
                    .child(self.model_picker(cx))
                    .when_some(self.state.translation_models_error.clone(), |el, error| {
                        el.child(
                            div()
                                .id("tran-llm-model-error")
                                .line_height(px(18.))
                                .text_color(Token::DangerFg.color(m))
                                .child(error)
                                .test_support(),
                        )
                    })
                    .child(
                        div()
                            .id("tran-llm-model-hint")
                            .line_height(px(18.))
                            .child(hint)
                            .test_support(),
                    ),
            )
    }

    fn model_picker(&self, cx: &mut Context<Self>) -> Div {
        let m = self.mode;
        let config = &self.state.translation;
        let open = self.state.translation_model_menu_open;
        let loading = self.state.translation_models_loading;
        let draft = if self.state.edit_field.as_deref() == Some("tran-llm-model-input") {
            self.state.edit_draft.trim()
        } else {
            config.llm_model.trim()
        };
        let dirty =
            !draft.is_empty() && (!config.llm_model_pinned || draft != config.llm_model.trim());
        let area = div()
            .flex()
            .items_center()
            .h(px(36.))
            .gap(px(4.))
            .pl(px(8.))
            .pr(px(4.))
            .border_1()
            .rounded(px(10.))
            .bg(Token::Input.color(m))
            .border_color(if open { Token::Accent } else { Token::Border }.color(m))
            .child(
                div()
                    .id("tran-llm-model-input")
                    .flex_1()
                    .min_w(px(0.))
                    .font_family(
                        gpui_kit::component::Theme::global(cx)
                            .mono_font_family
                            .clone(),
                    )
                    .child(
                        self.editor("tran-llm-model-input", &config.llm_model, "gpt-4o-mini", cx)
                            .code_size(12.),
                    )
                    .test_support(),
            )
            .when(dirty, |el| {
                el.child(
                    div()
                        .id("tran-llm-model-confirm")
                        .role(Role::Button)
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.border_color(Token::Accent.color(m)))
                        .aria_label(st(self.locale, "common.done"))
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .border_1()
                        .border_color(Token::AccentSoftEdge.color(m))
                        .bg(Token::AccentSoft.color(m))
                        .child(icon("check", 14., Token::AccentFg.color(m)))
                        .on_click(cx.listener(|page, _, _, cx| {
                            if page.state.edit_field.as_deref() == Some("tran-llm-model-input") {
                                actions::commit_text_edit(page);
                            } else {
                                let model = page.state.translation.llm_model.clone();
                                actions::pick_llm_model(page, &model);
                            }
                            cx.notify();
                        }))
                        .test_support(),
                )
            })
            .child(
                div()
                    .id("tran-llm-model-button")
                    .role(Role::Button)
                    .aria_expanded(open)
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(move |s| s.bg(Token::AccentSoft.color(m)))
                    .size(px(28.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .aria_label(st(self.locale, "settings.tranLlmModel"))
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .child(icon(
                        if open { "chevronDown" } else { "chevronRight" },
                        14.,
                        Token::FgMuted.color(m),
                    ))
                    .on_click(cx.listener(|page, _, _, cx| {
                        actions::toggle_llm_model_menu(page);
                        cx.notify();
                    }))
                    .test_support(),
            );
        let pull = div()
            .id("tran-llm-pull")
            .role(Role::Button)
            .aria_label(st(self.locale, "settings.tranLlmModelPull"))
            .when(!loading, |s| crate::toolbar::keyboard_target(s, m))
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(36.))
            .px(px(13.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Well.color(m))
            .text_color(Token::Fg.color(m))
            .when(!loading, |s| {
                s.cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .on_click(cx.listener(|page, _, _, cx| actions::pull_llm_models(page, cx)))
            })
            .child(if loading {
                crate::icons::spin(
                    "settings-pull-models".into(),
                    "refresh",
                    14.,
                    Token::FgMuted.color(m),
                    cx,
                )
            } else {
                icon("refresh", 14., Token::FgMuted.color(m))
            })
            .child(st(self.locale, "settings.tranLlmModelPull"))
            .test_support()
            .a11y_disabled(loading);
        div()
            .flex()
            .gap(px(8.))
            .items_start()
            .child(
                self.reveal_group(
                    div()
                        .id("tran-llm-model-field")
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(area)
                        .when_some(self.model_scope.as_ref(), |s, scope| {
                            s.child(self.translation_models(&scope.container, cx))
                        }),
                ),
            )
            .child(pull)
    }

    fn translation_models(&self, focus: &FocusHandle, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let query = self.state.translation_model_query.trim();
        let lower = query.to_lowercase();
        let mut rows = div()
            .id("tran-llm-model-list")
            .track_scroll(&self.model_scroll)
            .max_h(px(280.))
            .overflow_y_scroll();
        let option = |id: SharedString, name: &str| {
            let model = name.to_string();
            Reveal {
                scroll: self.model_scroll.clone(),
                tab_stop: true,
                row: div()
                    .id(id)
                    .role(Role::RadioButton)
                    .aria_label(model.clone())
                    .aria_selected(self.state.translation.llm_model == model)
                    .aria_toggled((self.state.translation.llm_model == model).into())
                    .focus_visible(move |s| s.bg(Token::AccentSoft.color(mode)))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .px(px(6.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(move |el| el.bg(Token::CardHover.color(mode)))
                    .child(div().truncate().child(model.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        actions::pick_llm_model(this, &model);
                        cx.notify();
                    })),
            }
        };
        if query.is_empty() && self.state.translation_models.is_empty() {
            rows = rows.child(
                div()
                    .id("tran-llm-model-empty")
                    .p(px(8.))
                    .text_size(px(11.))
                    .text_color(Token::FgMuted.color(mode))
                    .child(st(self.locale, "settings.tranLlmModelEmpty"))
                    .test_support(),
            );
        }
        if !query.is_empty()
            && !self
                .state
                .translation_models
                .iter()
                .any(|m| m.eq_ignore_ascii_case(query))
        {
            rows = rows.child(option("tran-llm-model-custom-option".into(), query));
        }
        for model in self
            .state
            .translation_models
            .iter()
            .filter(|m| m.to_lowercase().contains(&lower))
        {
            rows = rows.child(option(format!("tran-llm-model-item-{model}").into(), model));
        }
        div()
            .id("tran-llm-model-menu")
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(8.))
            .rounded(px(8.))
            .bg(Token::Panel.color(mode))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("tran-llm-model-search")
                            .flex_1()
                            .h(px(30.))
                            .px(px(6.))
                            .rounded(px(7.))
                            .bg(Token::Well.color(mode))
                            .child(
                                crate::chrome::field::field(
                                    cx,
                                    "tran-llm-filter",
                                    &self.state.translation_model_query,
                                    i18n::t(self.locale, "settings.tranLlmModelSearch").to_string(),
                                    |page, text, _| {
                                        page.state.translation_model_query = text;
                                        page.model_scroll.set_offset(Point::default());
                                    },
                                )
                                .clearable()
                                .on_submit(cx, |page, _| {
                                    let name =
                                        page.state.translation_model_query.trim().to_string();
                                    if !name.is_empty() {
                                        actions::pick_llm_model(page, &name);
                                    }
                                }),
                            )
                            .test_support(),
                    )
                    .child(
                        div()
                            .id("tran-llm-model-total")
                            .text_size(px(11.))
                            .text_color(Token::FgMuted.color(mode))
                            .child(i18n::tf(
                                self.locale,
                                "settings.tranLlmModelTotal",
                                &[("count", &self.state.translation_models.len().to_string())],
                            ))
                            .test_support(),
                    )
                    .child(
                        self.option_button(
                            "tran-llm-model-menu-confirm".into(),
                            i18n::t(self.locale, "common.done"),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            actions::toggle_llm_model_menu(this);
                            cx.notify();
                        }))
                        .test_support(),
                    ),
            )
            .child(rows.test_support())
            .tab_group()
            .on_key_down(cx.listener(|page, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape"
                    && event.keystroke.modifiers == Modifiers::default()
                {
                    page.state.translation_model_menu_open = false;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .test_support()
            .focus_trap("tran-llm-model-menu", focus)
    }
}
