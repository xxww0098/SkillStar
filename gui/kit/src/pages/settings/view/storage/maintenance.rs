use super::*;
impl SettingsPage {
    pub(super) fn storage_health(
        &self,
        data: &StorageOverviewDto,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (l, m) = (self.locale, self.mode);
        let n = data
            .intake
            .iter()
            .filter(|item| matches!(item.kind.as_str(), "adopt" | "relink"))
            .count();
        let mut summary = stf(
            l,
            "settings.healthSummary",
            &[
                ("count", &data.health_issue_count.to_string()),
                ("repairable", &data.health_repairable.to_string()),
            ],
        );
        if !data.intake.is_empty() {
            summary.push_str(" · ");
            summary.push_str(&stf(
                l,
                "settings.intakeSummary",
                &[
                    ("actionable", &n.to_string()),
                    ("reported", &(data.intake.len() - n).to_string()),
                ],
            ));
        }
        let title = row()
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(st(l, "settings.skillHealth")),
            )
            .when(data.broken_count > 0., |el| {
                el.child(
                    self.status_pill(
                        StatusTone::Warn,
                        stf(
                            l,
                            "settings.healthBroken",
                            &[("count", &data.broken_count.to_string())],
                        ),
                        None,
                        false,
                        cx,
                    )
                    .id("storage-broken-count")
                    .test_support(),
                )
            });
        let info = column()
            .flex_1()
            .gap(px(3.))
            .child(title)
            .child(
                note(m)
                    .line_height(px(18.))
                    .child(st(l, "settings.repairHint")),
            )
            .child(
                note(m)
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(n > 0 || data.health_issue_count > 0., |s| {
                        s.text_color(Token::Warn.color(m))
                    })
                    .id("storage-health-summary")
                    .aria_label(summary.clone())
                    .child(summary)
                    .test_support(),
            );
        let mut group = card(m)
            .id("storage-health")
            .children(self.setting_anchor("settings.skillHealth"))
            .border_color(Token::WarnBorder.color(m))
            .child(
                self.reveal_group(
                    row()
                        .id("storage-health-heading")
                        .items_start()
                        .flex_wrap()
                        .gap(px(12.))
                        .px(px(18.))
                        .py(px(15.))
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap(px(12.))
                                .flex_1()
                                .min_w(px(220.))
                                .child(self.tool_icon("stethoscope", StatusTone::Warn))
                                .child(info),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .flex_shrink_0()
                                .child(self.operation_button(
                                    "storage-repair-preview",
                                    "settings.repairPreview",
                                    Operation::RepairPreview,
                                    cx,
                                ))
                                .child(self.operation_button(
                                    "storage-repair",
                                    "settings.repairAll",
                                    Operation::Repair,
                                    cx,
                                )),
                        ),
                ),
            );
        if !data.intake.is_empty() {
            let mut lines = column().gap(px(6.));
            for (index, item) in data.intake.iter().take(8).enumerate() {
                let key = match item.kind.as_str() {
                    "adopt" => "settings.intakeAdopt",
                    "relink" => "settings.intakeRelink",
                    "conflict" => "settings.intakeConflict",
                    "excluded" => "settings.intakeExcluded",
                    "foreign" => "settings.intakeForeign",
                    _ => "settings.intakeOccupied",
                };
                lines = lines.child(
                    row()
                        .id(format!("storage-intake-row-{index}"))
                        .flex_wrap()
                        .py(px(2.))
                        .child(crate::chrome::agent_rail::sized_badge(
                            &item.agent_id,
                            &item.agent_id,
                            None,
                            m,
                            22.,
                        ))
                        .child(
                            note(m)
                                .font_weight(FontWeight::MEDIUM)
                                .child(item.agent_id.clone()),
                        )
                        .child(
                            div()
                                .max_w(relative(0.6))
                                .truncate()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .font_family(mono(cx))
                                .id(format!("storage-intake-name-{index}"))
                                .tooltip(crate::chrome::tip(item.skill.clone()))
                                .child(item.skill.clone()),
                        )
                        .child(
                            note(m)
                                .min_w(px(120.))
                                .flex_1()
                                .child(format!("— {}", st(l, key))),
                        )
                        .test_support(),
                );
            }
            let mut body = drawer(m)
                .rounded_bl(px(15.))
                .rounded_br(px(15.))
                .child(
                    note(m)
                        .line_height(px(18.))
                        .child(st(l, "settings.intakeHint")),
                )
                .child(lines);
            if data.intake.len() > 8 {
                body = body.child(note(m).child(stf(
                    l,
                    "settings.intakeMore",
                    &[("count", &(data.intake.len() - 8).to_string())],
                )));
            }
            let buttons = row()
                .gap(px(6.))
                .child(self.operation_button(
                    "storage-intake-preview",
                    "settings.intakePreview",
                    Operation::IntakePreview,
                    cx,
                ))
                .when(n > 0, |el| {
                    el.child(self.operation_button(
                        "storage-intake",
                        "settings.intakeApply",
                        Operation::Intake,
                        cx,
                    ))
                });
            group =
                group.child(body.child(self.reveal_group(buttons.id("storage-intake-actions"))));
        }
        group.test_support().into_any_element()
    }

    pub(super) fn directories(&self, d: &StorageOverviewDto, cx: &Context<Self>) -> Div {
        let (l, m) = (self.locale, self.mode);
        let mut group = self.preference_group("settings.group.storageDirectories");
        let count = |key: &str, n: f64| stf(l, key, &[("count", &n.to_string())]);
        let mut hub = format!(
            "{} · {}",
            fmt_bytes(d.hub_bytes),
            count("settings.storageHubCount", d.hub_count)
        );
        if d.broken_count > 0. {
            hub.push_str(&format!(
                " · ({})",
                count("settings.healthBroken", d.broken_count)
            ));
        }
        let empty = || st(l, "settings.storageEmpty");
        let mut cache = if d.cache_count > 0. {
            format!(
                "{} · {}",
                fmt_bytes(d.cache_bytes),
                count("settings.cacheRepos", d.cache_count)
            )
        } else {
            empty()
        };
        if d.cache_count > 0. && d.cache_unused_count > 0. {
            cache.push_str(&format!(
                " · {} · ({})",
                count("settings.cacheUnused", d.cache_unused_count),
                fmt_bytes(d.cache_unused_bytes)
            ));
        }
        let local = if d.local_count > 0. {
            format!(
                "{} · {}",
                fmt_bytes(d.local_bytes),
                count("settings.storageLocalCount", d.local_count)
            )
        } else {
            empty()
        };
        let history = if d.history_count > 0. {
            count("settings.storageHistoryCount", d.history_count)
        } else {
            empty()
        };
        for (folder, key, glyph, tone, path, desc, target) in [
            (
                "hub",
                "settings.storageHub",
                "database",
                StatusTone::Accent,
                &d.hub_path,
                hub,
                Some(DeleteTarget::Hub),
            ),
            (
                "cache",
                "settings.repoCache",
                "folderGit2",
                StatusTone::Amber,
                &d.cache_path,
                cache,
                Some(DeleteTarget::Cache),
            ),
            (
                "local",
                "settings.storageLocal",
                "folderOpen",
                StatusTone::Cyan,
                &d.local_path,
                local,
                None,
            ),
            (
                "config",
                "settings.storageConfig",
                "sliders",
                StatusTone::Neutral,
                &d.config_path,
                fmt_bytes(d.config_bytes),
                None,
            ),
            (
                "history",
                "settings.storageHistory",
                "fileClock",
                StatusTone::Ok,
                if d.skills_data_path.is_empty() {
                    &d.config_path
                } else {
                    &d.skills_data_path
                },
                history,
                None,
            ),
        ] {
            let source = if matches!(folder, "history" | "config") {
                "settings.storageSourceData"
            } else {
                "settings.storageSourceHub"
            };
            let highlight = match folder {
                "hub" => d.broken_count > 0.,
                "cache" => d.cache_unused_count > 0.,
                "history" => d.history_count > 0.,
                _ => false,
            };
            let label = st(l, key);
            let info = column()
                .flex_1()
                .gap(px(3.))
                .child(
                    row()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(label.clone()),
                        )
                        .child(self.status_pill(
                            StatusTone::Neutral,
                            st(l, source),
                            None,
                            false,
                            cx,
                        )),
                )
                .child(
                    note(m)
                        .id(format!("storage-detail-{folder}"))
                        .font_family(mono(cx))
                        .line_height(px(if folder == "config" { 13.5 } else { 16. }))
                        .truncate()
                        .aria_label(desc.clone())
                        .tooltip(crate::chrome::tip(desc.clone()))
                        .when(highlight, |s| s.text_color(Token::Warn.color(m)))
                        .child(desc)
                        .test_support(),
                );
            let line = row()
                .id(format!("storage-folder-{folder}"))
                .py(px(14.))
                .px(px(18.))
                .gap(px(12.))
                .when(folder != "hub", |s| {
                    s.border_t_1().border_color(Token::BorderSoft.color(m))
                })
                .child(self.tool_icon(glyph, tone))
                .child(info);
            let mut controls = div().flex().items_center().gap(px(6.)).flex_shrink_0();
            if let Some(target) = target {
                let action = st(
                    l,
                    if target == DeleteTarget::Hub {
                        "common.uninstall"
                    } else {
                        "common.delete"
                    },
                );
                let title = format!("{} · {}", action, st(l, key));
                controls = controls.child(
                    div()
                        .id(format!("storage-del-{folder}"))
                        .role(Role::Button)
                        .when(self.state.storage_busy.is_none(), |s| {
                            s.focusable()
                                .tab_stop(true)
                                .focus_visible(move |s| s.bg(Token::AccentSoft.color(m)))
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .aria_label(title.clone())
                        .tooltip(crate::chrome::tip(title.clone()))
                        .hover(move |s| s.bg(Token::PanelHover.color(m)))
                        .child(
                            if self.state.storage_busy.as_deref()
                                == Some(format!("storage-del-{folder}").as_str())
                            {
                                crate::icons::spin(
                                    format!("storage-spin-{folder}"),
                                    "loader",
                                    14.,
                                    Token::Danger.color(m),
                                    cx,
                                )
                            } else {
                                icon("trash", 14., Token::FgMuted.color(m))
                            },
                        )
                        .when(self.state.storage_busy.is_some(), |el| {
                            el.opacity(0.55).cursor_default()
                        })
                        .on_click(cx.listener(move |page, _, window, cx| {
                            if page.state.storage_busy.is_some() {
                                return;
                            }
                            if target == DeleteTarget::Hub {
                                page.preview_uninstall(window, cx);
                                return;
                            }
                            let body = st(l, "settings.confirmForceDelete");
                            crate::dialog::Confirm {
                                title: title.clone(),
                                body,
                                ok: action.clone(),
                            }
                            .open(l, m, window, cx, move |page, cx| {
                                page.request_storage(Operation::DeleteCaches, cx)
                            });
                        }))
                        .test_support()
                        .a11y_disabled(self.state.storage_busy.is_some()),
                );
            }
            let open = crate::toolbar::focus_ring(div().id(format!("storage-open-{folder}")), m)
                .role(Role::Button)
                .flex()
                .items_center()
                .justify_center()
                .size(px(30.))
                .rounded(px(8.))
                .border_1()
                .border_color(Token::BorderSoft.color(m))
                .bg(Token::Well.color(m))
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(Token::PanelHover.color(m))
                        .border_color(Token::Border.color(m))
                })
                .aria_label(format!("{} · {label}", st(l, "settings.backupsOpenFolder")))
                .tooltip(crate::chrome::tip(path.clone()))
                .child(icon("folderOpen", 14., Token::FgMuted.color(m)))
                .on_click(
                    cx.listener(move |page, _, _, _| actions::open_storage_folder(page, folder)),
                )
                .test_support();
            group = group.child(self.reveal_group(line.child(controls.child(open))));
        }
        group
    }

    pub(super) fn backups(&self, cx: &Context<Self>) -> Div {
        let (l, m) = (self.locale, self.mode);
        let entries = &self.state.storage_backups;
        let busy = self.state.storage_busy.is_some();
        let unavailable = self.state.backup_error.is_some();
        let disabled = busy || unavailable;
        let caption = format!(
            "{} · {}",
            entries.len(),
            fmt_bytes(entries.iter().map(|e| e.size_bytes).sum())
        );
        let badge = self
            .status_pill(
                if entries.is_empty() {
                    StatusTone::Neutral
                } else {
                    StatusTone::Accent
                },
                caption.clone(),
                None,
                true,
                cx,
            )
            .id("storage-backups-count")
            .aria_label(caption)
            .test_support();
        let mut header = row()
            .id("storage-backups-header")
            .rounded_tl(px(15.))
            .rounded_tr(px(15.))
            .px(px(18.))
            .py(px(11.))
            .bg(Token::Well.color(m))
            .border_b_1()
            .border_color(Token::BorderSoft.color(m))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(st(l, "settings.backupsTitle")),
            )
            .when(!unavailable || !entries.is_empty(), |el| el.child(badge));
        if !entries.is_empty() {
            header = header.child(
                self.storage_button(
                    "storage-backups-clear",
                    "settings.backupsClearAll",
                    StatusTone::Danger,
                    Some("trash"),
                    disabled,
                    cx,
                )
                .on_click(cx.listener(move |page, _, window, cx| {
                    if disabled || page.state.storage_busy.is_some() {
                        return;
                    }
                    let entries = &page.state.storage_backups;
                    let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
                    let size = fmt_bytes(entries.iter().map(|b| b.size_bytes).sum());
                    crate::dialog::Confirm {
                        title: st(l, "settings.backupsClearConfirmTitle"),
                        body: stf(
                            l,
                            "settings.backupsClearConfirmDesc",
                            &[("count", &ids.len().to_string()), ("size", &size)],
                        ),
                        ok: st(l, "settings.backupsClearConfirmBtn"),
                    }
                    .open(l, m, window, cx, move |page, cx| {
                        page.request_storage(Operation::ClearBackups(ids), cx)
                    });
                }))
                .test_support()
                .a11y_disabled(disabled),
            );
        }
        let mut group = card(m)
            .children(self.setting_anchor("settings.backupsTitle"))
            .child(self.reveal_group(header))
            .child(
                note(m)
                    .px(px(18.))
                    .py(px(10.))
                    .line_height(px(13.))
                    .border_b_1()
                    .border_color(Token::BorderSoft.color(m))
                    .bg(Token::Well.color(m))
                    .child(st(l, "settings.backupsSubtitle")),
            );
        if let Some(error) = &self.state.backup_error {
            let label = stf(l, "settings.backupsReadFailed", &[("error", error)]);
            group = group.child(
                self.reveal_group(
                    row()
                        .id("storage-backups-error")
                        .role(Role::Alert)
                        .aria_label(label.clone())
                        .px(px(18.))
                        .py(px(12.))
                        .child(
                            note(m)
                                .id("storage-backups-error-text")
                                .flex_1()
                                .min_w(px(0.))
                                .line_clamp(3)
                                .text_color(Token::DangerFg.color(m))
                                .tooltip(crate::chrome::tip(label.clone()))
                                .child(label),
                        )
                        .child(
                            self.storage_button(
                                "storage-backups-retry",
                                "common.retry",
                                StatusTone::Neutral,
                                Some("refresh"),
                                busy,
                                cx,
                            )
                            .on_click(cx.listener(|page, _, _, cx| page.retry_backups(cx)))
                            .test_support()
                            .a11y_disabled(busy),
                        ),
                ),
            );
        } else if entries.is_empty() {
            group = group.child(
                note(m)
                    .id("storage-backups-empty")
                    .px(px(18.))
                    .py(px(16.))
                    .child(st(l, "settings.backupsEmpty"))
                    .test_support(),
            );
        }
        for (index, entry) in entries.iter().enumerate() {
            let slug = slug(&entry.id);
            let reveal = entry.id.clone();
            let restore = entry.id.clone();
            let (reason, tone) = match entry.reason {
                BackupReason::Uninstall => ("settings.backupReasonUninstall", StatusTone::Neutral),
                BackupReason::UpdateOverwrite => ("settings.backupReasonUpdate", StatusTone::Info),
                BackupReason::CopyConflict => {
                    ("settings.backupReasonCopyConflict", StatusTone::Warn)
                }
            };
            let mut title = row().gap(px(6.)).flex_wrap().child(
                div()
                    .min_w(px(0.))
                    .max_w(relative(1.))
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .id(format!("backup-name-{slug}"))
                    .tooltip(crate::chrome::tip(entry.skill_name.clone()))
                    .child(entry.skill_name.clone()),
            );
            if let Some(called) = entry
                .called
                .as_deref()
                .filter(|s| !s.is_empty() && *s != entry.skill_name)
            {
                let label = stf(l, "settings.backupFromCalled", &[("called", called)]);
                title = title.child(
                    div()
                        .id(format!("backup-called-{slug}"))
                        .rounded(px(7.))
                        .px(px(7.))
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .border_1()
                        .border_color(Token::InfoBorder.color(m))
                        .bg(Token::InfoBg.color(m))
                        .text_color(Token::Info.color(m))
                        .text_size(px(10.))
                        .max_w(relative(1.))
                        .aria_label(label.clone())
                        .tooltip(crate::chrome::tip(label.clone()))
                        .child(div().min_w(px(0.)).truncate().child(label))
                        .test_support(),
                );
            }
            let label = st(l, reason);
            title = title.child(
                self.status_pill(tone, label.clone(), None, false, cx)
                    .id(format!("backup-reason-{slug}"))
                    .aria_label(label)
                    .test_support(),
            );
            let value = || {
                note(m)
                    .font_family(mono(cx))
                    .text_size(px(10.))
                    .line_height(px(13.))
            };
            let mut meta = row()
                .gap(px(10.))
                .flex_wrap()
                .child(value().child(entry.created_at.clone()))
                .child(value().child(fmt_bytes(entry.size_bytes)));
            if let Some(source) = entry.source.as_ref().filter(|s| !s.is_empty()) {
                meta = meta.child(
                    note(m)
                        .id(format!("backup-source-{slug}"))
                        .text_size(px(10.))
                        .line_height(px(13.))
                        .truncate()
                        .max_w(relative(1.))
                        .tooltip(crate::chrome::tip(source.clone()))
                        .child(source.clone()),
                );
            }
            let controls = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .child(
                    self.storage_button(
                        &format!("backup-reveal-{slug}"),
                        "settings.backupsOpenFolder",
                        StatusTone::Neutral,
                        Some("folderOpen"),
                        false,
                        cx,
                    )
                    .bg(Token::Well.color(m))
                    .border_color(Token::BorderSoft.color(m))
                    .text_color(Token::FgMuted.color(m))
                    .on_click(
                        cx.listener(move |page, _, _, _| actions::reveal_backup(page, &reveal)),
                    )
                    .test_support()
                    .a11y_disabled(false),
                )
                .child(
                    self.storage_button(
                        &format!("backup-restore-{slug}"),
                        "settings.backupsRestore",
                        StatusTone::Neutral,
                        Some("rotateCcw"),
                        disabled,
                        cx,
                    )
                    .on_click(cx.listener(move |page, _, _, cx| {
                        if !disabled {
                            page.request_storage(Operation::Restore(restore.clone()), cx)
                        }
                    }))
                    .test_support()
                    .a11y_disabled(disabled),
                );
            group = group.child(
                self.reveal_group(
                    row()
                        .id(format!("backup-row-{slug}"))
                        .px(px(18.))
                        .py(px(12.))
                        .flex_wrap()
                        .when(index > 0, |el| {
                            el.border_t_1().border_color(Token::BorderSoft.color(m))
                        })
                        .gap(px(10.))
                        .justify_between()
                        .child(column().flex_1().min_w(px(220.)).child(title).child(meta))
                        .child(controls),
                ),
            );
        }
        group
    }
}
