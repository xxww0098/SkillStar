//! 共享频道弹窗：建频道 / 注册仓库、成员、订阅评审、发布、回滚、转本地与导出
//! （Kit 的 `channels_workspace_view/modal.rs`）。
//!
//! 卡片是头钉顶、正文自己滚的那一种（Kit 写 `max_h(relative(0.90))` 的卡）：
//! [`crate::chrome::modal_fit`] 给上限，nsh 的百分比对着外面的包装算，弹窗卡片不写。

use nsh_core::prelude::*;

use super::{
    caption, column, hint, row,
    Controls,
    ChannelStyle::{Chosen, Danger, Normal, Primary},
};
use crate::{
    chrome,
    i18n::t,
    pages::my_skills::channels_modals::{modal_kind, modal_title, sanitize_skill_id},
    pages::my_skills::channels_state::{can_submit_create, selected_review_ids, ChannelsState},
    pages::my_skills::channels_strings::{ct, ctf},
    pages::my_skills::channels_types::ActiveModal,
    pages::my_skills::view::{MySkillsPage, PageCx},
    theme::Token,
};

pub(crate) fn channels_modal_host(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let Some(modal) = &page.channels.modal else {
        return view().into_element();
    };
    let m = crate::theme::mode().get();
    let ui = Controls {
        page,
        cx,
        disabled: page.channels.modal_busy,
        in_modal: true,
    };
    let header = row().child(
        view()
            .test_id("channels-modal-title")
            .flex_1()
            .min_w(px(0.))
            .text_size(px(14.))
            .line_height(px(17.))
            .font_weight(FontWeight::BOLD)
            .child(text(modal_title(page.locale, modal))),
    ).child(
        chrome::detail::close(m, "channels-modal-close")
            .size(px(28.))
            .label(ct(page.locale, "ch.modalClose"))
            .on_press(cx.listener(|p, cx, _event: &PressEvent| p.close_channels_modal(cx))),
    );
    let mut panel = chrome::modal_card(m)
        .test_id("channels-modal-card")
        .flex()
        .flex_col()
        .w(px(520.))
        .gap(px(12.))
        .p(px(18.))
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(Token::Fg.color(m))
        .child(header);
    if let Some(error) = &page.channels.modal_error {
        panel = panel.child(chrome::error_alert(m, "channels-modal-error", error));
    }
    if page.channels.modal_busy && !page.channels.committing {
        panel = panel.child(hint(m).child(text(t(page.locale, "common.loading"))));
    }
    let content = match modal {
        ActiveModal::Create | ActiveModal::Register => {
            ui.setup(matches!(modal, ActiveModal::Register))
        }
        ActiveModal::Members { .. } => ui.members(),
        ActiveModal::Review { .. } => ui.review(),
        ActiveModal::Publish { .. } => ui.publish(),
        ActiveModal::Rollback { skill_id, .. } => ui.rollback(skill_id),
        ActiveModal::ConvertLocal { .. } => ui.convert(),
        ActiveModal::ExportMarketplace { .. } => ui.export(),
    };
    // `flex_shrink(1)`：卡顶到窗口给的上限时正文让位（GPUI 默认 `flex-shrink: 1`，nsh 默认 0），
    // 错误条、加载提示挤进来时卡的下沿不挪。
    let body = crate::chrome::scroller()
        .test_id(&format!("channels-{}-modal", modal_kind(modal)))
        .min_h(px(0.))
        .max_h(px(420.))
        .flex_shrink(1.0)
        .flex()
        .flex_col()
        .child(content.flex_shrink_0());
    let card = chrome::modal_fit(panel.child(body));
    let closer = cx.clone();
    chrome::modal(card, move || {
        closer.with(|page, cx| page.close_channels_modal(cx))
    })
}

impl Controls<'_> {
    fn field(
        &self,
        id: &'static str,
        placeholder: &str,
        access: fn(&mut ChannelsState) -> &mut String,
        value: &str,
    ) -> View {
        let m = crate::theme::mode().get();
        let field = chrome::field::field(
            self.cx,
            format!("channels-{id}-editor"),
            value,
            ct(self.page.locale, placeholder),
            move |p, text, _| {
                if !p.channels.modal_busy {
                    *access(&mut p.channels) = text;
                }
            },
        )
        .compact_code()
        .disabled(self.disabled);
        let frame_id = format!("channels-{id}-input");
        view()
            .test_id(&frame_id)
            .h(px(32.))
            .w_full()
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Input.color(m))
            .text_size(px(11.))
            .child(field)
    }

    fn footer(
        &self,
        kind: &str,
        label: impl Into<String>,
        disabled: bool,
        submit: fn(&mut MySkillsPage, &PageCx),
    ) -> View {
        let cancel = Controls {
            disabled: self.page.channels.committing,
            ..*self
        };
        let action = if matches!(kind, "create" | "invite") {
            "submit"
        } else {
            "confirm"
        };
        row()
            .justify_end()
            .child(cancel.button(
                format!("{kind}-cancel"),
                "ch.modalCancel",
                Normal,
                MySkillsPage::close_channels_modal,
            ))
            .child(self.disabled(disabled).button(
                format!("{kind}-{action}"),
                label,
                Primary,
                submit,
            ))
    }

    fn setup(&self, register: bool) -> View {
        let (l, m, s) = (
            self.page.locale,
            crate::theme::mode().get(),
            &self.page.channels,
        );
        let mut body = column()
            .gap(px(10.))
            .child(hint(m).child(text(ct(l, "ch.orgLabel"))));
        let mut orgs = row().gap(px(6.));
        if s.orgs.is_empty() && !s.modal_busy {
            orgs = orgs.child(hint(m).child(text(ct(l, "ch.noOrgs"))));
        }
        for org in &s.orgs {
            let (id, login) = (org.id, org.login.clone());
            orgs = orgs.child(if register {
                self.button(
                    format!("register-org-{id}"),
                    login.clone(),
                    if s.register_org_id == Some(id) {
                        Chosen
                    } else {
                        Normal
                    },
                    move |p, cx| p.run_channels_select_org(id, cx),
                )
            } else {
                self.button(
                    format!("create-org-{login}"),
                    login.clone(),
                    if s.create_org == login {
                        Chosen
                    } else {
                        Normal
                    },
                    move |p, _| p.channels.create_org = login.clone(),
                )
            });
        }
        body = body.child(orgs);
        if !register {
            return body
                .child(hint(m).child(text(ct(l, "ch.repoNameLabel"))))
                .child(self.field(
                    "create-name",
                    "ch.repoNamePlaceholder",
                    |s| &mut s.create_name,
                    &s.create_name,
                ))
                .child(hint(m).child(text(ct(l, "ch.repoDescLabel"))))
                .child(self.field(
                    "create-desc",
                    "ch.repoDescPlaceholder",
                    |s| &mut s.create_desc,
                    &s.create_desc,
                ))
                .child(self.footer(
                    "create",
                    "ch.createSubmit",
                    !can_submit_create(&s.create_org, &s.create_name),
                    MySkillsPage::run_channels_submit_create,
                ));
        }
        for repo in &s.register_candidates {
            let id = repo.repository_id;
            let cand_id = format!("channels-register-cand-{id}");
            let label = if repo.role.is_empty() {
                format!("{}/{}", repo.owner, repo.name)
            } else {
                format!("{}/{} ({})", repo.owner, repo.name, repo.role)
            };
            body = body.child(
                row()
                    .test_id(&cand_id)
                    .justify_between()
                    .p(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(
                        if s.register_preview
                            .as_ref()
                            .is_some_and(|scan| scan.repository.repository_id == id)
                        {
                            Token::AccentSoftEdge
                        } else {
                            Token::BorderSoft
                        }
                        .color(m),
                    )
                    .bg(Token::Card.color(m))
                    .child(view().flex_1().min_w(px(0.)).child(text(label)))
                    .child(
                        self.disabled(repo.already_registered || s.register_org_id.is_none())
                            .button(
                                format!("register-scan-{id}"),
                                "ch.scanRepoBtn",
                                Normal,
                                move |p, cx| p.run_channels_scan_candidate(id, cx),
                            ),
                    ),
            );
        }
        if let Some(preview) = &s.register_preview {
            body = body.child(
                column()
                    .test_id("channels-register-preview")
                    .tooltip(chrome::tip(format!(
                        "{}/{}",
                        preview.repository.owner, preview.repository.name
                    )))
                    .p(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::Accent.color(m))
                    .bg(Token::AccentSoft.color(m))
                    .child(text(ctf(
                        l,
                        "ch.exposureWarning",
                        &[
                            ("total", &preview.total_files.to_string()),
                            ("skills", &preview.skills.len().to_string()),
                            (
                                "unclassified",
                                &preview.unclassified_files.len().to_string(),
                            ),
                        ],
                    )))
                    .child(self.footer(
                        "register",
                        "ch.confirmRegisterBtn",
                        false,
                        MySkillsPage::run_channels_confirm_registration,
                    )),
            );
        }
        body
    }

    fn review(&self) -> View {
        let (l, m, s) = (
            self.page.locale,
            crate::theme::mode().get(),
            &self.page.channels,
        );
        let Some(review) = &s.review_data else {
            return column();
        };
        let mut body = column()
            .gap(px(10.))
            .child(
                view()
                    .test_id("channels-review-header")
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(ctf(
                        l,
                        "ch.reviewHeader",
                        &[
                            ("tag", &review.target.tag_name),
                            ("title", &review.title),
                            ("publisher", &review.publisher.login),
                        ],
                    ))),
            )
            .child(hint(m).child(text(ct(l, "ch.reviewSkillsHint"))));
        for skill in review.skills.iter().filter(|v| v.status != "removed") {
            let name = skill.id.clone();
            let selected = s.review_selected.get(&name) == Some(&true);
            let skill_id = format!("channels-review-skill-{}", sanitize_skill_id(&name));
            let glyph = if selected { "squareCheck" } else { "square" };
            let tone = if selected {
                Token::AccentFg
            } else {
                Token::FgMuted
            };
            let edge = if selected { Token::Accent } else { Token::Border };
            let mut item = row()
                .test_id(&skill_id)
                .justify_between()
                .rounded(px(8.))
                .p(px(8.))
                .border_1()
                .border_color(edge.color(m))
                .child(text(name.clone()))
                .child(crate::icons::icon(glyph, 15., tone.color(m)));
            if !self.disabled {
                item = item.cursor_pointer().on_press(self.cx.listener(
                    move |p, cx, _event: &PressEvent| {
                        let checked = p.channels.review_selected.entry(name.clone()).or_default();
                        *checked = !*checked;
                        cx.notify();
                    },
                ));
            }
            body = body.child(item);
        }
        let count = selected_review_ids(review, &s.review_selected).len();
        body.child(self.footer(
            "review",
            ctf(l, "ch.confirmSubscribeBtn", &[("count", &count.to_string())]),
            false,
            MySkillsPage::run_channels_confirm_subscribe,
        ))
    }

    fn publish(&self) -> View {
        let (l, m, s) = (
            self.page.locale,
            crate::theme::mode().get(),
            &self.page.channels,
        );
        let Some(preview) = &s.publish_preview_data else {
            return column();
        };
        let mut body = column().gap(px(10.)).child(
            hint(m)
                .test_id("channels-publish-meta")
                .child(text(ctf(
                    l,
                    "ch.publishPreviewMeta",
                    &[
                        ("tag", &preview.tag_name),
                        (
                            "commit",
                            &preview.commit_sha.chars().take(10).collect::<String>(),
                        ),
                    ],
                ))),
        );
        for skill in &preview.skills {
            let skill_id = format!("channels-publish-skill-{}", sanitize_skill_id(&skill.id));
            body = body.child(
                row()
                    .test_id(&skill_id)
                    .justify_between()
                    .py(px(3.))
                    .child(
                        view().min_w(px(0.)).child(text(skill.id.clone()).truncate()),
                    )
                    .child(caption(m).flex_shrink_0().child(text(skill.status.clone()))),
            );
        }
        body.child(hint(m).child(text(ct(l, "ch.releaseTitleLabel"))))
            .child(self.field(
                "publish-title",
                "ch.releaseTitlePlaceholder",
                |s| &mut s.publish_title,
                &s.publish_title,
            ))
            .child(hint(m).child(text(ct(l, "ch.releaseNotesLabel"))))
            .child(self.field(
                "publish-notes",
                "ch.releaseNotesPlaceholder",
                |s| &mut s.publish_notes,
                &s.publish_notes,
            ))
            .child(self.footer(
                "publish",
                "ch.confirmPublishBtn",
                false,
                MySkillsPage::run_channels_confirm_publish,
            ))
    }

    fn members(&self) -> View {
        let (l, m, s) = (
            self.page.locale,
            crate::theme::mode().get(),
            &self.page.channels,
        );
        let mut body = column().gap(px(10.)).child(
            row()
                .gap(px(6.))
                .child(view().flex_1().min_w(px(0.)).child(self.field(
                    "invite-username",
                    "ch.inviteUserPlaceholder",
                    |s| &mut s.invite_username,
                    &s.invite_username,
                )))
                .child(self.button(
                    "invite-role-toggle".into(),
                    super::role(self.page, &s.invite_role),
                    Normal,
                    |p, _| {
                        p.channels.invite_role = if p.channels.invite_role == "publisher" {
                            "subscriber"
                        } else {
                            "publisher"
                        }
                        .into();
                    },
                ))
                .child(self.disabled(s.invite_username.trim().is_empty()).button(
                    "invite-submit".into(),
                    "ch.inviteBtn",
                    Primary,
                    MySkillsPage::run_channels_submit_invite,
                )),
        );
        if let Some(data) = &s.membership_data {
            let mut roster = column().child(
                view()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(ctf(
                        l,
                        "ch.membersHeading",
                        &[("count", &data.members.len().to_string())],
                    ))),
            );
            for member in &data.members {
                let login = member.user.login.clone();
                let mut line = row()
                    .p(px(6.))
                    .rounded(px(6.))
                    .bg(Token::Card.color(m))
                    .justify_between()
                    .child(text(format!("@{login} ({})", member.role)));
                if member.role != "owner" {
                    line = line.child(self.button(
                        format!("revoke-{login}"),
                        "ch.revokeMemberBtn",
                        Danger,
                        move |p, cx| p.run_channels_revoke_member(&login, cx),
                    ));
                }
                roster = roster.child(line);
            }
            roster = roster.child(view().font_weight(FontWeight::SEMIBOLD).child(text(ctf(
                l,
                "ch.invitationsHeading",
                &[("count", &data.invitations.len().to_string())],
            ))));
            for inv in &data.invitations {
                let id = inv.id;
                let name = inv
                    .invitee
                    .as_ref()
                    .map(|user| format!("@{}", user.login))
                    .unwrap_or_else(|| format!("#{id}"));
                let inv_id = format!("channels-invitation-{id}");
                roster = roster.child(
                    row()
                        .p(px(6.))
                        .gap(px(6.))
                        .rounded(px(6.))
                        .bg(Token::Card.color(m))
                        .child(
                            view()
                                .test_id(&inv_id)
                                .flex_1()
                                .min_w(px(0.))
                                .child(text(format!("{name} ({} · {})", inv.role, inv.status))),
                        )
                        .child(self.button(
                            format!("resend-invite-{id}"),
                            "ch.resendInviteBtn",
                            Normal,
                            move |p, cx| p.run_channels_change_invitation(id, true, cx),
                        ))
                        .child(self.button(
                            format!("cancel-invite-{id}"),
                            "ch.cancelInviteBtn",
                            Danger,
                            move |p, cx| p.run_channels_change_invitation(id, false, cx),
                        )),
                );
            }
            body = body.child(roster);
        }
        body
    }

    fn rollback(&self, skill: &str) -> View {
        let (l, m, s) = (
            self.page.locale,
            crate::theme::mode().get(),
            &self.page.channels,
        );
        let mut body = column()
            .gap(px(10.))
            .child(hint(m).child(text(ct(l, "ch.rollbackHint"))));
        for target in &s.rollback_targets {
            let rev = target.target.revision;
            let rev_id = format!("channels-rollback-rev-{rev}");
            let edge = if s.rollback_revision == Some(rev) {
                Token::Accent
            } else {
                Token::Border
            };
            let mut item = row()
                .test_id(&rev_id)
                .justify_between()
                .p(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(edge.color(m))
                .child(text(format!("{} · {}", target.target.tag_name, target.title)))
                .child(caption(m).child(text(target.published_at.clone())));
            if !self.disabled {
                item = item.cursor_pointer().on_press(self.cx.listener(
                    move |p, cx, _event: &PressEvent| {
                        p.channels.rollback_revision = Some(rev);
                        cx.notify();
                    },
                ));
            }
            body = body.child(item);
        }
        let mut choices = row().gap(px(6.));
        for (choice, key) in [
            ("none", "ch.rollbackConflictNone"),
            ("preserve", "ch.conflictPreserve"),
            ("discard", "ch.conflictDiscard"),
        ] {
            choices = choices.child(self.button(
                format!("rollback-div-{choice}"),
                ctf(l, key, &[("name", &format!("{skill}.local"))]),
                if s.rollback_divergence == choice {
                    Primary
                } else {
                    Normal
                },
                move |p, _| p.channels.rollback_divergence = choice.into(),
            ));
        }
        body.child(choices)
            .child(self.footer(
                "rollback",
                "ch.rollbackConfirmBtn",
                s.rollback_revision.is_none(),
                MySkillsPage::run_channels_confirm_rollback,
            ))
    }

    fn convert(&self) -> View {
        let (l, m, s) = (
            self.page.locale,
            crate::theme::mode().get(),
            &self.page.channels,
        );
        column()
            .gap(px(10.))
            .child(hint(m).child(text(ct(l, "ch.convertTargetLabel"))))
            .child(self.field(
                "convert-name",
                "ch.convertTargetLabel",
                |s| &mut s.convert_local_name,
                &s.convert_local_name,
            ))
            .child(self.footer(
                "convert",
                "ch.convertConfirmBtn",
                s.convert_local_name.trim().is_empty(),
                MySkillsPage::run_channels_confirm_convert_local,
            ))
    }

    fn export(&self) -> View {
        let (l, m, s) = (
            self.page.locale,
            crate::theme::mode().get(),
            &self.page.channels,
        );
        column()
            .gap(px(10.))
            .child(hint(m).child(text(ct(l, "ch.exportOutLabel"))))
            .child(
                row()
                    .child(view().flex_1().min_w(px(0.)).child(self.field(
                        "export-dir",
                        "ch.exportOutPlaceholder",
                        |s| &mut s.export_out_dir,
                        &s.export_out_dir,
                    )))
                    .child(
                        self.button("export-browse".into(), "ch.exportBrowseBtn", Normal, |p, cx| {
                            let epoch = p.channels.modal_epoch;
                            chrome::picker::pick(cx, true, move |page, path, _| {
                                if page.channels.modal_epoch == epoch {
                                    page.channels.export_out_dir = path;
                                }
                            });
                        }),
                    ),
            )
            .child(self.footer(
                "export",
                "ch.exportConfirmBtn",
                s.export_out_dir.trim().is_empty(),
                MySkillsPage::run_channels_confirm_export,
            ))
    }
}
