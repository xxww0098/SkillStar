mod maintenance;
use super::*;
use crate::icons::icon;
use crate::pages::settings::parts::{StatusTone, format_bytes as fmt_bytes};
use crate::pages::settings::{
    actions::{self, storage::Operation},
    storage_state::{BackupReason, breakdown_byte_counts, hub_relative, total_storage_bytes},
};

fn row() -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .flex_shrink_0()
}
fn column() -> Div {
    div().flex().flex_col().min_w(px(0.)).gap(px(5.))
}
fn note(mode: ThemeMode) -> Div {
    div()
        .text_color(Token::FgMuted.color(mode))
        .text_size(px(11.))
        .line_height(px(16.))
}

fn card(m: ThemeMode) -> Div {
    column()
        .gap(px(0.))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
}

fn drawer(m: ThemeMode) -> Div {
    column()
        .gap(px(10.))
        .w_full()
        .flex_shrink_0()
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m))
        .px(px(18.))
        .py(px(14.))
}

fn mono(cx: &App) -> SharedString {
    gpui_kit::component::Theme::global(cx)
        .mono_font_family
        .clone()
}

impl SettingsPage {
    pub(super) fn sync_storage_skeleton(&mut self, visible: bool, cx: &mut Context<Self>) {
        if !visible || !self.state.storage_loading || self.state.storage.is_some() {
            self.storage_delay = None;
            self.storage_skeleton = false;
        } else if self.storage_delay.is_none() {
            self.storage_delay = Some(cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(
                        crate::delayed_flag::APPEAR_MS,
                    ))
                    .await;
                // 窗口关闭后不再显示占位。
                view.update(cx, |page, cx| {
                    if page.state.storage_loading && page.state.storage.is_none() {
                        page.storage_skeleton = true;
                        cx.notify();
                    }
                })
                .ok();
            }));
        }
    }

    fn storage_path_toggle(&self, cx: &Context<Self>) -> Div {
        let (l, m) = (self.locale, self.mode);
        let open = self.state.storage_path_structure_open;
        let ink = if open {
            Token::AccentFg
        } else {
            Token::FgMuted
        };
        div()
            .flex()
            .justify_end()
            .w_full()
            .flex_shrink_0()
            .mt(px(if open { 0. } else { -4. }))
            .mb(px(-4.))
            .child(
                crate::toolbar::keyboard_target(div().id("storage-path-toggle"), m)
                    .role(Role::Button)
                    .aria_expanded(open)
                    .aria_label(st(l, "settings.viewPathStructure"))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(30.))
                    .px(px(11.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(
                        if open {
                            Token::AccentSoftEdge
                        } else {
                            Token::Border
                        }
                        .color(m),
                    )
                    .bg(if open { Token::CardActive } else { Token::Card }.color(m))
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink.color(m))
                    .child(st(
                        l,
                        if open {
                            "common.hide"
                        } else {
                            "settings.viewPathStructure"
                        },
                    ))
                    .child(icon(
                        if open { "chevronDown" } else { "chevronRight" },
                        14.,
                        ink.color(m),
                    ))
                    .on_click(cx.listener(|p, _, _, cx| {
                        p.state.storage_path_structure_open = !p.state.storage_path_structure_open;
                        cx.notify();
                    }))
                    .test_support(),
            )
    }

    pub(super) fn storage_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = column()
            .id("settings-storage-section")
            .gap(px(16.))
            .w_full()
            .flex_shrink_0()
            .text_size(px(12.))
            .child(self.storage_path_toggle(cx));
        let (l, m) = (self.locale, self.mode);
        let total = self.state.storage.as_ref().map(total_storage_bytes);
        let mut overview = card(m)
            .id("storage-overview")
            .children(self.setting_anchor("settings.storageTotal"))
            .child(
                row()
                    .px(px(18.))
                    .pt(px(16.))
                    .pb(px(14.))
                    .gap(px(12.))
                    .child(
                        column()
                            .flex_1()
                            .gap(px(4.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(13.))
                                    .line_height(px(16.))
                                    .child(st(l, "settings.storageTotal")),
                            )
                            .when_some(total, |summary, bytes| {
                                let value = fmt_bytes(bytes);
                                summary.child(
                                    div()
                                        .id("storage-total")
                                        .font_family(mono(cx))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(19.))
                                        .line_height(px(23.))
                                        .aria_label(value.clone())
                                        .child(value)
                                        .test_support(),
                                )
                            })
                            .when(total.is_none() && !self.state.storage_loading, |s| {
                                s.child(note(m).child(st(l, "settings.storageNoData")))
                            }),
                    )
                    .child(self.operation_button(
                        "storage-clean",
                        "settings.cleanAllCaches",
                        Operation::Clean,
                        cx,
                    )),
            );
        if self.storage_skeleton {
            let mut bars = column().gap(px(8.)).w_full();
            for (part, width, height, radius) in [
                ("total", 0.36, 14., 6.),
                ("bar", 1., 8., 999.),
                ("meta", 0.62, 10., 5.),
            ] {
                bars = bars.child(
                    div()
                        .id(format!("storage-skel-{part}"))
                        .w(relative(width))
                        .h(px(height))
                        .rounded(px(radius))
                        .when(part != "total", |el| el.opacity(0.5))
                        .bg(Token::Well.color(self.mode))
                        .test_support(),
                );
            }
            let bars = if cx.reduce_motion() {
                bars.into_any_element()
            } else {
                bars.with_animation(
                    "storage-pulse",
                    Animation::new(std::time::Duration::from_secs(2))
                        .repeat()
                        .with_max_fps(20.),
                    |el, phase| el.opacity(0.75 + 0.25 * (std::f32::consts::TAU * phase).cos()),
                )
                .into_any_element()
            };
            overview = overview.child(
                div()
                    .id("storage-skeleton")
                    .w_full()
                    .px(px(18.))
                    .py(px(14.))
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(self.mode))
                    .child(bars)
                    .test_support(),
            );
        }

        let Some(data) = self.state.storage.as_ref() else {
            if !self.state.storage_loading {
                let error = self.state.storage_status.as_deref().unwrap_or_default();
                overview = overview.child(
                    row()
                        .id("storage-overview-error")
                        .role(Role::Alert)
                        .px(px(18.))
                        .pb(px(14.))
                        .aria_label(error.to_owned())
                        .child(
                            note(m)
                                .flex_1()
                                .min_w(px(0.))
                                .text_color(Token::DangerFg.color(m))
                                .child(error.to_owned()),
                        )
                        .child(self.operation_button(
                            "storage-retry",
                            "common.retry",
                            Operation::Load,
                            cx,
                        ))
                        .test_support(),
                );
            }
            return root.child(self.reveal_group(overview)).test_support();
        };
        let bytes = breakdown_byte_counts(data);
        let total = total_storage_bytes(data);
        let mut bar = row()
            .id("storage-breakdown")
            .h(px(8.))
            .rounded_full()
            .gap(px(2.))
            .overflow_hidden()
            .bg(Token::Well.color(m));
        let mut legend = row().flex_wrap().gap(px(14.));
        for (id, key, color, value) in [
            ("hub", "settings.storageHub", Token::Accent, bytes.hub),
            ("cache", "settings.repoCache", Token::Amber, bytes.cache),
            ("local", "settings.storageLocal", Token::Cyan, bytes.local),
            (
                "config",
                "settings.storageConfig",
                Token::Info,
                bytes.config,
            ),
        ] {
            if total > 0. && value > 0. {
                bar = bar.child(
                    div()
                        .id(format!("storage-part-{id}"))
                        .h_full()
                        .flex_basis(px(0.))
                        .flex_grow((100. * value / total) as f32)
                        .min_w(px(3.))
                        .rounded(px(2.))
                        .bg(color.color(m))
                        .test_support(),
                );
            }
            legend = legend.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .flex_shrink_0()
                    .items_center()
                    .child(div().size(px(8.)).rounded_full().bg(color.color(m)))
                    .child(note(m).line_height(px(14.)).child(st(l, key)))
                    .child(
                        div()
                            .font_family(mono(cx))
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(fmt_bytes(value)),
                    ),
            );
        }
        overview = overview.child(
            column()
                .w_full()
                .px(px(18.))
                .pb(px(16.))
                .gap(px(10.))
                .child(bar.test_support())
                .child(legend),
        );
        if self.state.storage_path_structure_open {
            let mut roots = row().items_stretch().gap(px(10.));
            for (name, tag, path, includes) in [
                (
                    "storageRootData",
                    "storageSourceData",
                    &data.data_root_path,
                    vec!["storageConfig", "storageHistory"],
                ),
                (
                    "storageRootHub",
                    "storageSourceHub",
                    &data.hub_root_path,
                    vec!["storageHub", "storageLocal", "repoCache"],
                ),
            ] {
                let caption = includes
                    .into_iter()
                    .map(|s| st(l, &format!("settings.{s}")))
                    .collect::<Vec<_>>()
                    .join(" · ");
                roots = roots.child(
                    column()
                        .flex_1()
                        .rounded(px(10.))
                        .gap(px(4.))
                        .border_1()
                        .border_color(Token::Border.color(m))
                        .bg(Token::Well.color(m))
                        .p(px(12.))
                        .child(
                            row()
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(st(l, &format!("settings.{name}"))),
                                )
                                .child(self.status_pill(
                                    StatusTone::Neutral,
                                    st(l, &format!("settings.{tag}")),
                                    None,
                                    false,
                                    cx,
                                )),
                        )
                        .child(
                            div()
                                .id(format!("storage-path-{tag}"))
                                .font_family(mono(cx))
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .line_clamp(2)
                                .overflow_hidden()
                                .aria_label(path.clone())
                                .tooltip(crate::chrome::tip(path.clone()))
                                .child(path.clone())
                                .test_support(),
                        )
                        .child(note(m).line_height(px(14.)).child(format!(
                            "{}: {caption}",
                            st(l, "settings.storagePathContains")
                        ))),
                );
            }
            let relation = if data.is_hub_under_data {
                stf(
                    l,
                    "settings.storagePathRelationNested",
                    &[(
                        "relative",
                        &hub_relative(&data.data_root_path, &data.hub_root_path),
                    )],
                )
            } else {
                st(l, "settings.storagePathRelationIndependent")
            };
            overview = overview.child(
                drawer(m)
                    .id("storage-path-structure")
                    .when(self.state.storage_status.is_none(), |el| {
                        el.rounded_bl(px(15.)).rounded_br(px(15.))
                    })
                    .child(
                        note(m)
                            .line_height(px(18.))
                            .child(st(l, "settings.storagePathModelHint")),
                    )
                    .child(roots)
                    .child(note(m).line_height(px(14.)).child(relation))
                    .test_support(),
            );
        }
        if let Some(message) = &self.state.storage_status {
            overview = overview.child(
                note(m)
                    .id("storage-status")
                    .role(Role::Status)
                    .aria_label(message.clone())
                    .rounded_bl(px(15.))
                    .rounded_br(px(15.))
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(m))
                    .bg(Token::Well.color(m))
                    .px(px(18.))
                    .py(px(11.))
                    .max_h(px(180.))
                    .overflow_y_scroll()
                    .child(message.clone())
                    .test_support(),
            );
        }
        root = root.child(self.reveal_group(overview));
        if data.broken_count > 0. || data.health_issue_count > 0. || !data.intake.is_empty() {
            root = root.child(self.storage_health(data, cx));
        }
        root.child(self.directories(data, cx))
            .child(self.backups(cx))
            .test_support()
    }

    fn operation_button(
        &self,
        id: &'static str,
        key: &str,
        op: Operation,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (tone, glyph) = match op {
            Operation::Repair | Operation::Intake => (StatusTone::Warn, Some("wrench")),
            Operation::Clean => (StatusTone::Neutral, Some("eraser")),
            _ => (StatusTone::Neutral, None),
        };
        let disabled = self.state.storage_busy.is_some()
            || (self.state.storage.is_none() && !matches!(op, Operation::Load));
        self.storage_button(id, key, tone, glyph, disabled, cx)
            .when(!disabled, |el| {
                el.on_click(cx.listener(move |page, _, _, cx| page.request_storage(op.clone(), cx)))
            })
            .test_support()
            .a11y_disabled(disabled)
            .into_any_element()
    }

    fn storage_button(
        &self,
        id: &str,
        key: &str,
        tone: StatusTone,
        glyph: Option<&str>,
        disabled: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (l, m) = (self.locale, self.mode);
        let active = self.state.storage_busy.as_deref() == Some(id);
        let (ink, bg, edge) = match tone {
            StatusTone::Neutral => (Token::Fg, Token::Card, Token::Border),
            StatusTone::Danger => (Token::DangerFg, Token::DangerBg, Token::DangerBorder),
            other => Self::tone_colors(other),
        };
        div()
            .id(id.to_owned())
            .role(Role::Button)
            .aria_label(st(l, key))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .h(px(30.))
            .px(px(11.))
            .gap(px(6.))
            .rounded(px(9.))
            .cursor_pointer()
            .border_1()
            .border_color(edge.color(m))
            .bg(bg.color(m))
            .text_size(px(11.))
            .text_color(ink.color(m))
            .font_weight(FontWeight::MEDIUM)
            .when(!disabled, |el| {
                crate::toolbar::focus_ring(el, m).hover(move |s| s.bg(Token::PanelHover.color(m)))
            })
            .when(active, |el| {
                el.child(crate::icons::spin(
                    format!("spin-{id}"),
                    "loader",
                    13.,
                    ink.color(m),
                    cx,
                ))
            })
            .when_some(glyph.filter(|_| !active), |el, name| {
                el.child(icon(name, 13., ink.color(m)))
            })
            .child(st(l, key))
            .when(disabled, |el| el.opacity(0.6).cursor_default())
    }
}
