//! 共享频道工作区：本地频道库、邀请收件箱和订阅详情
//! （Kit 的 `channels_workspace_view.rs`；弹窗在 `modal`，技能行在 `skills`）。

mod modal;
mod skills;
pub(crate) use modal::channels_modal_host;

use nsh_core::prelude::*;

use super::{
    channels_types::{ActiveModal, ChannelListEntry},
    channels_view::{auto_update_label, channels_item_id, inbox_title},
    channels_strings::{ct, ctf},
    view::{MySkillsPage, PageCx},
};
use crate::{
    chrome,
    events::ShellEvent,
    icons,
    theme::Token,
};

fn row() -> View {
    view()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(8.))
        .flex_shrink_0()
}
fn column() -> View {
    view().flex().flex_col().gap(px(8.)).min_w(px(0.))
}
fn hint(mode: crate::theme::ThemeMode) -> View {
    view()
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(Token::FgMuted.color(mode))
}
fn caption(mode: crate::theme::ThemeMode) -> View {
    hint(mode).text_size(px(10.)).line_height(px(12.))
}
fn card(mode: crate::theme::ThemeMode) -> View {
    view()
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
}
fn badge(mode: crate::theme::ThemeMode, label_text: String) -> View {
    view()
        .rounded_full()
        .px(px(8.))
        .py(px(2.))
        .text_size(px(10.))
        .line_height(px(12.))
        .text_color(Token::AccentFg.color(mode))
        .bg(Token::AccentSoft.color(mode))
        .child(text(label_text))
}

#[derive(Clone, Copy)]
enum ChannelStyle {
    Normal,
    Primary,
    Danger,
    Chosen,
}
use ChannelStyle::*;

struct Controls<'a> {
    page: &'a MySkillsPage,
    cx: &'a PageCx,
    disabled: bool,
    in_modal: bool,
}

impl Controls<'_> {
    fn button(
        &self,
        id: String,
        label: impl Into<String>,
        style: ChannelStyle,
        action: impl Fn(&mut MySkillsPage, &PageCx) + 'static,
    ) -> View {
        let name = match id.as_str() {
            "refresh"
            | "refresh-auth"
            | "resume-pending-btn"
            | "resume-accepted-btn"
            | "check-update-btn" => Some("refresh"),
            "register-btn" => Some("folderGit2"),
            "create-btn" => Some("plus"),
            "github-sign-in" => Some("gitBranch"),
            "export-btn" => Some("packageOpen"),
            "auto-update-toggle" => Some("sliders"),
            "members-btn" => Some("users"),
            "publish-btn" => Some("externalLink"),
            "review-subscribe-btn" => Some("check"),
            "apply-update-btn" => Some("download"),
            _ => None,
        };
        self.button_with_icon(id, label, style, name, action)
    }

    fn button_with_icon(
        &self,
        id: String,
        label: impl Into<String>,
        style: ChannelStyle,
        name: Option<&'static str>,
        action: impl Fn(&mut MySkillsPage, &PageCx) + 'static,
    ) -> View {
        let mode = crate::theme::mode().get();
        let org = id.starts_with("create-org-") || id.starts_with("register-org-");
        let (bg, border, fg, hover) = match style {
            Normal => (Token::Card, Token::Border, Token::Fg, Token::PanelHover),
            Primary => (
                Token::Accent,
                Token::Accent,
                Token::OnAccent,
                Token::AccentHover,
            ),
            Danger => (
                Token::DangerBg,
                Token::DangerBorder,
                Token::Danger,
                Token::PanelHover,
            ),
            Chosen => (
                Token::AccentSoft,
                Token::Accent,
                Token::Fg,
                Token::PanelHover,
            ),
        };
        let label = label.into();
        let label_text = if label.starts_with("ch.") {
            ct(self.page.locale, &label)
        } else {
            label
        };
        let test_id = format!("channels-{id}");
        let height = if org { 26. } else { 30. };
        let pad_x = if self.in_modal && !org { 12. } else { 10. };
        let is_primary = matches!(style, Primary);
        let disabled = self.disabled;
        let mut button = view()
            .test_id(&test_id)
            .label(label_text.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(height))
            .px(px(pad_x))
            .rounded(px(8.));
        if !is_primary {
            button = button.border_1().border_color(border.color(mode));
        }
        button = button
            .bg(bg.color(mode))
            .text_color(fg.color(mode))
            .text_size(px(11.))
            .line_height(px(14.));
        if !org {
            button = button.font_weight(FontWeight::MEDIUM);
        }
        if let Some(name) = name {
            button = button.child(icons::icon(name, 13., fg.color(mode)));
        }
        button = button.child(text(label_text));
        if disabled {
            button = button.opacity(0.55);
        } else {
            button = button
                .cursor_pointer()
                .hover(move |s| s.bg(hover.color(mode)))
                .on_press(self.cx.listener(move |page, cx, _event: &PressEvent| {
                    action(page, cx);
                    cx.notify();
                }));
        }
        button
    }

    fn disabled(&self, disabled: bool) -> Self {
        Self {
            disabled: self.disabled || disabled,
            ..*self
        }
    }

    fn header(&self) -> View {
        let p = self.page;
        let (l, m) = (p.locale, crate::theme::mode().get());
        let login = p
            .state
            .github
            .as_ref()
            .and_then(|gh| gh.login.as_deref())
            .unwrap_or_default();
        let auth = if p.channels_connected {
            ctf(l, "ch.authConnected", &[("login", login)])
        } else {
            ct(l, "ch.offlineBadge")
        };
        let subtitle = if p.channels_connected {
            ct(l, "ch.subtitle")
        } else if p.channels_auth_expired {
            ctf(l, "ch.authExpired", &[("login", login)])
        } else {
            ct(l, "ch.authSignedOut")
        };
        let title = row()
            .child(icons::icon("layers", 16., Token::Violet.color(m)))
            .child(
                view()
                    .test_id("channels-title")
                    .text_size(px(14.))
                    .line_height(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .child(text(crate::i18n::t(l, "emptyState.channelsTitle"))),
            )
            .child(badge(m, auth));
        let mut actions = row().child(self.disabled(p.channels.loading).button(
            "refresh".into(),
            "ch.refreshBtn",
            Normal,
            MySkillsPage::run_channels_refresh,
        ));
        if p.channels_connected {
            actions = actions
                .child(self.button(
                    "create-btn".into(),
                    "ch.createBtn",
                    Primary,
                    MySkillsPage::run_channels_open_create_modal,
                ))
                .child(self.button(
                    "register-btn".into(),
                    "ch.registerBtn",
                    Normal,
                    MySkillsPage::run_channels_open_register_modal,
                ))
                .child(self.button("sign-out".into(), "ch.signOutBtn", Normal, |p, cx| {
                    p.emit_channel_event(ShellEvent::GitHubLogout, cx)
                }));
        } else {
            if p.channels_auth_expired {
                actions = actions.child(self.button(
                    "refresh-auth".into(),
                    "ch.refreshAuthBtn",
                    Normal,
                    |p, cx| p.emit_channel_event(ShellEvent::GitHubRefresh, cx),
                ));
            }
            actions = actions.child(self.button(
                "github-sign-in".into(),
                crate::i18n::t(l, "sharedChannels.signInButton"),
                Primary,
                MySkillsPage::open_github_sign_in,
            ));
        }
        card(m)
            .test_id("channels-topbar")
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap(px(10.))
            .items_center()
            .justify_between()
            .p(px(12.))
            .child(
                column()
                    .gap(px(3.))
                    .flex_1()
                    .min_w(px(220.))
                    .child(title)
                    .child(hint(m).child(text(subtitle))),
            )
            .child(actions)
    }

    fn inbox(&self) -> AnyElement {
        let p = self.page;
        let (l, m) = (p.locale, crate::theme::mode().get());
        let mut inbox = crate::chrome::scroller()
            .test_id("channels-inbox")
            .rounded(px(12.))
            .border_1()
            .border_color(Token::Accent.color(m))
            .bg(Token::AccentSoft.color(m))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .max_h(px(172.))
            .gap(px(8.))
            .p(px(12.))
            .child(
                view()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(15.))
                    .child(text(inbox_title(l, p.channels.inbox.len()))),
            );
        for inv in &p.channels.inbox {
            let id = inv.id;
            let inviter = inv
                .inviter
                .as_ref()
                .map(|v| v.login.as_str())
                .unwrap_or("github");
            let row_id = format!("channels-inbox-row-{id}");
            inbox = inbox.child(
                row()
                    .test_id(&row_id)
                    .p(px(8.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .bg(Token::Card.color(m))
                    .child(
                        column()
                            .gap(px(0.))
                            .flex_1()
                            .child(
                                view()
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(text(format!("{}/{}", inv.owner, inv.repository_name))),
                            )
                            .child(caption(m).child(text(ctf(
                                l,
                                "ch.inboxFrom",
                                &[("inviter", inviter), ("role", &inv.effective_role)],
                            )))),
                    )
                    .child(self.button(
                        format!("inbox-accept-{id}"),
                        "ch.inboxAccept",
                        Primary,
                        move |p, cx| p.run_channels_accept_invitation(id, cx),
                    ))
                    .child(self.button(
                        format!("inbox-decline-{id}"),
                        "ch.inboxDecline",
                        Normal,
                        move |p, cx| p.run_channels_decline_invitation(id, cx),
                    )),
            );
        }
        inbox.into_element()
    }

    fn list(&self, selected: Option<u64>) -> View {
        let p = self.page;
        let (l, m) = (p.locale, crate::theme::mode().get());
        let entries = p.channels.combined_entries(l);
        let pane = card(m)
            .test_id("channels-list-pane")
            .flex()
            .flex_col()
            .min_h(px(0.))
            .flex_shrink_0()
            .w(px(260.))
            .p(px(10.))
            .gap(px(8.))
            .child(
                hint(m)
                    .test_id("channels-list-title")
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(ct(l, "ch.listTitle"))),
            );
        let mut list = crate::chrome::scroller()
            .test_id("channels-list-scroll")
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(6.));
        if entries.is_empty() {
            list = list.child(
                column()
                    .test_id("channels-empty-local")
                    .py(px(16.))
                    .gap(px(6.))
                    .child(
                        view()
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(15.))
                            .child(text(ct(l, "ch.emptyTitle"))),
                    )
                    .child(hint(m).child(text(ct(l, "ch.emptyHint")))),
            );
        }
        for entry in entries {
            let id = entry.repository_id;
            let active = selected == Some(id);
            let item_id = channels_item_id(id);
            let mut tags = row().gap(px(6.));
            if let Some(desc) = entry.descriptor {
                tags = tags.child(caption(m).line_height(px(13.)).child(text(desc.role)));
                if desc.status != "active" {
                    tags = tags.child(
                        caption(m)
                            .text_color(Token::AmberFg.color(m))
                            .child(text(ct(l, "ch.pendingBadge"))),
                    );
                }
            }
            if let Some(sub) = entry.subscription {
                if sub.view.remote_state.status == "revoked" {
                    tags = tags.child(
                        caption(m)
                            .text_color(Token::Danger.color(m))
                            .child(text(ct(l, "ch.revokedBadge"))),
                    );
                }
                if sub.view.read_only {
                    tags = tags.child(
                        caption(m)
                            .text_color(Token::FgMuted.color(m))
                            .child(text(ct(l, "ch.readOnlyBadge"))),
                    );
                }
            }
            let mut item = column()
                .test_id(&item_id)
                .gap(px(4.))
                .rounded(px(10.))
                .p(px(10.))
                .border_1()
                .flex_shrink_0()
                .border_color(
                    if active {
                        Token::SidebarBorder
                    } else {
                        Token::Border
                    }
                    .color(m),
                )
                .bg(if active {
                    Token::PanelActive
                } else {
                    Token::Well
                }
                .color(m))
                .child(
                    view().min_w(px(0.)).child(
                        text(entry.display_name.clone())
                            .truncate()
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
                )
                .child(tags);
            if !active {
                item = item.hover(move |s| s.bg(Token::PanelActive.color(m)));
            }
            item = item.on_press(self.cx.listener(move |p, cx, _event: &PressEvent| {
                p.channels.selected_repo_id = Some(id);
                p.channels.error_message = None;
                cx.notify();
            }));
            list = list.child(item);
        }
        pane.child(list)
    }

    fn detail(&self, entry: Option<&ChannelListEntry>) -> View {
        let p = self.page;
        let (l, m) = (p.locale, crate::theme::mode().get());
        let pane = card(m)
            .test_id("channels-detail-pane")
            .flex()
            .flex_col()
            .min_h(px(0.))
            .min_w(px(0.))
            .flex_1()
            .p(px(14.));
        let Some(entry) = entry else {
            return pane
                .items_center()
                .justify_center()
                .child(
                    hint(m)
                        .test_id("channels-select-hint")
                        .text_size(px(12.))
                        .line_height(px(15.))
                        .child(text(ct(l, "ch.selectHint"))),
                );
        };
        let id = entry.repository_id;
        let mut panel = crate::chrome::scroller()
            .test_id("channels-detail-scroll")
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(12.));
        let sub = entry.subscription.as_ref();
        let readonly = sub.is_some_and(|s| s.view.read_only);
        let revoked = sub.is_some_and(|s| s.view.remote_state.status == "revoked");
        let desc = entry.descriptor.as_ref();
        let status = desc.map(|d| d.status.as_str());
        let role = desc.map(|d| d.role.as_str());
        let release = sub
            .and_then(|s| {
                s.view.target.as_ref().map(|target| {
                    ctf(
                        l,
                        "ch.releaseInfo",
                        &[
                            ("tag", &target.tag_name),
                            ("count", &s.view.selected_skill_ids.len().to_string()),
                        ],
                    )
                })
            })
            .unwrap_or_else(|| ct(l, "ch.notSubscribedHint"));
        let mut header = row().justify_between().child(
            column()
                .gap(px(2.))
                .child(
                    view()
                        .test_id("channels-detail-title")
                        .text_size(px(15.))
                        .line_height(px(19.))
                        .font_weight(FontWeight::BOLD)
                        .child(text(entry.display_name.clone())),
                )
                .child(hint(m).child(text(release))),
        );
        if let Some(sub) = sub.filter(|_| !readonly) {
            let enabled = sub.view.auto_update.enabled;
            header = header.child(
                row()
                    .child(self.button(
                        "auto-update-toggle".into(),
                        format!(
                            "{}: {}",
                            ct(l, "ch.autoUpdateLabel"),
                            auto_update_label(l, enabled)
                        ),
                        Normal,
                        move |p, cx| p.run_channels_auto_update(id, cx),
                    ))
                    .child(
                        self.button("export-btn".into(), "ch.exportBtn", Normal, move |p, _| {
                            p.channels.export_out_dir.clear();
                            p.channels.modal =
                                Some(ActiveModal::ExportMarketplace { repository_id: id });
                        }),
                    ),
            );
        }
        panel = panel.child(header);
        if readonly {
            panel = panel.child(
                hint(m)
                    .test_id("channels-read-only")
                    .flex_shrink_0()
                    .bg(Token::Panel.color(m))
                    .p(px(10.))
                    .rounded(px(8.))
                    .child(text(ct(l, "ch.readOnlyNotice"))),
            );
        }
        if revoked {
            panel = panel.child(
                hint(m)
                    .test_id("channels-revoked-banner")
                    .flex_shrink_0()
                    .border_1()
                    .border_color(Token::DangerBorder.color(m))
                    .bg(Token::DangerBg.color(m))
                    .text_color(Token::Danger.color(m))
                    .p(px(10.))
                    .rounded(px(8.))
                    .child(text(ct(l, "ch.revokedNotice"))),
            );
        }
        if p.channels_connected && !readonly {
            let mut actions = row();
            match status {
                Some("awaiting_app_installation") => {
                    actions = actions.child(self.button(
                        "resume-pending-btn".into(),
                        "ch.resumeChannelBtn",
                        Primary,
                        move |p, cx| p.run_channels_resume_pending(id, cx),
                    ));
                }
                Some("awaiting_invitation_acceptance") => {
                    actions = actions.child(self.button(
                        "resume-accepted-btn".into(),
                        "ch.resumeAcceptedBtn",
                        Primary,
                        move |p, cx| p.run_channels_resume_accepted(id, cx),
                    ));
                }
                Some("active") | None if sub.is_none() => {
                    actions = actions.child(self.button(
                        "review-subscribe-btn".into(),
                        "ch.reviewSubscribeBtn",
                        Primary,
                        move |p, cx| p.run_channels_open_review_modal(id, cx),
                    ));
                }
                _ => {}
            }
            if sub.is_some() && !revoked {
                actions = actions.child(self.button(
                    "check-update-btn".into(),
                    "ch.checkUpdateBtn",
                    Normal,
                    move |p, cx| p.run_channels_check_update(id, cx),
                ));
            }
            if !revoked && sub.is_none_or(|s| s.update_snapshot.is_some()) {
                actions = actions.child(self.button(
                    "apply-update-btn".into(),
                    "ch.applyUpdateBtn",
                    Primary,
                    move |p, cx| p.run_channels_apply_update(id, cx),
                ));
            }
            if status == Some("active") && matches!(role, Some("owner" | "publisher")) {
                actions = actions.child(self.button(
                    "publish-btn".into(),
                    "ch.publishBtn",
                    Normal,
                    move |p, cx| p.run_channels_open_publish_modal(id, cx),
                ));
            }
            if role == Some("owner") {
                actions = actions.child(self.button(
                    "members-btn".into(),
                    "ch.membersBtn",
                    Normal,
                    move |p, cx| p.run_channels_open_members_modal(id, cx),
                ));
            }
            panel = panel.child(actions);
        }
        if sub.is_some() {
            panel = panel.child(self.skills(entry, readonly, revoked));
        }
        pane.child(panel)
    }
}

fn role(page: &MySkillsPage, value: &str) -> String {
    ct(
        page.locale,
        match value {
            "owner" => "ch.roleOwner",
            "publisher" => "ch.rolePublisher",
            _ => "ch.roleSubscriber",
        },
    )
}

pub(crate) fn channels_workspace(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let ui = Controls {
        page,
        cx,
        disabled: page.channels.busy_key.is_some(),
        in_modal: false,
    };
    let selected = page.channels.selected_entry(page.locale);
    let mode = crate::theme::mode().get();
    let mut root = view()
        .test_id("channels-workspace")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .px(px(20.))
        .py(px(16.))
        .gap(px(12.))
        .text_size(px(12.))
        .text_color(Token::Fg.color(mode))
        .overflow_hidden()
        .child(ui.header())
        // 错误条会来去（刷新失败带进来、点叉或点频道行收走）：占自己的区域，不参与这一列里
        // 无键兄弟的对位（[`Cx::transient`]）。直接做兄弟的话，它一出现，下面的双栏就被顶到
        // 别的节点上整块重来，两栏都滚回顶上。空区域不占位，版面和原来一样。
        .child(cx.transient(move |page, _cx| {
            page.channels
                .error_message
                .as_deref()
                .map(|error| chrome::error_alert(mode, "channels-error", error))
        }));
    // 收件箱也来去（读回邀请带进来、接受 / 拒绝后收走），不用包：它是这一列里唯一的滚动容器，
    // 出现 / 消失时认不走谁（双栏是普通视图，它后面也没有别的滚动容器能让对位的游标越过去）。
    // 它自己带滚动位置，塞进每轮重画都重来的区域反而丢。
    if page.channels_connected && !page.channels.inbox.is_empty() {
        root = root.child(ui.inbox());
    }
    root.child(
        view()
            .test_id("channels-main")
            .flex()
            .flex_1()
            .min_h(px(0.))
            .gap(px(14.))
            .min_w(px(0.))
            .overflow_hidden()
            .child(ui.list(selected.as_ref().map(|e| e.repository_id)))
            .child(ui.detail(selected.as_ref())),
    )
    .into_element()
}
