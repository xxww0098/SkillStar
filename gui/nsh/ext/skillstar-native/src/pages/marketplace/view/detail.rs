use super::*;
use crate::chrome::detail::{self, Action};

use crate::pages::marketplace::detail_state::SkillDetails;

fn badge(theme: ThemeMode, label: String, fg: Token, bg: Token) -> Text {
    text(label)
        .flex_shrink_0()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .text_color(fg.color(theme))
        .bg(bg.color(theme))
        .text_size(px(10.))
        .line_height(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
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
    fn detail_label(&self, key: &str) -> Text {
        text(mt(self.locale, key))
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(Token::FgMuted.color(mode()))
    }

    fn detail_heading(&self, skill: Option<&MarketSkill>, name: String, cx: &Cx<Self>) -> AnyElement {
        let theme = mode();
        // 提示条照 Kit 挂在名字自己（不是整条头）：悬停名字才出全名。
        let mut header = detail::header(theme).child(
            text(name.clone())
                .test_id("mk-detail-name")
                .min_w(px(0.))
                .flex_1()
                .truncate()
                .text_size(px(13.))
                .tooltip(crate::chrome::tip(name)),
        );
        if let Some(skill) = skill {
            let rank = skill.rank.filter(|rank| *rank > 0. && *rank <= 100.);
            let hot = skill.category == "hot";
            if rank.is_some() || hot || skill.installed {
                header = header.child(
                    view()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(4.))
                        .when_some(rank, |s, r| {
                            s.child(
                                badge(theme, format!("#{}", r as i64), Token::Warn, Token::WarnBg)
                                    .test_id("mk-detail-rank"),
                            )
                        })
                        .when(hot, |s| {
                            s.child(
                                badge(theme, mt(self.locale, "marketplace.hot"), Token::Danger, Token::DangerBg)
                                    .test_id("mk-detail-hot"),
                            )
                        })
                        .when(skill.installed, |s| {
                            s.child(
                                badge(
                                    theme,
                                    mt(self.locale, "marketplace.detailInstalled"),
                                    Token::Ok,
                                    Token::OkBg,
                                )
                                .test_id("mk-detail-installed-chip"),
                            )
                        }),
                );
            }
        }
        let close_label = mt(self.locale, "detailPanel.dismissDrawer");
        header
            .child(view().flex_1())
            .child(
                detail::close(theme, "close-market-detail-drawer")
                    .size(px(crate::toolbar::DETAIL_BAR_CLOSE))
                    .label(close_label.clone())
                    .tooltip(crate::chrome::tip(close_label))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.state.selected = None;
                        if page.repository.is_some() {
                            page.emit_repository_change(RepositoryChange::Selection(None));
                        }
                        page.detail.open(None);
                        cx.notify();
                    })),
            )
            .into_element()
    }

    fn description_section(
        &self,
        skill: &MarketSkill,
        description: Option<&str>,
        cx: &Cx<Self>,
    ) -> AnyElement {
        let theme = mode();
        let mut title = view()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(self.detail_label("detailPanel.description"));
        let mut col = view()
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
            let shown = self
                .translate
                .description_line(description_text, showing, lookup.as_deref());
            let text_id = if shown != description_text {
                "mk-drawer-translation"
            } else {
                "mk-drawer-original"
            };
            col = col.child(
                view()
                    .test_id(text_id)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(shown.split('\n').map(|line| {
                        view().child(text(if line.is_empty() { " " } else { line }.to_owned()))
                    })),
            );
        } else if matches!(
            self.detail.phase,
            DetailPhase::Ready(_) | DetailPhase::Idle
        ) {
            col = col.child(
                text(mt(self.locale, "detailPanel.noDescription"))
                    .text_color(Token::FgMuted.color(theme)),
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
                    view()
                        .test_id("mk-detail-translate")
                        .size(px(22.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .text_size(px(10.0))
                        .text_color(Token::FgMuted.color(theme))
                        .cursor_pointer()
                        .tooltip(crate::chrome::tip(crate::i18n::t(
                            self.locale,
                            if showing {
                                "detailPanel.showOriginal"
                            } else {
                                "detailPanel.translate"
                            },
                        )))
                        .child({
                            // 在等时图标压暗、带一道每秒扫一次的光带
                            // （`icons::translation`，和阅读器、详情抽屉同一枚）。
                            let icon = crate::icons::translation(
                                &self.translation_sweep,
                                gate.pending,
                                Token::FgMuted.color(theme),
                                Token::Accent.color(theme),
                            );
                            if gate.pending {
                                view().test_id("mk-detail-translate-sweep").child(icon).into_element()
                            } else {
                                icon
                            }
                        })
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            page.toggle_detail_translate(&name, &text, showing, cx);
                            cx.notify();
                        })),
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
                    text(line)
                        .test_id("mk-translation-notice")
                        .text_size(px(11.))
                        .text_color(Token::FgMuted.color(theme)),
                );
            }
            if self.translate.transport_failed.as_deref() == Some(description_text.trim()) {
                let name = skill.name.clone();
                let original = description_text.to_string();
                col = col.child(
                    text(mt(self.locale, "common.retry"))
                        .test_id("mk-translate-retry")
                        .text_size(px(11.0))
                        .text_color(Token::Fg.color(theme))
                        .cursor_pointer()
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            page.retry_detail_translate(&name, &original, cx);
                            cx.notify();
                        })),
                );
            }
        }
        match &self.detail.phase {
            DetailPhase::Loading
                if self.bridge.is_none() || self.detail_skeleton == Some(self.detail.epoch) =>
            {
                let mut pulses = view().test_id("mk-detail-loading").flex().flex_col().gap(px(8.));
                for (index, width) in [220., 180., 140.].into_iter().enumerate() {
                    pulses = pulses.child(
                        view()
                            .test_id(&format!("mk-detail-pulse-{}", index + 1))
                            .w(px(width))
                            .h(px(12.))
                            .rounded(px(4.))
                            .bg(Token::Well.color(theme))
                            .when(index > 0, |s| s.opacity(0.5)),
                    );
                }
                col = col.child(pulses);
            }
            DetailPhase::Failed(error) => {
                col = col
                    .child(
                        text(mt(self.locale, "marketplace.detailFailed"))
                            .text_color(Token::Danger.color(theme)),
                    )
                    .when(!error.trim().is_empty(), |s| {
                        s.child(
                            // 全文靠提示条看（Kit 的这条也带 tooltip）。
                            text(error.clone())
                                .test_id("mk-detail-error")
                                .number_of_lines(2)
                                .tooltip(crate::chrome::tip(error.clone()))
                                .text_color(Token::FgMuted.color(theme)),
                        )
                    })
                    .child(
                        view()
                            .test_id("mk-detail-retry")
                            .role(AccessibilityRole::Button)
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .cursor_pointer()
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(Token::Border.color(theme))
                            .child(crate::icons::icon("refresh", 12., Token::FgMuted.color(theme)))
                            .child(text(mt(self.locale, "common.retry")))
                            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                                if let Some(epoch) = page.detail.retry()
                                    && let Some(identity) = page.detail.current.clone()
                                {
                                    page.fetch_detail(epoch, identity, true, cx);
                                }
                                cx.notify();
                            })),
                    );
            }
            _ => {}
        }
        view()
            .test_id("mk-detail-description")
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(title)
            .child(col)
            .into_element()
    }

    fn detail_well(&self) -> View {
        view()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(Token::Border.color(mode()))
            .bg(Token::Well.color(mode()))
            .text_size(px(11.))
            .line_height(px(14.))
    }

    fn metadata(
        &self,
        skill: &MarketSkill,
        details: Option<&SkillDetails>,
        source: Option<&str>,
    ) -> Option<AnyElement> {
        let theme = mode();
        let git = skill.git_url.trim();
        let installs = (skill.stars > 0.).then(|| crate::pages::marketplace::types::format_installs(skill.stars));
        let stars = details
            .and_then(|d| d.github_stars)
            .filter(|v| *v > 0.)
            .map(crate::pages::marketplace::types::format_installs);
        let author = skill
            .author
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("@{s}"));
        let fields = [
            ("mk-detail-meta-source", "marketplace.detailSource", source),
            ("mk-detail-meta-author", "detailPanel.author", author.as_deref()),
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
        let mut panel = self.detail_well().test_id("mk-detail-metadata");
        let mut populated = false;
        for (id, key, value) in fields {
            let Some(value) = value.map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            populated = true;
            panel = panel.child(
                view()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(self.detail_label(key).flex_shrink_0())
                    .child(
                        // 值贴行右端（Kit 的 justify_between），长了收缩截断；全文靠提示条。
                        text(value.to_owned())
                            .test_id(id)
                            .flex_shrink(1.0)
                            .min_w(px(0.))
                            .truncate()
                            .tooltip(crate::chrome::tip(value.to_owned())),
                    ),
            );
        }
        if !git.is_empty() {
            panel = panel.child(
                view()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.detail_label("detailPanel.gitSource"))
                    .child(
                        text(git.to_owned())
                            .test_id("mk-detail-git")
                            .truncate()
                            .tooltip(crate::chrome::tip(git.to_owned()))
                            .when_some(
                                crate::chrome::source::browser_url(Some(git)),
                                |el, url| {
                                    el.cursor_pointer()
                                        .text_color(Token::Accent.color(theme))
                                        .underline()
                                        .on_press(move |_: &PressEvent| {
                                            drop(open_url(url.clone()))
                                        })
                                },
                            ),
                    ),
            );
        } else if !populated {
            return None;
        }
        Some(panel.into_element())
    }

    fn audits(&self, details: &SkillDetails) -> AnyElement {
        let theme = mode();
        let mut audits = self.detail_well().test_id("mk-detail-audits").gap(px(6.));
        for audit in &details.security_audits {
            let (fg, bg) = audit_tone(&audit.result);
            audits = audits.child(
                view()
                    .test_id(&format!("mk-detail-audit-{}", audit.name))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(text(audit.name.clone()).flex_1().min_w(px(0.)).truncate())
                    .child(badge(theme, audit.result.clone(), fg, bg)),
            );
        }
        view()
            .test_id("mk-detail-audits-section")
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.detail_label("marketplace.detailAudits"))
            .child(audits)
            .into_element()
    }

    pub(super) fn detail_column(&self, cx: &Cx<Self>) -> AnyElement {
        let theme = mode();
        let selected = self.state.selected.clone().unwrap_or_default();
        let skill = self.state.skills.iter().find(|s| s.name == selected.name);
        let header = self.detail_heading(skill, selected.name.clone(), cx);
        let mut col = detail::body();
        let mut footer = detail::footer(theme);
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
                    name: selected.name.clone(),
                },
            );
            col = col
                .child(self.description_section(skill, description.as_deref(), cx))
                .children(self.metadata(skill, details, identity.source.as_deref()))
                .when_some(
                    details.filter(|d| !d.security_audits.is_empty()),
                    |s, d| s.child(self.audits(d)),
                );
            if let Some(readme) = shown_readme(&self.detail.phase, description.as_deref()) {
                let title = skill.name.clone();
                let document = (title, readme);
                col = col.child(
                    detail::action(theme, "mk-view-skill-md", "fileText", Action::Normal)
                        .child(text(mt(self.locale, "detailPanel.viewSkillMd")))
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            page.skill_md = Some(document.clone());
                            cx.notify();
                        })),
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
                detail::action_frame(theme, &format!("mk-detail-install-{name}"), kind);
            let glyph = if self.action_busy(&name) {
                crate::icons::spin(format!("mk-detail-spin-{name}"), "loader", 14., color)
            } else {
                crate::icons::icon(glyph, 14., color)
            };
            footer = footer.child(
                button
                    .child(glyph)
                    .child(text(label))
                    .cursor_pointer()
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.request_install(&action_skill, cx);
                    })),
            );
            if let Some(source) = identity.source.as_deref().filter(|s| !s.trim().is_empty()) {
                let url = format!("https://skills.sh/{source}/{}", skill.name);
                footer = footer.child(
                    view()
                        .test_id("mk-detail-source")
                        .role(AccessibilityRole::Link)
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .py(px(4.0))
                        .text_size(px(11.0))
                        .text_color(Token::Accent.color(theme))
                        .line_height(px(14.))
                        .on_press(move |_: &PressEvent| drop(open_url(url.clone())))
                        .child(crate::icons::icon("externalLink", 12., Token::Accent.color(theme)))
                        .child(
                            text(mt(self.locale, "detailPanel.viewOnSkillsSh")).underline(),
                        ),
                );
            }
        }
        detail::track()
            .test_id("mk-detail-column")
            .child(
                detail::sheet(theme)
                    .child(header)
                    .child(
                        crate::chrome::scroller()
                            .test_id("mk-detail-scroll")
                            .min_h(px(0.))
                            .flex_1()
                            .child(col),
                    )
                    .when(skill.is_some(), |el| el.child(footer)),
            )
            .into_element()
    }
}

/// skill.md 阅读卡：页内弹窗（`chrome::modal`）。
pub(crate) fn skill_md_layer(page: &MarketplacePage, cx: &Cx<MarketplacePage>) -> AnyElement {
    let Some((title, markdown)) = page.skill_md.clone() else {
        return view().into_element();
    };
    let theme = mode();
    let close = cx.callback(|page, cx| {
        page.skill_md = None;
        cx.notify();
    });
    let header = view()
        .flex()
        .items_center()
        .gap(px(8.))
        .flex_shrink_0()
        .px(px(16.))
        .pt(px(14.))
        .pb(px(10.))
        .border_b_1()
        .border_color(Token::BorderSoft.color(theme))
        .child(detail::title().child(text(title).truncate()))
        .child(
            detail::close(theme, "mk-skill-md-close")
                .tooltip(crate::chrome::tip(mt(page.locale, "detailPanel.dismissDrawer")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.skill_md = None;
                    cx.notify();
                })),
        );
    // Kit 的这张卡整卡 `overflow_y_scroll`，上限自己写：宽最多窗口的 92%、高最多 78%（比
    // 通用的 `modal_fit` 95% × 94% 矮，长文读起来上下留白多）。nsh 的百分比对着卡片外那层
    // 包装算，照 `modal_fit` 的写法按窗口给。
    let card = crate::chrome::modal_scroll_card(theme)
        .max_w(move || px(window().width.0 * 0.92))
        .max_h(move || px(window().height.0 * 0.78))
        .test_id("mk-skill-md-card")
        .w(px(560.))
        .text_color(Token::Fg.color(theme))
        .child(
            view()
                .flex()
                .flex_col()
                .child(header)
                .child(
                    view()
                        .test_id("mk-skill-md-body")
                        .p(px(16.))
                        .child(crate::chrome::markdown::document(markdown)),
                ),
        );
    crate::chrome::modal(card, close)
}
