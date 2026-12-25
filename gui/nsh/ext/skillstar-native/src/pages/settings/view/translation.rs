//! 翻译分区：范围开关、目标语言、引擎选择，以及 LLM 的接口地址、密钥与模型
//! 下拉。模型菜单直接嵌在页面视图里画（Kit 的 FocusTrap/焦点陷阱不搬——Esc
//! 关菜单由壳的设置页 Esc 次序负责）。

use nsh_core::prelude::*;

use crate::i18n;
use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::translation_state::TranslationEngine;
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::Token;

use super::actions;

fn mode() -> crate::theme::ThemeMode {
    crate::theme::mode().get()
}

pub(super) fn translation_body(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let config = &page.state.translation;
    let mut scope = controls::preference_group(page, "settings.group.translationScope", m);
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
            controls::preference_row(page, title, hint, "fileText", tone, !descriptions, m).child(
                controls::setting_switch(page, id, title, enabled, m)
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        if descriptions {
                            actions::toggle_translation_descriptions(page);
                        } else {
                            actions::toggle_translation_skill_md(page);
                        }
                        cx.notify();
                    })),
            ),
        );
    }
    let languages = ss_core::translation::TRANSLATION_LANGUAGES;
    let selected = languages
        .iter()
        .position(|l| config.target_lang.starts_with(l.code))
        .unwrap_or(0);
    let options = languages
        .iter()
        .map(|l| (format!("tran-target-{}", l.code), l.label.to_string()))
        .collect::<Vec<_>>();
    scope = scope.child(
        controls::preference_row(page, "settings.tranTarget", "settings.tranTargetHint", "globe", StatusTone::Info, true, m)
            .child(controls::text_slider(
                cx,
                "tran-target-motion",
                selected,
                &options,
                move |page, index, _cx| {
                    if let Some(language) = languages.get(index) {
                        page.state.translation.target_lang = language.code.to_string();
                        actions::save_translation(page);
                    }
                },
                m,
            )),
    );
    let llm = config.engine == TranslationEngine::Llm;
    let engine = controls::preference_row(
        page,
        "settings.tranEngine",
        if llm {
            "settings.tranEngineLlmHint"
        } else {
            "settings.tranEngineMachineHint"
        },
        "sparkle",
        StatusTone::Amber,
        false,
        m,
    )
    .child(controls::text_slider(
        cx,
        "tran-engine-motion",
        usize::from(llm),
        &[
            (
                "tran-engine-machine".into(),
                st(page.locale, "settings.tranEngineMachine"),
            ),
            ("tran-engine-llm".into(), st(page.locale, "settings.tranEngineLlm")),
        ],
        |page, index, _cx| {
            page.state.translation.engine = if index == 1 {
                TranslationEngine::Llm
            } else {
                TranslationEngine::Machine
            };
            page.state.translation_model_menu_open = false;
            actions::save_translation(page);
        },
        m,
    ));
    let mut group = controls::preference_group(page, "settings.group.translationEngine", m)
        .child(engine);
    if llm {
        group = group.child(llm_block(page, cx));
    }
    view()
        .test_id("settings-translation-section")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(scope)
        .child(group)
        .into_element()
}

/// LLM 引擎展开区：接口地址、密钥与模型下拉。
fn llm_block(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let saved = page.state.llm_key_saved;
    let base_url = page.state.translation.llm_base_url.clone();
    let heading = |key: &str| {
        view()
            .flex()
            .items_center()
            .h(px(22.0))
            .gap(px(6.0))
            .child(view().flex_1().child(text(st(l, key))))
    };
    let column = || view().flex().flex_col().flex_1().min_w(px(0.0)).gap(px(6.0));
    let mut field = |id: &'static str, value: String, hint: &str| {
        view()
            .flex()
            .items_center()
            .h(px(36.0))
            .px(px(8.0))
            .rounded(px(10.0))
            .bg(Token::Input.color(m))
            .border_1()
            .border_color(Token::Border.color(m))
            .font_family(MONO_FONT)
            .child(controls::editor(page, cx, id, &value, hint, move |page, text, _cx| {
                super::preferences::on_edit(page, id, text);
            })
            .code_size(12.0))
    };
    let base = column()
        .child(heading("settings.tranLlmBaseUrl"))
        .child(field(
            "tran-llm-base-url",
            base_url,
            ss_core::translation::DEFAULT_LLM_URL,
        ));
    let pill = |id: &'static str| {
        view()
            .test_id(id)
            .h(px(22.0))
            .px(px(7.0))
            .rounded_full()
            .border_1()
            .flex()
            .items_center()
            .gap(px(3.0))
            .text_size(px(10.0))
    };
    let mut key_heading = heading("settings.tranLlmKey");
    if saved {
        key_heading = key_heading
            .child(
                pill("tran-llm-key-state")
                    .bg(Token::OkBg.color(m))
                    .border_color(Token::OkBorder.color(m))
                    .text_color(Token::Ok.color(m))
                    .child(crate::icons::icon("check", 11.0, Token::Ok.color(m)))
                    .child(text(st(l, "settings.tranLlmKeySaved"))),
            )
            .child(
                pill("tran-llm-key-clear")
                    .role(AccessibilityRole::Button)
                    .label(st(l, "common.clear").to_owned())
                    .cursor_pointer()
                    .border_color(Token::Border.color(m))
                    .hover(move |s| {
                        s.bg(Token::DangerBg.color(m))
                            .border_color(Token::DangerBorder.color(m))
                    })
                    .child(crate::icons::icon("x", 11.0, Token::FgMuted.color(m)))
                    .child(text(st(l, "common.clear")))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        actions::clear_llm_key(page);
                        cx.notify();
                    })),
            );
    }
    let key = column().child(key_heading).child(field(
        "tran-llm-key",
        String::new(),
        if saved { "••••••••" } else { "API Key" },
    ));
    let count = page.state.translation_models.len();
    let hint = if count > 0 {
        stf(
            page.locale,
            "settings.tranLlmModelCount",
            &[("count", &count.to_string())],
        )
    } else {
        st(page.locale, "settings.tranLlmModelHint")
    };
    let mut block = view()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .px(px(18.0))
        .pt(px(14.0))
        .pb(px(16.0))
        .w_full()
        .text_size(px(11.0))
        .text_color(Token::FgMuted.color(m))
        .bg(Token::Well.color(m))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .child(view().flex().gap(px(12.0)).child(base).child(key))
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    view()
                        .line_height(px(12.0))
                        .child(text(st(page.locale, "settings.tranLlmModel"))),
                )
                .child(model_picker(page, cx)),
        );
    if let Some(error) = page.state.translation_models_error.clone() {
        block = block.child(
            view()
                .test_id("tran-llm-model-error")
                .line_height(px(18.0))
                .text_color(Token::DangerFg.color(m))
                .child(text(error)),
        );
    }
    block = block.child(
        view()
            .test_id("tran-llm-model-hint")
            .line_height(px(18.0))
            .child(text(hint)),
    );
    block.into_element()
}

/// 模型选择器：当前模型的受控输入、确认按钮、菜单开关与「拉取」。
fn model_picker(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let open = page.state.translation_model_menu_open;
    let loading = page.state.translation_models_loading;
    let model = page.state.translation.llm_model.clone();
    let draft = if page.state.edit_field.as_deref() == Some("tran-llm-model-input") {
        page.state.edit_draft.trim().to_owned()
    } else {
        model.trim().to_owned()
    };
    let dirty = !draft.is_empty()
        && (!page.state.translation.llm_model_pinned
            || draft != page.state.translation.llm_model.trim());
    let mut area = view()
        .flex()
        .items_center()
        .h(px(36.0))
        .gap(px(4.0))
        .pl(px(8.0))
        .pr(px(4.0))
        .border_1()
        .rounded(px(10.0))
        .bg(Token::Input.color(m))
        .border_color(if open { Token::Accent } else { Token::Border }.color(m))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .font_family(MONO_FONT)
                .test_id("tran-llm-model-input")
                .child(
                    controls::editor(
                        page,
                        cx,
                        "tran-llm-model-input",
                        &model,
                        "gpt-4o-mini",
                        |page, text, _cx| super::preferences::on_edit(page, "tran-llm-model-input", text),
                    )
                    .code_size(12.0),
                ),
        );
    if dirty {
        area = area.child(
            crate::toolbar::keyboard_target(view().test_id("tran-llm-model-confirm"), m)
                .role(AccessibilityRole::Button)
                .label(i18n::t(page.locale, "common.done").to_owned())
                .h(px(26.0))
                .px(px(8.0))
                .rounded(px(7.0))
                .cursor_pointer()
                .flex()
                .items_center()
                .border_1()
                .border_color(Token::AccentSoftEdge.color(m))
                .bg(Token::AccentSoft.color(m))
                .child(crate::icons::icon("check", 14.0, Token::AccentFg.color(m)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if page.state.edit_field.as_deref() == Some("tran-llm-model-input") {
                        actions::commit_text_edit(page);
                    } else {
                        let model = page.state.translation.llm_model.clone();
                        actions::pick_llm_model(page, &model);
                    }
                    cx.notify();
                })),
        );
    }
    area = area.child(
        crate::toolbar::keyboard_target(view().test_id("tran-llm-model-button"), m)
            .role(AccessibilityRole::Button)
            .label(st(page.locale, "settings.tranLlmModel").to_owned())
            .accessibility_state(AccessibilityState {
                expanded: Some(open),
                ..AccessibilityState::default()
            })
            .size(px(28.0))
            .rounded(px(7.0))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .child(crate::icons::icon(
                if open { "chevronDown" } else { "chevronRight" },
                14.0,
                Token::FgMuted.color(m),
            ))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                actions::toggle_llm_model_menu(page);
                cx.notify();
            })),
    );
    let mut pull = view()
        .test_id("tran-llm-pull")
        .role(AccessibilityRole::Button)
        .label(st(page.locale, "settings.tranLlmModelPull").to_owned())
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(36.0))
        .px(px(13.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Well.color(m))
        .text_color(Token::Fg.color(m))
        .child(if loading {
            crate::icons::spin("settings-pull-models".into(), "refresh", 14.0, Token::FgMuted.color(m))
        } else {
            crate::icons::icon("refresh", 14.0, Token::FgMuted.color(m))
        })
        .child(text(st(page.locale, "settings.tranLlmModelPull")))
        .accessibility_state(AccessibilityState {
            disabled: loading,
            ..AccessibilityState::default()
        });
    if !loading {
        pull = pull
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                actions::pull_llm_models(page, cx);
            }));
    } else {
        pull = pull.opacity(0.6);
    }
    let mut field = view()
        .test_id("tran-llm-model-field")
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(area);
    if open {
        field = field.child(translation_models(page, cx));
    }
    view().flex().gap(px(8.0)).items_start().child(field).child(pull).into_element()
}

/// 模型菜单：过滤输入、列表、总数与「完成」。
fn translation_models(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let query = page.state.translation_model_query.trim().to_string();
    let lower = query.to_lowercase();
    let mut scroller = crate::chrome::scroller()
        .test_id("tran-llm-model-list")
        .max_h(px(280.0));
    if let Some(handle) = page.model_scroll {
        scroller = scroller.element_ref(&handle);
    }
    let option = |name: &str| {
        let model = name.to_string();
        let selected = page.state.translation.llm_model == model;
        let mut row = view()
            .test_id(&format!("tran-llm-model-item-{model}"))
            .role(AccessibilityRole::Radio)
            .label(model.clone())
            .accessibility_state(AccessibilityState {
                selected,
                ..AccessibilityState::default()
            })
            .h(px(32.0))
            .flex()
            .items_center()
            .px(px(6.0))
            .rounded(px(5.0))
            .cursor_pointer()
            .hover(move |el| el.bg(Token::CardHover.color(m)))
            .child(view().truncate().child(text(model.clone())))
            .on_press(cx.listener(move |this, cx, _event: &PressEvent| {
                actions::pick_llm_model(this, &model);
                cx.notify();
            }));
        if selected {
            row = row.bg(Token::AccentSoft.color(m));
        }
        row
    };
    if query.is_empty() && page.state.translation_models.is_empty() {
        scroller = scroller.child(
            view()
                .test_id("tran-llm-model-empty")
                .p(px(8.0))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(m))
                .child(text(st(page.locale, "settings.tranLlmModelEmpty"))),
        );
    }
    if !query.is_empty()
        && !page
            .state
            .translation_models
            .iter()
            .any(|model| model.eq_ignore_ascii_case(&query))
    {
        scroller = scroller.child(option(&query));
    }
    for model in page
        .state
        .translation_models
        .iter()
        .filter(|model| model.to_lowercase().contains(&lower))
    {
        scroller = scroller.child(option(model));
    }
    let menu = view()
        .test_id("tran-llm-model-menu")
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(8.0))
        .rounded(px(8.0))
        .map(|el| crate::material::Surface::Floating.style(el, m))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    view()
                        .flex_1()
                        .h(px(30.0))
                        .px(px(6.0))
                        .rounded(px(7.0))
                        .bg(Token::Well.color(m))
                        .test_id("tran-llm-model-search")
                        .child(
                            crate::chrome::field::field(
                                cx,
                                "tran-llm-filter",
                                &page.state.translation_model_query,
                                i18n::t(page.locale, "settings.tranLlmModelSearch").to_string(),
                                |page, text, _cx| {
                                    page.state.translation_model_query = text;
                                    if let Some(handle) = page.model_scroll {
                                        handle.scroll_to(point(px(0.0), px(0.0)), false);
                                    }
                                },
                            )
                            .clearable()
                            .on_submit(|page, _cx| {
                                let name = page.state.translation_model_query.trim().to_string();
                                if !name.is_empty() {
                                    actions::pick_llm_model(page, &name);
                                }
                            }),
                        ),
                )
                .child(
                    view()
                        .test_id("tran-llm-model-total")
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(m))
                        .child(text(i18n::tf(
                            page.locale,
                            "settings.tranLlmModelTotal",
                            &[("count", &page.state.translation_models.len().to_string())],
                        ))),
                )
                .child(
                    controls::option_button(
                        "tran-llm-model-menu-confirm",
                        i18n::t(page.locale, "common.done"),
                        false,
                        m,
                    )
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        actions::toggle_llm_model_menu(page);
                        cx.notify();
                    })),
                ),
        )
        .child(scroller);
    menu.into_element()
}
