use super::*;
use crate::chrome::detail::{self, Action};

use crate::pages::marketplace::detail_state::SkillDetails;

fn badge(mode: ThemeMode, label: String, fg: Token, bg: Token) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .text_color(fg.color(mode))
        .bg(bg.color(mode))
        .text_size(px(10.))
        .line_height(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

fn audit_tone(result: &str) -> (Token, Token) {
    let result = result.to_ascii_lowercase();
    if ["fail", "error", "high"].iter().any(|s| result.contains(s)) {
        (Token::Danger, Token::DangerBg)
    } else if ["pass", "ok", "safe", "clean"]
        .iter()
        .any(|s| result.contains(s))
    {
        (Token::Ok, Token::OkBg)
    } else {
        (Token::Fg, Token::Well)
    }
}

impl MarketplacePage {
    fn detail_label(&self, key: &str) -> Div {
        div()
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(Token::FgMuted.color(self.mode))
            .child(mt(self.locale, key))
    }

    fn detail_heading(&self, skill: Option<&MarketSkill>, name: String, cx: &Context<Self>) -> Div {
        let m = self.mode;
        let mut header = detail::header(m).child(
            div()
                .id("mk-detail-name")
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .tooltip(crate::chrome::tip(name.clone()))
                .child(name)
                .test_support(),
        );
        if let Some(skill) = skill {
            let rank = skill.rank.filter(|rank| *rank > 0. && *rank <= 100.);
            let hot = skill.category == "hot";
            if rank.is_some() || hot || skill.installed {
                header = header.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(4.))
                        .when_some(rank, |s, r| {
                            s.child(
                                badge(m, format!("#{}", r as i64), Token::Warn, Token::WarnBg)
                                    .id("mk-detail-rank")
                                    .test_support(),
                            )
                        })
                        .when(hot, |s| {
                            s.child(
                                badge(
                                    m,
                                    mt(self.locale, "marketplace.hot"),
                                    Token::Danger,
                                    Token::DangerBg,
                                )
                                .id("mk-detail-hot")
                                .test_support(),
                            )
                        })
                        .when(skill.installed, |s| {
                            s.child(
                                badge(
                                    m,
                                    mt(self.locale, "marketplace.detailInstalled"),
                                    Token::Ok,
                                    Token::OkBg,
                                )
                                .id("mk-detail-installed-chip")
                                .test_support(),
                            )
                        }),
                );
            }
        }
        let close = mt(self.locale, "detailPanel.dismissDrawer");
        header.child(div().flex_1()).child(
            detail::close(m, "close-market-detail-drawer")
                .size(px(crate::toolbar::DETAIL_BAR_CLOSE))
                .aria_label(close.clone())
                .tooltip(crate::chrome::tip(close))
                .on_click(cx.listener(|page, _, _, cx| {
                    page.state.selected = None;
                    if page.repository.is_some() {
                        cx.emit(RepositoryChange::Selection(None));
                    }
                    page.detail.open(None);
                    cx.notify();
                }))
                .test_support(),
        )
    }

    fn description_section(
        &self,
        skill: &MarketSkill,
        description: Option<&str>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let mut title = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(self.detail_label("detailPanel.description"));
        let mut col = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .text_size(px(11.))
            .line_height(px(18.));
        let showing = description.is_some_and(|_| self.detail_translation_showing(&skill.name));
        let lookup = description.and_then(|text| {
            self.bridge
                .as_ref()
                .and_then(|bridge| bridge.translation_lookup(text))
        });
        if let Some(description_text) = description {
            let shown =
                self.translate
                    .description_line(description_text, showing, lookup.as_deref());
            let text_id = if shown != description_text {
                "mk-drawer-translation"
            } else {
                "mk-drawer-original"
            };
            col = col.child(
                div()
                    .id(text_id)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(shown.split('\n').map(|line| {
                        div().child(if line.is_empty() { " " } else { line }.to_owned())
                    }))
                    .test_support(),
            );
        } else if matches!(self.detail.phase, DetailPhase::Ready(_) | DetailPhase::Idle) {
            col = col.child(
                div()
                    .text_color(Token::FgMuted.color(self.mode))
                    .child(mt(self.locale, "detailPanel.noDescription")),
            );
        }
        if let Some(description_text) = description {
            let blocked = self
                .bridge
                .as_ref()
                .is_some_and(|bridge| bridge.descriptions_blocked());
            let needs = self
                .bridge
                .as_ref()
                .is_some_and(|bridge| bridge.needs_translation(description_text));
            let gate = self.translate.button_gate(
                description_text,
                showing,
                needs,
                blocked,
                lookup.as_deref(),
            );
            if gate.visible {
                let name = skill.name.clone();
                let text = description_text.to_string();
                title = title.child(
                    div()
                        .id("mk-detail-translate")
                        .size(px(22.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .text_size(px(10.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .cursor_pointer()
                        .tooltip(crate::chrome::tip(crate::i18n::t(
                            self.locale,
                            if showing {
                                "detailPanel.showOriginal"
                            } else {
                                "detailPanel.translate"
                            },
                        )))
                        .child(crate::icons::translation(
                            "mk-detail-translate-sweep",
                            gate.pending,
                            Token::FgMuted.color(self.mode),
                            Token::Accent.color(self.mode),
                            cx,
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_detail_translate(&name, &text, showing, cx);
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
            if showing
                && let Some(line) = self.translate.failure_line(
                    Some(description_text),
                    blocked,
                    needs,
                    lookup.as_deref(),
                    self.locale,
                )
            {
                col = col.child(
                    div()
                        .id("mk-translation-notice")
                        .text_size(px(11.))
                        .text_color(Token::FgMuted.color(self.mode))
                        .child(line)
                        .test_support(),
                );
            }
            if self.translate.transport_failed.as_deref() == Some(description_text.trim()) {
                let name = skill.name.clone();
                let text = description_text.to_string();
                col = col.child(
                    div()
                        .id("mk-translate-retry")
                        .text_size(px(11.0))
                        .text_color(Token::Fg.color(self.mode))
                        .child(mt(self.locale, "common.retry"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.retry_detail_translate(&name, &text, cx);
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
        }
        match &self.detail.phase {
            DetailPhase::Loading
                if self.bridge.is_none() || self.detail_skeleton == Some(self.detail.epoch) =>
            {
                let mut pulses = div().id("mk-detail-loading").flex().flex_col().gap(px(8.));
                for (index, width) in [220., 180., 140.].into_iter().enumerate() {
                    pulses = pulses.child(
                        div()
                            .id(format!("mk-detail-pulse-{}", index + 1))
                            .w(px(width))
                            .h(px(12.))
                            .rounded(px(4.))
                            .bg(Token::Well.color(self.mode))
                            .when(index > 0, |s| s.opacity(0.5))
                            .test_support(),
                    );
                }
                col = col.child(pulses.test_support());
            }
            DetailPhase::Failed(error) => {
                col = col
                    .child(
                        div()
                            .text_color(Token::Danger.color(self.mode))
                            .child(mt(self.locale, "marketplace.detailFailed")),
                    )
                    .when(!error.trim().is_empty(), |s| {
                        s.child(
                            div()
                                .id("mk-detail-error")
                                .line_clamp(2)
                                .tooltip(crate::chrome::tip(error.clone()))
                                .text_color(Token::FgMuted.color(self.mode))
                                .child(error.clone())
                                .test_support(),
                        )
                    })
                    .child(
                        div()
                            .id("mk-detail-retry")
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .cursor_pointer()
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(Token::Border.color(self.mode))
                            .child(crate::icons::icon(
                                "refresh",
                                12.,
                                Token::FgMuted.color(self.mode),
                            ))
                            .child(mt(self.locale, "common.retry"))
                            .on_click(cx.listener(|page, _, _, cx| {
                                if let Some(epoch) = page.detail.retry()
                                    && let Some(identity) = page.detail.current.clone()
                                {
                                    page.fetch_detail(epoch, identity, true, cx);
                                }
                                cx.notify();
                            }))
                            .test_support(),
                    );
            }
            _ => {}
        }
        div()
            .id("mk-detail-description")
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(title)
            .child(col)
            .test_support()
            .into_any_element()
    }

    fn detail_well(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Well.color(self.mode))
            .text_size(px(11.))
            .line_height(px(14.))
    }

    fn metadata(
        &self,
        skill: &MarketSkill,
        details: Option<&SkillDetails>,
        source: Option<&str>,
    ) -> Option<AnyElement> {
        let git = skill.git_url.trim();
        let installs =
            (skill.stars > 0.).then(|| super::super::types::format_installs(skill.stars));
        let stars = details
            .and_then(|d| d.github_stars)
            .filter(|v| *v > 0.)
            .map(super::super::types::format_installs);
        let author = skill
            .author
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("@{s}"));
        let fields = [
            ("mk-detail-meta-source", "marketplace.detailSource", source),
            (
                "mk-detail-meta-author",
                "detailPanel.author",
                author.as_deref(),
            ),
            (
                "mk-detail-meta-installs",
                "marketplace.detailInstalls",
                installs.as_deref(),
            ),
            (
                "mk-detail-meta-weekly",
                "marketplace.detailWeeklyInstalls",
                details.and_then(|d| d.weekly_installs.as_deref()),
            ),
            (
                "mk-detail-meta-stars",
                "marketplace.detailGithubStars",
                stars.as_deref(),
            ),
            (
                "mk-detail-meta-seen",
                "marketplace.detailFirstSeen",
                details.and_then(|d| d.first_seen.as_deref()),
            ),
            (
                "mk-detail-meta-updated",
                "detailPanel.lastUpdated",
                Some(skill.last_updated.as_str()),
            ),
        ];
        let mut panel = self.detail_well().id("mk-detail-metadata");
        let mut populated = false;
        for (id, key, value) in fields {
            let Some(value) = value.map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            populated = true;
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(self.detail_label(key).flex_shrink_0())
                    .child(
                        div()
                            .id(id)
                            .min_w(px(0.))
                            .truncate()
                            .tooltip(crate::chrome::tip(value.to_owned()))
                            .child(value.to_owned())
                            .test_support(),
                    ),
            );
        }
        if !git.is_empty() {
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.detail_label("detailPanel.gitSource"))
                    .child(
                        div()
                            .id("mk-detail-git")
                            .truncate()
                            .tooltip(crate::chrome::tip(git.to_owned()))
                            .when_some(crate::chrome::source::browser_url(Some(git)), |el, url| {
                                el.cursor_pointer()
                                    .text_color(Token::Accent.color(self.mode))
                                    .underline()
                                    .on_click(move |_, _, cx| cx.open_url(&url))
                            })
                            .child(git.to_owned())
                            .test_support(),
                    ),
            );
        } else if !populated {
            return None;
        }
        Some(panel.test_support().into_any_element())
    }

    fn audits(&self, details: &SkillDetails) -> AnyElement {
        let mut audits = self.detail_well().id("mk-detail-audits").gap(px(6.));
        for audit in &details.security_audits {
            let (fg, bg) = audit_tone(&audit.result);
            audits = audits.child(
                div()
                    .id(format!("mk-detail-audit-{}", audit.name))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(div().min_w(px(0.)).truncate().child(audit.name.clone()))
                    .child(badge(self.mode, audit.result.clone(), fg, bg))
                    .test_support(),
            );
        }
        div()
            .id("mk-detail-audits-section")
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.detail_label("marketplace.detailAudits"))
            .child(audits.test_support())
            .test_support()
            .into_any_element()
    }

    pub(super) fn detail_column(&self, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.state.selected.clone().unwrap_or_default();
        let skill = self.state.skills.iter().find(|s| s.name == selected.name);
        let header = self.detail_heading(skill, selected.name.clone(), cx);
        let mut col = detail::body();
        let mut footer = detail::footer(self.mode);
        if let Some(skill) = skill {
            let description = shown_description(skill, &self.detail.phase);
            let details = match &self.detail.phase {
                DetailPhase::Ready(d) => Some(d),
                _ => None,
            };
            let identity = resolve_identity(
                skill,
                &DetailIdentity {
                    source: selected.source,
                    name: selected.name,
                },
            );
            col = col
                .child(self.description_section(skill, description.as_deref(), cx))
                .children(self.metadata(skill, details, identity.source.as_deref()))
                .when_some(details.filter(|d| !d.security_audits.is_empty()), |s, d| {
                    s.child(self.audits(d))
                });
            if let Some(readme) = shown_readme(&self.detail.phase, description.as_deref()) {
                let title = skill.name.clone();
                col = col.child(
                    detail::action(
                        self.mode,
                        "mk-view-skill-md".into(),
                        "fileText",
                        Action::Normal,
                    )
                    .child(mt(self.locale, "detailPanel.viewSkillMd"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(bus) = &this.bus {
                            bus.update(cx, |_, cx| {
                                cx.emit(ShellEvent::ReadMarketDocument {
                                    title: title.clone(),
                                    markdown: readme.clone(),
                                })
                            });
                        } else {
                            this.skill_md = Some((title.clone(), readme.clone()));
                            cx.notify();
                        }
                    }))
                    .test_support(),
                );
            }
            let name = skill.name.clone();
            let action_skill = skill.clone();
            let label = if skill.installed {
                mt(self.locale, "common.uninstall")
            } else {
                mt(self.locale, "common.install")
            };
            let (glyph, kind) = if skill.installed {
                ("trash", Action::Uninstall)
            } else {
                ("download", Action::Install)
            };
            let (button, color) =
                detail::action_frame(self.mode, format!("mk-detail-install-{name}").into(), kind);
            let glyph = if self.action_busy(&name, cx) {
                crate::icons::spin(format!("mk-detail-spin-{name}"), "loader", 14., color, cx)
            } else {
                crate::icons::icon(glyph, 14., color)
            };
            footer = footer.child(
                button
                    .child(glyph)
                    .child(label)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.request_install(&action_skill, window, cx);
                    }))
                    .test_support(),
            );
            if let Some(source) = identity.source.as_deref().filter(|s| !s.trim().is_empty()) {
                let url = format!("https://skills.sh/{source}/{}", skill.name);
                footer = footer.child(
                    div()
                        .id("mk-detail-source")
                        .cursor_pointer()
                        .on_click(move |_, _, cx| cx.open_url(&url))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .py(px(4.0))
                        .text_size(px(11.0))
                        .text_color(Token::Accent.color(self.mode))
                        .line_height(px(14.))
                        .child(crate::icons::icon(
                            "externalLink",
                            12.,
                            Token::Accent.color(self.mode),
                        ))
                        .child(
                            div()
                                .underline()
                                .child(mt(self.locale, "detailPanel.viewOnSkillsSh")),
                        )
                        .test_support(),
                );
            }
        }
        detail::track()
            .id("mk-detail-column")
            .child(
                detail::sheet(self.mode)
                    .child(header)
                    .child(detail::scroll("mk-detail-scroll").child(col).test_support())
                    .when(skill.is_some(), |el| el.child(footer)),
            )
            .test_support()
            .into_any_element()
    }
}

pub(crate) fn skill_md_overlay<V: 'static>(
    document: &(String, String),
    mode: ThemeMode,
    locale: Locale,
    cx: &Context<V>,
    close: fn(&mut V),
) -> AnyElement {
    let (title, body) = document;
    let dismiss = || {
        cx.listener(move |page, _: &ClickEvent, _, cx| {
            close(page);
            cx.notify();
        })
    };
    let header = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .flex_shrink_0()
        .px(px(16.))
        .pt(px(14.))
        .pb(px(10.))
        .border_b_1()
        .border_color(Token::BorderSoft.color(mode))
        .child(detail::title().child(title.clone()))
        .child(
            detail::close(mode, "mk-skill-md-close")
                .tooltip(crate::chrome::tip(mt(locale, "detailPanel.dismissDrawer")))
                .on_click(dismiss())
                .test_support(),
        );
    let lines = div()
        .id("mk-skill-md-lines")
        .min_h(px(0.))
        .overflow_y_scroll()
        .child(
            div()
                .id("mk-skill-md-body")
                .p(px(16.))
                .child(crate::chrome::markdown::document(
                    "mk-document",
                    body.clone(),
                ))
                .test_support(),
        )
        .test_support();
    let card = div()
        .id("mk-skill-md-card")
        .occlude()
        .flex()
        .flex_col()
        .w(px(560.))
        .max_w(relative(0.92))
        .max_h(relative(0.78))
        .rounded(px(12.))
        .overflow_hidden()
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .text_color(Token::Fg.color(mode))
        .shadow_lg()
        .child(header)
        .child(lines)
        .test_support();
    div()
        .id("mk-skill-md-overlay")
        .absolute()
        .inset_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(mode.veil())
        .child(
            div()
                .id("mk-skill-md-veil")
                .absolute()
                .inset_0()
                .occlude()
                .on_click(dismiss())
                .test_support(),
        )
        .child(card)
        .test_support()
        .into_any_element()
}
