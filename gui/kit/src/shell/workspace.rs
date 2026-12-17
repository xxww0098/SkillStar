use super::*;

impl ShellView {
    /// 单个 keep-alive 页容器：所有页面实体一直挂载，非当前页用 `hidden()`。
    fn page_container(&self, id: PageId) -> AnyElement {
        let selected = self.state.current_page == id;
        let content: AnyElement = match id {
            PageId::MySkills => match &self.my_skills_page {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            },
            PageId::Marketplace => match &self.marketplace_page {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            },
            PageId::PublisherDetail => match &self.publisher_page {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            },
            PageId::Projects => match &self.projects_page {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            },
            PageId::SkillCards => match &self.skill_cards_page {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            },
            PageId::Mcp => match &self.mcp_page {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            },
            PageId::Accounts => match &self.accounts_page {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            },
        };
        let container = div()
            .id(SharedString::from(format!("page-container-{}", id.id())))
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .child(content)
            .test_support();
        if selected {
            container.into_any_element()
        } else {
            container.hidden().into_any_element()
        }
    }

    /// 全部 keep-alive 页容器的栈（当前页可见）。
    fn page_containers(&self) -> AnyElement {
        let mut root = div().flex().flex_col().flex_1().min_h(px(0.)).min_w(px(0.));
        for id in PageId::ALL {
            root = root.child(self.page_container(id));
        }
        root.into_any_element()
    }

    pub(super) fn main_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .m(px(SHELL_GAP))
            .text_color(Token::Fg.color(mode))
            .relative()
            .child(self.page_containers())
            .when(
                !self.state.settings_open && !self.inline_dialog(cx),
                |panel| panel.child(self.workspace_feedback(cx)),
            )
    }

    pub(super) fn agents_changed(&self, cx: &mut Context<Self>) {
        if !self.persist_theme {
            return;
        }
        if let Some(page) = &self.my_skills_page {
            page.update(cx, |page, cx| {
                page.state.profiles = crate::pages::my_skills::real_data::load_profiles();
                if page
                    .state
                    .agent_filter
                    .as_ref()
                    .is_some_and(|id| !page.state.profiles.iter().any(|p| p.id == *id && p.enabled))
                {
                    page.state.agent_filter = None;
                }
                cx.notify();
            });
        }
        if let Some(bus) = &self.bus {
            bus.update(cx, |_, cx| {
                cx.emit(crate::events::ShellEvent::SkillsChanged)
            });
        }
    }

    pub(crate) fn resume_usage(&self, cx: &mut Context<Self>) {
        if (self.state.current_page == PageId::Accounts || self.tray_quota_enabled(cx))
            && let Some(page) = &self.accounts_page
        {
            page.update(cx, |page, cx| page.resume_usage(cx));
        }
    }

    pub(crate) fn tray_quota_enabled(&self, cx: &App) -> bool {
        self.settings_page
            .as_ref()
            .is_some_and(|page| page.read(cx).state.prefs.tray_quota_enabled)
    }

    pub(crate) fn background_run(&self, cx: &App) -> bool {
        self.settings_page
            .as_ref()
            .is_some_and(|page| page.read(cx).state.prefs.background_run)
    }

    pub(super) fn switch_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.mode = mode;
        theme_wiring::apply(cx, mode);
        if let Some(settings) = &self.settings_page {
            settings.update(cx, |page, cx| {
                page.mode = mode;
                page.state.prefs.background_style =
                    if mode.is_light() { "paper" } else { "current" }.into();
                cx.notify();
            });
        }
        if self.persist_theme {
            persist_theme_mode(mode);
        }
        self.sync_pages(cx);
    }

    pub(super) fn sync_pages(&self, cx: &mut Context<Self>) {
        macro_rules! sync {
            ($($field:ident),*) => {$(
                if let Some(page) = &self.$field {
                    page.update(cx, |page, cx| {
                        page.locale = self.locale;
                        page.mode = self.mode;
                        cx.notify();
                    });
                }
            )*}
        }
        sync!(
            notice_band,
            my_skills_page,
            marketplace_page,
            publisher_page,
            skill_cards_page,
            projects_page,
            accounts_page,
            mcp_page
        );
        if let Some(view) = self
            .accounts_page
            .as_ref()
            .and_then(|page| page.read(cx).quota_popover.clone())
        {
            view.update(cx, |view, cx| {
                view.mode = self.mode;
                view.locale = self.locale;
                cx.notify();
            });
        }
    }

    pub(super) fn observe_toolbars(&mut self, cx: &mut Context<Self>) {
        macro_rules! observe {
            ($page:ident,$field:ident) => {
                if let Some(view) = &self.$field {
                    self.subscriptions.push(cx.subscribe(
                        view,
                        |shell, _, bar: &crate::toolbar::BarHeight, cx| {
                            let id = PageId::$page;
                            if shell.bar_heights.insert(id, bar.0) != Some(bar.0)
                                && shell.state.current_page == id
                            {
                                cx.notify();
                            }
                        },
                    ));
                }
            };
        }
        observe!(MySkills, my_skills_page);
        observe!(Accounts, accounts_page);
        observe!(Mcp, mcp_page);
        observe!(SkillCards, skill_cards_page);
        observe!(Projects, projects_page);
        observe!(Marketplace, marketplace_page);
        observe!(PublisherDetail, publisher_page);
    }

    pub(super) fn notice_above_dialog(&self, cx: &App) -> bool {
        self.state.settings_open
            || (self.state.current_page == PageId::MySkills
                && self.my_skills_page.as_ref().is_some_and(|page| {
                    matches!(
                        page.read(cx).channels.modal,
                        Some(crate::pages::my_skills::channels_types::ActiveModal::Members { .. })
                    )
                }))
    }

    pub(super) fn workspace_feedback(&self, cx: &mut Context<Self>) -> Div {
        let height = self
            .bar_heights
            .get(&self.state.current_page)
            .copied()
            .unwrap_or(px(crate::layout::TOOLBAR_H));
        let mut overlay = div()
            .absolute()
            .top(height - px(crate::layout::TOOLBAR_H))
            .left_0()
            .right_0()
            .when(!self.notice_above_dialog(cx), |el| {
                el.children(self.notice_band.clone())
            });
        let mut jobs = Vec::new();
        if let Some(page) = &self.my_skills_page {
            if page.read(cx).import_modal.is_some() && page.read(cx).import_flow.parked {
                jobs.push(page.update(cx, |p, cx| {
                    crate::pages::my_skills::import_modal_sections::parked(p, cx)
                }));
            }
            if page.read(cx).reinstall_slow {
                jobs.push(crate::pages::my_skills::origin_panel_view::reinstall_job(
                    page.read(cx),
                    cx,
                ));
            }
        }
        if let Some(page) = &self.skill_cards_page
            && page.read(cx).has_parked_imports()
        {
            jobs.extend(page.update(cx, |p, cx| p.import_jobs(cx)));
        }
        if let Some(market) = &self.market_jobs {
            jobs.extend(market.read(cx).corner(self.mode, self.locale, cx));
        }
        if let Some(page) = &self.accounts_page
            && page.read(cx).refresh_batch.is_some()
        {
            jobs.extend(page.update(cx, |p, cx| p.refresh_corner(cx)));
        }
        if !jobs.is_empty() {
            overlay = overlay.child(
                div()
                    .id("job-band")
                    .absolute()
                    .right(px(12.))
                    .top(px(crate::layout::TOOLBAR_H + 12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .w(px(320.))
                    .children(jobs)
                    .test_support(),
            );
        }
        overlay
    }

    pub(super) fn document_layer(
        &self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(document) = &self.market_document {
            return Some(crate::pages::marketplace::view::skill_md_overlay(
                document,
                self.mode,
                self.locale,
                cx,
                |shell| shell.market_document = None,
            ));
        }
        if self.state.current_page != PageId::MySkills {
            return None;
        }
        let page = self.my_skills_page.as_ref()?;
        if page.read(cx).publish_open {
            return Some(page.update(cx, |p, cx| {
                crate::pages::my_skills::publish_modal_view::publish_modal_host(p, cx)
                    .into_any_element()
            }));
        }
        page.read(cx).reader_open.as_ref()?;
        Some(page.update(cx, |p, cx| {
            crate::pages::my_skills::reader_host_view::reader_host(p, viewport, cx)
                .into_any_element()
        }))
    }

    pub(super) fn inline_dialog(&self, cx: &App) -> bool {
        if self.market_document.is_some() {
            return true;
        }
        match self.state.current_page {
            PageId::MySkills => self
                .my_skills_page
                .as_ref()
                .is_some_and(|p| p.read(cx).reader_open.is_some() || p.read(cx).publish_open),
            PageId::Mcp => self
                .mcp_page
                .as_ref()
                .is_some_and(|p| p.read(cx).state.modal.is_some()),
            PageId::Accounts => self.accounts_page.as_ref().is_some_and(|p| {
                let page = p.read(cx);
                page.add.is_open() || page.reset_confirm_account.is_some()
            }),
            _ => false,
        }
    }

    pub(super) fn settings_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let close = |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            this.state.settings_open = false;
            cx.notify();
        };
        div()
            .id("settings-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .occlude()
            .child(
                div()
                    .id("settings-veil")
                    .absolute()
                    .inset_0()
                    .bg(self.mode.veil())
                    .on_click(cx.listener(close))
                    .test_support(),
            )
            .child(
                div()
                    .id("settings-dialog")
                    .relative()
                    .size_full()
                    .max_w(px(1024.))
                    .max_h(px(720.))
                    .rounded(px(22.))
                    .border_1()
                    .border_color(Token::Border.color(self.mode))
                    .overflow_hidden()
                    .bg(Token::Panel.color(self.mode))
                    .shadow_lg()
                    .occlude()
                    .children(self.settings_page.clone())
                    .child(
                        div()
                            .id("settings-close")
                            .role(Role::Button)
                            .focusable()
                            .tab_stop(true)
                            .focus_visible(|el| el.border_color(Token::Accent.color(self.mode)))
                            .absolute()
                            .right(px(14.))
                            .top(px(12.))
                            .size(px(32.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(10.))
                            .bg(Token::Card.color(self.mode))
                            .border_1()
                            .border_color(Token::Border.color(self.mode))
                            .cursor_pointer()
                            .hover(|s| s.bg(Token::PanelHover.color(self.mode)))
                            .aria_label(i18n::t(self.locale, "common.close").to_owned())
                            .child(crate::icons::icon(
                                "x",
                                16.,
                                Token::FgMuted.color(self.mode),
                            ))
                            .on_click(cx.listener(close))
                            .test_support(),
                    )
                    .test_support(),
            )
            .test_support()
            .into_any_element()
    }
}

impl ShellView {
    pub(super) fn open_channels(&mut self, cx: &mut Context<Self>) {
        self.state.set_current_page(PageId::MySkills);
        if let Some(page) = &self.my_skills_page {
            page.update(cx, |page, cx| {
                page.state
                    .set_scope(crate::pages::my_skills::filters::MySkillsScope::Channels);
                page.channels_connected =
                    sidebar_github::sidebar_github_is_connected(&self.github_auth);
                if page.channels_bridge.is_some() {
                    page.run_channels_refresh(cx);
                }
                cx.notify();
            });
        }
        cx.notify();
    }

    pub(super) fn shortcuts(cx: &mut Context<Self>) -> Subscription {
        use gpui_kit::component::WindowExt as _;
        let shell = cx.weak_entity();
        cx.intercept_keystrokes(move |event, window, cx| {
            let Some(shell) = shell.upgrade() else { return };
            if window.has_active_dialog(cx) {
                return;
            }
            let key = &event.keystroke.key;
            let mods = event.keystroke.modifiers;
            if key == "/"
                && mods == Modifiers::default()
                && !window.has_focused_input(cx)
                && shell.read(cx).state.settings_open
                && let Some(settings) = shell.read(cx).settings_page.clone()
            {
                settings.update(cx, |page, cx| page.focus_search(cx));
                cx.stop_propagation();
                return;
            }
            let escape = key == "escape" && mods == Modifiers::default();
            if escape
                && shell
                    .read(cx)
                    .notice_band
                    .as_ref()
                    .is_some_and(|band| band.read(cx).contains_focus(window))
            {
                // Let the focused notice handle Escape before the settings or detail layer.
                return;
            }
            if !escape && (!mods.secondary(cx) || mods.alt || mods.control && mods.platform) {
                return;
            }
            if key == "b" && window.has_focused_input(cx) {
                return;
            }
            let handled = shell.update(cx, |this, cx| this.menu_key(key, mods.shift, cx));
            if handled {
                cx.stop_propagation();
            }
        })
    }

    pub(super) fn menu_key(&mut self, key: &str, shift: bool, cx: &mut Context<Self>) -> bool {
        let escape = key == "escape";
        let quota_open = self
            .accounts_page
            .as_ref()
            .is_some_and(|p| p.read(cx).quota_popover_open);
        if quota_open
            && self
                .accounts_page
                .as_ref()
                .is_some_and(|page| page.read(cx).quota_share_active(cx))
        {
            return escape || (key == "u" && shift);
        }
        if escape && quota_open {
            if let Some(panel) = self
                .accounts_page
                .as_ref()
                .and_then(|p| p.read(cx).quota_popover.clone())
                && (panel.read(cx).auto_refresh_open
                    || panel.read(cx).context_menu_account.is_some())
            {
                panel.update(cx, |panel, cx| {
                    panel.auto_refresh_open = false;
                    panel.context_menu_account = None;
                    cx.notify();
                });
            } else {
                self.toggle_quota(cx);
            }
            return true;
        }
        let modal_shortcut = escape
            || matches!(
                key,
                "1" | "2" | "3" | "4" | "5" | "6" | "," | "b" | "l" | "u" | "f"
            );
        if let Some(page) = &self.my_skills_page
            && page.read(cx).github_sign_in_open
        {
            if escape {
                page.update(cx, |page, cx| page.dismiss_github_sign_in(cx));
            }
            return modal_shortcut;
        }
        if let Some(page) = &self.my_skills_page
            && self.state.current_page == PageId::MySkills
            && page.read(cx).channels.modal.is_some()
        {
            if escape {
                page.update(cx, |page, cx| page.close_channels_modal(cx));
            }
            return modal_shortcut;
        }
        if let Some(page) = &self.my_skills_page
            && page.read(cx).import_modal.is_some()
            && !page.read(cx).import_flow.parked
        {
            if escape {
                page.update(cx, |page, cx| page.close_import(cx));
            }
            return modal_shortcut;
        }
        if self.market_document.is_some() {
            if escape {
                self.market_document = None;
                cx.notify();
            }
            return modal_shortcut;
        }
        if self.state.current_page == PageId::MySkills
            && let Some(page) = &self.my_skills_page
            && (page.read(cx).reader_open.is_some() || page.read(cx).publish_open)
        {
            if escape {
                page.update(cx, |p, cx| {
                    if p.publish_open {
                        p.dismiss_publish(cx);
                    } else if p.reader_style.open {
                        p.reader_style.close();
                        cx.notify();
                    } else {
                        p.close_reader(cx);
                    }
                });
            }
            return modal_shortcut;
        }
        if self.state.current_page == PageId::Mcp
            && !self.state.settings_open
            && let Some(page) = &self.mcp_page
            && page.read(cx).state.modal.is_some()
        {
            if escape {
                page.update(cx, |p, cx| {
                    p.dismiss_modal();
                    cx.notify();
                });
            }
            return modal_shortcut;
        }
        if self.state.current_page == PageId::Projects
            && !self.state.settings_open
            && let Some(page) = &self.projects_page
            && page.read(cx).dialog_open()
        {
            if escape {
                page.update(cx, |p, cx| p.dismiss_dialog(cx));
            }
            return modal_shortcut;
        }
        if self.state.current_page == PageId::Accounts
            && !self.state.settings_open
            && let Some(page) = &self.accounts_page
            && (page.read(cx).add.is_open() || page.read(cx).reset_confirm_account.is_some())
        {
            if escape {
                page.update(cx, |page, cx| {
                    if page.add.is_open() {
                        page.close_add_dialog(cx)
                    } else {
                        page.close_reset(cx)
                    }
                });
            }
            return modal_shortcut;
        }
        if !self.state.settings_open
            && let Some(page) = &self.skill_cards_page
            && page
                .read(cx)
                .dialog_open(self.state.current_page == PageId::SkillCards)
        {
            if escape {
                page.update(cx, |p, cx| p.dismiss_dialog(cx));
            }
            return modal_shortcut;
        }
        match (key, shift) {
            ("escape", false) if self.state.settings_open => {
                if let Some(page) = &self.settings_page
                    && (page.read(cx).state.proxy_type_open
                        || page.read(cx).state.translation_model_menu_open)
                {
                    page.update(cx, |page, cx| {
                        page.state.proxy_type_open = false;
                        page.state.translation_model_menu_open = false;
                        cx.notify();
                    });
                } else {
                    self.state.settings_open = false;
                }
            }
            ("escape", false) if self.state.current_page == PageId::Accounts => {
                return self
                    .accounts_page
                    .as_ref()
                    .is_some_and(|page| page.update(cx, |page, cx| page.dismiss_menu(cx)));
            }
            ("escape", false) if self.state.current_page == PageId::Mcp => {
                let Some(page) = &self.mcp_page else {
                    return false;
                };
                if !page.read(cx).state.more_open {
                    return false;
                }
                page.update(cx, |page, cx| {
                    page.state.more_open = false;
                    cx.notify();
                });
            }
            ("escape", false) if self.state.current_page == PageId::SkillCards => {
                let Some(page) = &self.skill_cards_page else {
                    return false;
                };
                if page.read(cx).state().deck_menu_id.is_none() {
                    return false;
                }
                page.update(cx, |page, cx| {
                    page.state_mut().deck_menu_id = None;
                    cx.notify();
                });
            }
            ("escape", false) if self.state.current_page == PageId::MySkills => {
                let Some(page) = &self.my_skills_page else {
                    return false;
                };
                return page.update(cx, |page, cx| {
                    if page.state.link_menu_open {
                        page.state.link_menu_open = false;
                    } else if page.origin_menu_open || page.sort_menu_open {
                        page.origin_menu_open = false;
                        page.sort_menu_open = false;
                    } else if page.state.selected_skill.is_some() {
                        page.state.selected_skill = None;
                    } else {
                        return false;
                    }
                    cx.notify();
                    true
                });
            }
            ("f", false)
                if self.state.current_page == PageId::Marketplace
                    && !self.state.settings_open
                    && !quota_open =>
            {
                if let Some(page) = &self.marketplace_page {
                    page.update(cx, |p, cx| p.focus_search(cx));
                }
            }
            (",", false) => {
                if quota_open {
                    self.toggle_quota(cx);
                }
                self.state.open_settings()
            }
            ("b", false) => self.state.collapsed = !self.state.collapsed,
            ("l", true) => self.switch_theme(self.mode.toggled(), cx),
            ("u", true) => {
                self.state.settings_open = false;
                self.toggle_quota(cx);
            }
            (_, false) => {
                let Some(page) = crate::desktop_shell::view_menu_target(&format!("mod+{key}"))
                else {
                    return false;
                };
                if quota_open {
                    self.toggle_quota(cx);
                }
                self.state.set_current_page(page);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    fn toggle_quota(&mut self, cx: &mut Context<Self>) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if self.tray.is_some()
            && self.tray_quota_enabled(cx)
            && !self.accounts_page.as_ref().is_some_and(|page| {
                let page = page.read(cx);
                page.quota_popover_open && !page.native_quota
            })
        {
            self.tray_requested(false, cx);
            return;
        }
        if let Some(page) = &self.accounts_page {
            page.update(cx, |page, cx| page.toggle_quota_popover(cx));
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl ShellView {
    pub(crate) fn show_from_tray(&mut self, accounts: bool, cx: &mut Context<Self>) {
        self.dismiss_quota(cx);
        if accounts {
            self.state.set_current_page(PageId::Accounts);
            cx.notify();
        }
        cx.defer(crate::single_instance::focus_main);
    }

    pub(crate) fn refresh_from_tray(&self, cx: &mut Context<Self>) {
        if self.tray_quota_enabled(cx)
            && let Some(page) = &self.accounts_page
        {
            page.update(cx, AccountsPage::refresh_all_quotas);
        }
    }

    /// 只在 macOS 有意义：别的平台既没有 Dock，也不读它。
    fn dock_icon_enabled(&self, cx: &App) -> bool {
        self.settings_page
            .as_ref()
            .is_some_and(|page| page.read(cx).state.prefs.dock_icon)
    }

    pub(crate) fn sync_tray(&mut self, cx: &mut Context<Self>) {
        let enabled = self.tray_quota_enabled(cx);
        let resident = crate::pages::accounts::tray_popover_state::tray_icon_stays_without_quotas(
            std::env::consts::OS,
            self.dock_icon_enabled(cx),
        );
        if let Some(tray) = &mut self.tray {
            let has_rows = self
                .accounts_page
                .as_ref()
                .is_some_and(|p| !p.read(cx).state.accounts.is_empty());
            tray.configure(enabled, resident, self.locale, has_rows, cx);
            if !enabled
                && let Some(page) = &self.accounts_page
                && page.read(cx).native_quota
            {
                page.update(cx, |page, cx| page.close_quota_popover(cx));
            }
        }
    }
    pub(crate) fn tray_requested(&mut self, click: bool, cx: &mut Context<Self>) {
        if let (Some(tray), Some(accounts)) = (&mut self.tray, &self.accounts_page) {
            tray.toggle(click, accounts, cx);
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl ShellView {
    pub(crate) fn close_tray_window(
        &mut self,
        handle: AnyWindowHandle,
        blur: bool,
        cx: &mut Context<Self>,
    ) {
        if let (Some(tray), Some(page)) = (&mut self.tray, &self.accounts_page) {
            tray.close_requested(handle, blur, page, cx);
        }
    }

    pub(crate) fn tray_opened(
        &mut self,
        opened: anyhow::Result<crate::tray::Resident>,
        cx: &mut Context<Self>,
    ) {
        if let (Some(tray), Some(page)) = (&mut self.tray, &self.accounts_page) {
            tray.opened(opened, page, cx);
        } else if let Ok(window) = opened {
            window.dispose(cx);
        }
    }
}
