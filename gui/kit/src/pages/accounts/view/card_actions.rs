//! Shared action group for grid, compact and list rows.
use super::*;

#[derive(Clone, Copy)]
enum Action {
    Switch,
    Refresh,
    Delete,
}

impl AccountsPage {
    pub(super) fn card_actions(
        &self,
        account: &AccountView,
        mode: ThemeMode,
        list: bool,
        cx: &Context<Self>,
    ) -> [AnyElement; 3] {
        let active = self.state.serving(account);
        let switchable = can_switch(account);
        let busy = self.state.row_busy(&account.id);
        let refreshing = self.state.refreshing_ids.contains(&account.id);
        let deleting = self.state.deleting_id.as_ref() == Some(&account.id);
        let switch_tip = if active {
            t(self.locale, "accountsPage.current").to_owned()
        } else if switchable {
            t(self.locale, "accountsPage.switch").to_owned()
        } else {
            let name = self
                .state
                .agents
                .iter()
                .find(|a| a.id == account.agent)
                .map(|a| a.display_name.as_str())
                .unwrap_or(&account.agent);
            switch_unsupported_tip(self.locale, name)
        };
        [Action::Switch, Action::Refresh, Action::Delete].map(|action| {
            let (key, icon, label, disabled, spin, color) = match action {
                Action::Switch => (
                    "switch",
                    if active { "checkCircle" } else { "play" },
                    switch_tip.clone(),
                    active || busy || !switchable,
                    false,
                    if active || switchable {
                        Token::Ok
                    } else {
                        Token::FgMuted
                    },
                ),
                Action::Refresh => (
                    "refresh",
                    "refresh",
                    t(self.locale, "common.refresh").to_owned(),
                    busy,
                    refreshing,
                    if refreshing {
                        Token::AccentFg
                    } else {
                        Token::FgMuted
                    },
                ),
                Action::Delete => (
                    "delete",
                    "trash",
                    t(self.locale, "common.delete").to_owned(),
                    busy || deleting,
                    deleting,
                    if deleting {
                        Token::Danger
                    } else {
                        Token::FgMuted
                    },
                ),
            };
            let id = account.id.clone();
            let highlight = matches!(action, Action::Switch) && !disabled;
            let size = if list { 13. } else { 11. };
            let ink = color.color(mode);
            div()
                .id(format!("acct-{key}-{id}"))
                .role(Role::Button)
                .aria_label(label.clone())
                .tooltip(crate::chrome::tip(label.clone()))
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .size(px(if list { 28. } else { 22. }))
                .rounded(px(if list { 8. } else { 6. }))
                .border_1()
                .border_color(if highlight {
                    Token::OkBorder.color(mode)
                } else if list {
                    Token::BorderSoft.color(mode)
                } else {
                    rgba(0xffffff24).into()
                })
                .bg(if highlight {
                    Token::OkBg.color(mode)
                } else if list {
                    Token::Well.color(mode)
                } else {
                    rgba(0x0709108f).into()
                })
                .when(disabled && !spin, |s| s.opacity(0.44))
                .child(if spin {
                    crate::icons::spin(format!("acct-{key}-spin-{id}"), icon, size, ink, cx)
                } else {
                    crate::icons::icon(icon, size, ink)
                })
                .when(matches!(action, Action::Switch) && !switchable, |s| {
                    s.child(
                        div()
                            .id(format!("acct-switch-tip-{id}"))
                            .absolute()
                            .inset_0()
                            .aria_label(label)
                            .test_support(),
                    )
                })
                .when(!disabled, |s| {
                    s.cursor_pointer()
                        .hover(move |s| match action {
                            Action::Switch => s
                                .bg(Token::OkHover.color(mode))
                                .border_color(Token::Ok.color(mode)),
                            Action::Delete => s
                                .bg(Token::DangerBg.color(mode))
                                .border_color(Token::DangerBorder.color(mode)),
                            Action::Refresh => s
                                .bg(if list {
                                    Token::PanelHover.color(mode)
                                } else {
                                    rgba(0xffffff1f).into()
                                })
                                .border_color(Token::Edge.color(mode)),
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            match action {
                                Action::Switch => this.run_activate(&id, cx),
                                Action::Refresh => this.run_refresh(&id, cx),
                                Action::Delete => this.request_remove(&id, window, cx),
                            }
                        }))
                })
                .test_support()
                .into_any_element()
        })
    }
}
