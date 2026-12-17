//! Local channel library, invitation inbox and subscription detail.
use super::{
    channels_modals::{modal_kind, modal_title, sanitize_skill_id},
    channels_strings::{ct, ctf},
    channels_types::{ActiveModal, ChannelListEntry, DivergenceChoice},
    channels_view::{
        auto_update_label, channel_item_state_label, channel_skill_items, channels_item_id,
        inbox_title,
    },
    view::MySkillsPage,
};
use crate::{
    chrome::error_alert as channel_error,
    events::ShellEvent,
    i18n::t,
    icons::icon,
    theme::{ThemeMode, Token},
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};
mod modal;
mod skills;
pub use modal::channels_modal_host;

fn row() -> Div {
    div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(8.))
        .flex_shrink_0()
}
fn column() -> Div {
    div().flex().flex_col().gap(px(8.)).min_w(px(0.))
}
fn hint(mode: ThemeMode) -> Div {
    div()
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(Token::FgMuted.color(mode))
}
fn caption(mode: ThemeMode) -> Div {
    hint(mode).text_size(px(10.)).line_height(px(12.))
}
fn card(mode: ThemeMode) -> Div {
    div()
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
}
fn badge(mode: ThemeMode, text: String) -> Div {
    div()
        .rounded_full()
        .px(px(8.))
        .py(px(2.))
        .text_size(px(10.))
        .line_height(px(12.))
        .text_color(Token::AccentFg.color(mode))
        .bg(Token::AccentSoft.color(mode))
        .child(text)
}

#[derive(Clone, Copy)]
enum ChannelStyle {
    Normal,
    Primary,
    Danger,
    Chosen,
}
use self::ChannelStyle::*;

struct Controls<'a, 'b> {
    page: &'a MySkillsPage,
    cx: &'a Context<'b, MySkillsPage>,
    disabled: bool,
    in_modal: bool,
}

impl Controls<'_, '_> {
    fn button(
        &self,
        id: impl Into<String>,
        label: impl Into<String>,
        style: ChannelStyle,
        action: impl Fn(&mut MySkillsPage, &mut Context<MySkillsPage>) + 'static,
    ) -> AnyElement {
        let id = id.into();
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
        action: impl Fn(&mut MySkillsPage, &mut Context<MySkillsPage>) + 'static,
    ) -> AnyElement {
        let mode = self.page.mode;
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
        let text = if label.starts_with("ch.") {
            ct(self.page.locale, &label)
        } else {
            label
        };
        div()
            .id(format!("channels-{id}"))
            .role(Role::Button)
            .aria_label(text.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(if org { 26. } else { 30. }))
            .px(px(if self.in_modal && !org { 12. } else { 10. }))
            .rounded(px(8.))
            .when(!matches!(style, Primary), |el| {
                el.border_1().border_color(border.color(mode))
            })
            .bg(bg.color(mode))
            .text_color(fg.color(mode))
            .text_size(px(11.))
            .line_height(px(14.))
            .when(!org, |s| s.font_weight(FontWeight::MEDIUM))
            .when_some(name, |el, n| el.child(icon(n, 13., fg.color(mode))))
            .child(text)
            .when(self.disabled, |el| el.opacity(0.55))
            .when(!self.disabled, |el| {
                el.cursor_pointer()
                    .hover(|el| el.bg(hover.color(mode)))
                    .on_click(self.cx.listener(move |page, _, _, cx| {
                        action(page, cx);
                        cx.notify();
                    }))
            })
            .test_support()
            .into_any_element()
    }

    fn disabled(&self, disabled: bool) -> Self {
        Self {
            disabled: self.disabled || disabled,
            ..*self
        }
    }

    fn header(&self) -> AnyElement {
        let p = self.page;
        let (l, m) = (p.locale, p.mode);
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
            .child(icon("layers", 16., Token::Violet.color(m)))
            .child(
                div()
                    .id("channels-title")
                    .text_size(px(14.))
                    .line_height(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .child(t(l, "emptyState.channelsTitle").to_string())
                    .test_support(),
            )
            .child(badge(m, auth));
        let mut actions = row().child(self.disabled(p.channels.loading).button(
            "refresh",
            "ch.refreshBtn",
            Normal,
            MySkillsPage::run_channels_refresh,
        ));
        if p.channels_connected {
            actions = actions
                .child(self.button(
                    "create-btn",
                    "ch.createBtn",
                    Primary,
                    MySkillsPage::run_channels_open_create_modal,
                ))
                .child(self.button(
                    "register-btn",
                    "ch.registerBtn",
                    Normal,
                    MySkillsPage::run_channels_open_register_modal,
                ))
                .child(self.button("sign-out", "ch.signOutBtn", Normal, |p, cx| {
                    p.emit_channel_event(ShellEvent::GitHubLogout, cx)
                }));
        } else {
            if p.channels_auth_expired {
                actions = actions.child(self.button(
                    "refresh-auth",
                    "ch.refreshAuthBtn",
                    Normal,
                    |p, cx| p.emit_channel_event(ShellEvent::GitHubRefresh, cx),
                ));
            }
            actions = actions.child(self.button(
                "github-sign-in",
                t(l, "sharedChannels.signInButton"),
                Primary,
                MySkillsPage::open_github_sign_in,
            ));
        }
        card(m)
            .id("channels-topbar")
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
                    .child(hint(m).child(subtitle)),
            )
            .child(actions)
            .test_support()
            .into_any_element()
    }

    fn inbox(&self) -> AnyElement {
        let p = self.page;
        let (l, m) = (p.locale, p.mode);
        let mut inbox = card(m)
            .id("channels-inbox")
            .bg(Token::AccentSoft.color(m))
            .border_color(Token::Accent.color(m))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .max_h(px(172.))
            .overflow_y_scroll()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(15.))
                    .child(inbox_title(l, p.channels.inbox.len())),
            );
        for inv in &p.channels.inbox {
            let id = inv.id;
            let inviter = inv
                .inviter
                .as_ref()
                .map(|v| v.login.as_str())
                .unwrap_or("github");
            inbox = inbox.child(
                row()
                    .id(format!("channels-inbox-row-{id}"))
                    .p(px(8.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .bg(Token::Card.color(m))
                    .child(
                        column()
                            .gap(px(0.))
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("{}/{}", inv.owner, inv.repository_name)),
                            )
                            .child(caption(m).child(ctf(
                                l,
                                "ch.inboxFrom",
                                &[("inviter", inviter), ("role", &inv.effective_role)],
                            ))),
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
                    ))
                    .test_support(),
            );
        }
        inbox.test_support().into_any_element()
    }

    fn list(&self, selected: Option<u64>) -> AnyElement {
        let p = self.page;
        let (l, m) = (p.locale, p.mode);
        let entries = p.channels.combined_entries(l);
        let pane = card(m)
            .id("channels-list-pane")
            .flex()
            .flex_col()
            .min_h(px(0.))
            .flex_shrink_0()
            .w(px(260.))
            .p(px(10.))
            .gap(px(8.))
            .child(
                hint(m)
                    .id("channels-list-title")
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ct(l, "ch.listTitle"))
                    .test_support(),
            );
        let mut list = column()
            .id("channels-list-scroll")
            .flex_1()
            .min_h(px(0.))
            .gap(px(6.))
            .overflow_y_scroll();
        if entries.is_empty() {
            list = list.child(
                column()
                    .id("channels-empty-local")
                    .py(px(16.))
                    .gap(px(6.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(15.))
                            .child(ct(l, "ch.emptyTitle")),
                    )
                    .child(hint(m).child(ct(l, "ch.emptyHint")))
                    .test_support(),
            );
        }
        for entry in entries {
            let id = entry.repository_id;
            let active = selected == Some(id);
            let mut tags = row().gap(px(6.));
            if let Some(desc) = entry.descriptor {
                tags = tags.child(caption(m).line_height(px(13.)).child(desc.role));
                if desc.status != "active" {
                    tags = tags.child(
                        caption(m)
                            .text_color(Token::AmberFg.color(m))
                            .child(ct(l, "ch.pendingBadge")),
                    )
                }
            }
            if let Some(sub) = entry.subscription {
                if sub.view.remote_state.status == "revoked" {
                    tags = tags.child(
                        caption(m)
                            .text_color(Token::Danger.color(m))
                            .child(ct(l, "ch.revokedBadge")),
                    )
                }
                if sub.view.read_only {
                    tags = tags.child(
                        caption(m)
                            .text_color(Token::FgMuted.color(m))
                            .child(ct(l, "ch.readOnlyBadge")),
                    )
                }
            }
            list = list.child(
                column()
                    .id(channels_item_id(id))
                    .gap(px(4.))
                    .rounded(px(10.))
                    .p(px(10.))
                    .border_1()
                    .flex_shrink_0()
                    .cursor_pointer()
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
                    .when(!active, |el| {
                        el.hover(|el| el.bg(Token::PanelActive.color(m)))
                    })
                    .child(
                        div()
                            .truncate()
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(entry.display_name),
                    )
                    .child(tags)
                    .on_click(self.cx.listener(move |p, _, _, cx| {
                        p.channels.selected_repo_id = Some(id);
                        p.channels.error_message = None;
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        pane.child(list.test_support())
            .test_support()
            .into_any_element()
    }

    fn detail(&self, entry: Option<&ChannelListEntry>) -> AnyElement {
        let p = self.page;
        let (l, m) = (p.locale, p.mode);
        let pane = card(m)
            .id("channels-detail-pane")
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
                        .id("channels-select-hint")
                        .text_size(px(12.))
                        .line_height(px(15.))
                        .child(ct(l, "ch.selectHint"))
                        .test_support(),
                )
                .test_support()
                .into_any_element();
        };
        let id = entry.repository_id;
        let mut panel = column()
            .id("channels-detail-scroll")
            .flex_1()
            .min_h(px(0.))
            .gap(px(12.))
            .overflow_y_scroll();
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
                    div()
                        .id("channels-detail-title")
                        .text_size(px(15.))
                        .line_height(px(19.))
                        .font_weight(FontWeight::BOLD)
                        .child(entry.display_name.clone())
                        .test_support(),
                )
                .child(hint(m).child(release)),
        );
        if let Some(sub) = sub.filter(|_| !readonly) {
            let enabled = sub.view.auto_update.enabled;
            header = header.child(
                row()
                    .child(self.button(
                        "auto-update-toggle",
                        format!(
                            "{}: {}",
                            ct(l, "ch.autoUpdateLabel"),
                            auto_update_label(l, enabled)
                        ),
                        Normal,
                        move |p, cx| p.run_channels_auto_update(id, cx),
                    ))
                    .child(
                        self.button("export-btn", "ch.exportBtn", Normal, move |p, _| {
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
                    .id("channels-read-only")
                    .flex_shrink_0()
                    .bg(Token::Panel.color(m))
                    .p(px(10.))
                    .rounded(px(8.))
                    .child(ct(l, "ch.readOnlyNotice"))
                    .test_support(),
            );
        }
        if revoked {
            panel = panel.child(
                hint(m)
                    .id("channels-revoked-banner")
                    .flex_shrink_0()
                    .border_1()
                    .border_color(Token::DangerBorder.color(m))
                    .bg(Token::DangerBg.color(m))
                    .text_color(Token::Danger.color(m))
                    .p(px(10.))
                    .rounded(px(8.))
                    .child(ct(l, "ch.revokedNotice"))
                    .test_support(),
            );
        }
        if p.channels_connected && !readonly {
            let mut actions = row();
            match status {
                Some("awaiting_app_installation") => {
                    actions = actions.child(self.button(
                        "resume-pending-btn",
                        "ch.resumeChannelBtn",
                        Primary,
                        move |p, cx| p.run_channels_resume_pending(id, cx),
                    ))
                }
                Some("awaiting_invitation_acceptance") => {
                    actions = actions.child(self.button(
                        "resume-accepted-btn",
                        "ch.resumeAcceptedBtn",
                        Primary,
                        move |p, cx| p.run_channels_resume_accepted(id, cx),
                    ))
                }
                Some("active") | None if sub.is_none() => {
                    actions = actions.child(self.button(
                        "review-subscribe-btn",
                        "ch.reviewSubscribeBtn",
                        Primary,
                        move |p, cx| p.run_channels_open_review_modal(id, cx),
                    ))
                }
                _ => {}
            }
            if sub.is_some() && !revoked {
                actions = actions.child(self.button(
                    "check-update-btn",
                    "ch.checkUpdateBtn",
                    Normal,
                    move |p, cx| p.run_channels_check_update(id, cx),
                ));
            }
            if !revoked && sub.is_none_or(|s| s.update_snapshot.is_some()) {
                actions = actions.child(self.button(
                    "apply-update-btn",
                    "ch.applyUpdateBtn",
                    Primary,
                    move |p, cx| p.run_channels_apply_update(id, cx),
                ));
            }
            if status == Some("active") && matches!(role, Some("owner" | "publisher")) {
                actions = actions.child(self.button(
                    "publish-btn",
                    "ch.publishBtn",
                    Normal,
                    move |p, cx| p.run_channels_open_publish_modal(id, cx),
                ));
            }
            if role == Some("owner") {
                actions = actions.child(self.button(
                    "members-btn",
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
        pane.child(panel.test_support())
            .test_support()
            .into_any_element()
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

pub fn channels_workspace(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> AnyElement {
    let ui = Controls {
        page,
        cx,
        disabled: page.channels.busy_key.is_some(),
        in_modal: false,
    };
    let selected = page.channels.selected_entry(page.locale);
    let mut root = column()
        .id("channels-workspace")
        .size_full()
        .min_h(px(0.))
        .px(px(20.))
        .py(px(16.))
        .gap(px(12.))
        .text_size(px(12.))
        .text_color(Token::Fg.color(page.mode))
        .child(ui.header());
    if let Some(error) = &page.channels.error_message {
        root = root.child(channel_error(page.mode, "channels-error", error));
    }
    if page.channels_connected && !page.channels.inbox.is_empty() {
        root = root.child(ui.inbox());
    }
    root.child(
        div()
            .id("channels-main")
            .flex()
            .flex_1()
            .min_h(px(0.))
            .gap(px(14.))
            .child(ui.list(selected.as_ref().map(|e| e.repository_id)))
            .child(ui.detail(selected.as_ref()))
            .test_support(),
    )
    .test_support()
    .into_any_element()
}
