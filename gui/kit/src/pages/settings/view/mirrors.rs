//! GitHub 加速源按生效顺序展示。点击设为首选，测速不改变顺序。
use super::*;
use crate::pages::settings::{
    actions,
    gh_mirror_state::{self as mirror, GhMirrorEntry},
    parts::StatusTone,
};

impl SettingsPage {
    pub(super) fn mirror_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let m = self.mode;
        let mut root = self.network_toggle(true, cx).id("gh-mirror-section");
        if self.state.mirror_expanded {
            let config = &self.state.mirror_config;
            let order = mirror_order(config, &self.state.mirror_presets);
            let selected = mirror::selected_id(&order);
            let entries = mirror_entries(self.locale, config, &self.state.mirror_presets, &order);
            let mut body = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(18.))
                .pt(px(14.))
                .pb(px(16.))
                .rounded_bl(px(15.))
                .rounded_br(px(15.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(m))
                .bg(Token::Well.color(m))
                .when(!config.enabled, |s| s.opacity(0.8))
                .child(
                    div()
                        .id("gh-notice")
                        .mb(px(2.))
                        .flex()
                        .gap(px(8.))
                        .px(px(12.))
                        .py(px(10.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Token::InfoBorder.color(m))
                        .bg(Token::InfoBg.color(m))
                        .child(div().pt(px(2.)).child(crate::icons::icon(
                            "info",
                            14.,
                            Token::Info.color(m),
                        )))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(px(11.))
                                .line_height(px(18.))
                                .child(st(self.locale, "settings.githubMirrorNotice")),
                        )
                        .test_support(),
                );
            for (index, entry) in entries.iter().enumerate() {
                body = body.child(
                    self.reveal_group(
                        div()
                            .id(format!("gh-mirror-row-{}", entry.id))
                            .w_full()
                            .child(self.mirror_row(entry, index, entry.id == selected, cx)),
                    ),
                );
            }
            if let Some(status) = self.state.mirror_status.as_deref() {
                body = body.child(self.network_status("mirror-readout", status));
            }
            root = root.child(body);
        }
        root.test_support()
    }

    fn mirror_row(
        &self,
        entry: &GhMirrorEntry,
        index: usize,
        primary: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = self.mode;
        let mono = gpui_kit::component::Theme::global(cx)
            .mono_font_family
            .clone();
        let id = entry.id.clone();
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w(px(0.))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(15.))
            .child(div().min_w(px(0.)).truncate().child(entry.name.clone()))
            .when(primary, |s| {
                s.child(
                    div()
                        .id("gh-primary")
                        .flex()
                        .items_center()
                        .h(px(22.))
                        .px(px(8.))
                        .rounded_full()
                        .border_1()
                        .border_color(Token::AccentSoftEdge.color(m))
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::AccentFg.color(m))
                        .bg(Token::AccentSoft.color(m))
                        .child(st(self.locale, "settings.mirrorPriorityPrimary"))
                        .test_support(),
                )
            });
        let mut content = div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .flex_1()
            .gap(px(3.))
            .child(head);
        if entry.custom && primary {
            content = content.child(
                div()
                    .id("gh-custom-url")
                    .mt(px(3.))
                    .h(px(36.))
                    .font_family(mono.clone())
                    .flex()
                    .items_center()
                    .px(px(10.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .bg(Token::Input.color(m))
                    .child(
                        self.editor(
                            "gh-custom-url",
                            &self.state.mirror_custom_url,
                            "https://",
                            cx,
                        )
                        .code_size(12.),
                    )
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .test_support(),
            );
        } else if !entry.url.is_empty() {
            content = content.child(
                div()
                    .id(format!("gh-url-{id}"))
                    .min_w(px(0.))
                    .truncate()
                    .font_family(mono.clone())
                    .text_size(px(11.))
                    .line_height(px(13.))
                    .text_color(Token::FgMuted.color(m))
                    .child(entry.url.clone())
                    .test_support(),
            );
        }
        let row = crate::toolbar::keyboard_target(div().id(format!("gh-entry-{id}")), m)
            .aria_toggled(primary.into())
            .role(Role::RadioButton)
            .aria_label(entry.name.clone())
            .aria_selected(primary)
            .aria_description(st(self.locale, "settings.mirrorReorderHint"))
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(10.))
            .rounded(px(10.))
            .border_1()
            .border_color(
                if primary {
                    Token::AccentSoftEdge
                } else {
                    Token::BorderSoft
                }
                .color(m),
            )
            .bg(if primary {
                Token::CardActive
            } else {
                Token::Card
            }
            .color(m))
            .when(!primary, |row| {
                row.hover(move |s| s.bg(Token::PanelHover.color(m)))
            });
        let selected_id = id.clone();
        let row = row
            .child(
                div()
                    .size(px(14.))
                    .flex_shrink_0()
                    .rounded_full()
                    .border_1()
                    .border_color(Token::FgMuted.color(m))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(primary, |s| {
                        s.bg(Token::Accent.color(m))
                            .border_color(Token::Accent.color(m))
                            .child(
                                div()
                                    .size(px(6.))
                                    .rounded_full()
                                    .bg(Token::OnAccent.color(m)),
                            )
                    }),
            )
            .child(
                div()
                    .id(format!("gh-slot-{id}"))
                    .min_w(px(28.))
                    .justify_center()
                    .flex()
                    .items_center()
                    .h(px(22.))
                    .px(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .font_family(mono)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(10.))
                    .border_color(
                        if primary {
                            Token::AccentSoftEdge
                        } else {
                            Token::BorderSoft
                        }
                        .color(m),
                    )
                    .bg(if primary {
                        Token::AccentSoft
                    } else {
                        Token::Well
                    }
                    .color(m))
                    .text_color(
                        if primary {
                            Token::AccentFg
                        } else {
                            Token::FgMuted
                        }
                        .color(m),
                    )
                    .child(format!("#{}", index + 1))
                    .test_support(),
            )
            .child(content)
            .when(!entry.custom || primary, |row| {
                row.child(self.mirror_test(entry, cx))
            })
            .on_click(cx.listener(move |page, _, _, cx| {
                actions::select_mirror_entry(page, &selected_id);
                cx.notify();
            }));
        crate::chrome::reorder::draggable(
            row,
            crate::chrome::reorder::List::Mirrors,
            format!("gh-grip-{id}"),
            (&id, entry.name.clone()),
            m,
            cx,
            |page, from, to, _| {
                let order = mirror_order(&page.state.mirror_config, &page.state.mirror_presets);
                if let (Some(a), Some(b)) = (
                    order.iter().position(|v| v == from),
                    order.iter().position(|v| v == to),
                ) && let Some(next) = mirror::reorder_order(&order, a, b)
                {
                    page.state.mirror_config.order = Some(next);
                    actions::save_mirror_config(page);
                }
            },
        )
    }

    fn mirror_test(&self, entry: &GhMirrorEntry, cx: &Context<Self>) -> AnyElement {
        let m = self.mode;
        let id = entry.id.clone();
        let url = entry.url.clone();
        let custom = entry.custom;
        let result = self.state.mirror_test_results.get(&id);
        let testing = self.state.mirror_testing_id.as_ref() == Some(&id);
        let address = if custom && self.state.edit_field.as_deref() == Some("gh-custom-url") {
            &self.state.edit_draft
        } else {
            &url
        };
        let available = self.state.mirror_testing_id.is_none() && !address.trim().is_empty();
        let (tone, text, icon) = match result {
            _ if testing => (StatusTone::Neutral, "…".into(), Some("loader")),
            Some(Ok(latency)) => (StatusTone::Ok, format!("{latency}ms"), Some("wifi")),
            Some(Err(_)) => (
                StatusTone::Danger,
                st(self.locale, "settings.mirrorTestFail"),
                Some("wifiOff"),
            ),
            None => (
                StatusTone::Neutral,
                st(self.locale, "settings.mirrorTest"),
                None,
            ),
        };
        let (ink, bg, border) = Self::tone_colors(tone);
        let bg = if icon.is_none() { Token::Card } else { bg };
        let label = if matches!(tone, StatusTone::Danger) {
            Token::DangerFg
        } else {
            ink
        };
        div()
            .id(format!("gh-test-{id}"))
            .role(Role::Button)
            .aria_label(format!(
                "{} · {} · {}",
                st(self.locale, "settings.mirrorTest"),
                entry.name,
                text
            ))
            .when(available, |s| crate::toolbar::keyboard_target(s, m))
            .flex()
            .items_center()
            .gap(px(5.))
            .h(px(26.))
            .px(px(10.))
            .rounded_full()
            .flex_shrink_0()
            .border_1()
            .border_color(border.color(m))
            .bg(bg.color(m))
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(label.color(m))
            .when(testing || matches!(result, Some(Ok(_))), |s| {
                s.font_family(
                    gpui_kit::component::Theme::global(cx)
                        .mono_font_family
                        .clone(),
                )
            })
            .when(!available, |s| s.opacity(0.6))
            .when(available, |s| {
                s.cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
            })
            .when_some(icon, |s, name| {
                s.child(if testing {
                    crate::icons::spin(format!("gh-probe-{id}"), name, 12., ink.color(m), cx)
                } else {
                    crate::icons::icon(name, 12., ink.color(m))
                })
            })
            .child(text)
            .on_click(cx.listener(move |page, _, _, cx| {
                cx.stop_propagation();
                if !available {
                    return;
                }
                if custom && page.state.edit_field.as_deref() == Some("gh-custom-url") {
                    actions::commit_text_edit(page);
                }
                let address = if custom {
                    page.state.mirror_custom_url.clone()
                } else {
                    url.clone()
                };
                actions::test_mirror(page, &id, &address, cx);
                cx.notify();
            }))
            .test_support()
            .a11y_disabled(!available)
            .into_any_element()
    }
}
