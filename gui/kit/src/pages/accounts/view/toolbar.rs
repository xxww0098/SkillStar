use super::*;
use crate::toolbar::keyboard_target;
use crate::toolbar::{BarButtonTone, BarIconButtonProps, icon_action};

impl AccountsPage {
    pub(super) fn toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme_mode = self.mode;
        let privacy_label = t(
            self.locale,
            if self.state.privacy_mode {
                "accountsPage.privacyShow"
            } else {
                "accountsPage.privacyHide"
            },
        );
        let rows = self.agent_rows();
        let total_count = rows.len();
        let filter_label = account_filter_label(self.locale, self.state.filter, total_count);
        let selected_order = self
            .state
            .selected
            .as_ref()
            .and_then(|agent| self.state.account_order.get(agent))
            .map(Vec::as_slice);
        let sort_label = if self.state.sort_by == AccountSortBy::Default
            && crate::pages::accounts::order::has_active_account_order(&rows, selected_order)
        {
            t(self.locale, "accountsPage.sortCustom").to_string()
        } else {
            account_sort_label(self.locale, self.state.sort_by)
        };
        let mut bar = div()
            .id("acct-toolbar")
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .flex_1()
            .min_w(px(0.0));
        let mut left = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .min_w(px(0.0))
            .child(
                crate::chrome::field::field(
                    cx,
                    "acct-search-editor",
                    &self.state.search_query,
                    t(self.locale, "accountsPage.searchPlaceholder"),
                    |page, text, _| page.state.search_query = text,
                )
                .toolbar_search("acct-search", self.mode, self.locale)
                .test_support(),
            );
        let mut view_switch = div()
            .id("acct-view-switch")
            .flex()
            .flex_row()
            .items_center()
            .h(px(crate::toolbar::BAR_H))
            .rounded(px(crate::toolbar::BAR_RADIUS))
            .border_1()
            .border_color(Token::Border.color(theme_mode))
            .bg(Token::Well.color(theme_mode))
            .p(px(crate::toolbar::BAR_SLOT_PAD))
            .gap(px(crate::toolbar::BAR_SLOT_GAP));
        for mode in [
            AccountViewMode::Compact,
            AccountViewMode::List,
            AccountViewMode::Grid,
        ] {
            let selected = self.state.view_mode == mode;
            view_switch = view_switch.child(
                crate::toolbar::view_slot(
                    format!("acct-view-{}", mode.as_str()),
                    account_view_mode_icon(mode),
                    t(self.locale, account_view_mode_key(mode)).to_string(),
                    selected,
                    theme_mode,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.view_mode = mode;
                    cx.notify();
                }))
                .test_support(),
            );
        }
        left = left.child(view_switch.test_support());
        left = left.child(crate::chrome::focus::dropdown(
            "acct-filter-trigger-focus",
            menu_trigger(
                "acct-filter-trigger",
                "listFilter",
                filter_label,
                self.state.filter != AccountFilter::All,
                theme_mode,
            )
            .aria_expanded(self.filter_open)
            .on_click(cx.listener(|this, _, _, cx| {
                this.filter_open = !this.filter_open;
                cx.notify();
            }))
            .test_support(),
            self.filter_open
                .then(|| self.filter_panel(&rows, cx).into_any_element()),
            false,
            window,
            cx,
            |page| page.filter_open = false,
        ));
        left = left.child(crate::chrome::focus::dropdown(
            "acct-sort-trigger-focus",
            menu_trigger(
                "acct-sort-trigger",
                "arrowUpDown",
                sort_label,
                self.state.sort_by != AccountSortBy::Default,
                theme_mode,
            )
            .aria_expanded(self.sort_open)
            .on_click(cx.listener(|this, _, _, cx| {
                this.sort_open = !this.sort_open;
                cx.notify();
            }))
            .test_support(),
            self.sort_open
                .then(|| self.sort_panel(cx).into_any_element()),
            false,
            window,
            cx,
            |page| page.sort_open = false,
        ));
        let dir_label = t(
            self.locale,
            if self.state.sort_dir == SortDirection::Desc {
                "accountsPage.sortDesc"
            } else {
                "accountsPage.sortAsc"
            },
        );
        left = left.child(icon_action(
            BarIconButtonProps {
                test_id: Some("acct-sort-dir".into()),
                label: Some(dir_label.to_string()),
                ..Default::default()
            },
            theme_mode,
            |ink| {
                crate::icons::icon(
                    if self.state.sort_dir == SortDirection::Desc {
                        "arrowDown"
                    } else {
                        "arrowUp"
                    },
                    14.,
                    ink,
                )
            },
            cx.listener(|this, _, _, cx| {
                this.state.toggle_sort_dir();
                cx.notify();
            }),
        ));
        bar = bar.child(left);
        bar = bar.child(crate::caption::drag_space().min_w(px(16.0)));
        let mut right = div().flex().flex_row().items_center().gap(px(8.0));
        right = right.child(icon_action(
            BarIconButtonProps {
                test_id: Some("acct-toolbar-add".into()),
                label: Some(t(self.locale, "accountsPage.addAccount").to_owned()),
                tone: BarButtonTone::Primary,
                ..Default::default()
            },
            theme_mode,
            |ink| crate::icons::icon("plus", 14., ink),
            cx.listener(|this, _, _, cx| {
                let target = this
                    .state
                    .selected
                    .clone()
                    .or_else(|| this.state.agents.first().map(|row| row.id.clone()));
                this.open_add(target.as_deref());
                cx.notify();
            }),
        ));
        right = right.child(crate::chrome::focus::dropdown(
            "acct-auto-refresh-trigger-focus",
            menu_trigger(
                "acct-auto-refresh-trigger",
                "clock",
                auto_refresh_trigger_label(self.locale, self.state.auto_refresh_interval),
                self.state.auto_refresh_interval.is_some(),
                theme_mode,
            )
            .aria_expanded(self.auto_refresh_open)
            .on_click(cx.listener(|this, _, _, cx| {
                this.auto_refresh_open = !this.auto_refresh_open;
                cx.notify();
            }))
            .test_support(),
            self.auto_refresh_open.then(|| self.auto_refresh_panel(cx)),
            true,
            window,
            cx,
            |page| page.auto_refresh_open = false,
        ));
        let refreshing = self.state.batch_refreshing;
        let disabled = total_count == 0 || self.action_locked() || refreshing;
        let refresh_label = t(
            self.locale,
            if refreshing {
                "accountsPage.refreshingAll"
            } else {
                "accountsPage.refreshAll"
            },
        );
        right = right.child(icon_action(
            BarIconButtonProps {
                test_id: Some("acct-toolbar-refresh-all".into()),
                label: Some(refresh_label.to_owned()),
                loading: refreshing,
                disabled,
                ..Default::default()
            },
            theme_mode,
            |ink| {
                if refreshing {
                    crate::icons::spin("acct-all-spin".into(), "refresh", 14., ink, cx)
                } else {
                    crate::icons::icon("refresh", 14., ink)
                }
            },
            cx.listener(|this, _, _, cx| this.run_refresh_all(cx)),
        ));
        // 勾了账号才出「删除选中」，紧跟刷新。单项操作或批量删除进行中按不动、
        // 也不进键盘导航，与工具栏其余按钮的不可用态一致。
        let picked = self.selected_visible_ids().len();
        if picked > 0 {
            use gpui_kit::base::A11yDisabledExt as _;
            let blocked = self.action_locked();
            let deleting = self.state.batch_busy.is_some();
            let ink = Token::DangerFg.color(theme_mode);
            let label = t(self.locale, "accountsPage.batchDelete").to_string();
            let glyph = if deleting {
                crate::icons::spin(
                    "acct-batch-delete-spin".into(),
                    "trash",
                    crate::toolbar::BAR_ICON,
                    ink,
                    cx,
                )
            } else {
                crate::icons::icon("trash", crate::toolbar::BAR_ICON, ink)
            };
            let button = div()
                .id("acct-batch-delete")
                .role(Role::Button)
                .aria_label(label.clone())
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(crate::toolbar::BAR_GAP))
                .h(px(crate::toolbar::BAR_H))
                .px(px(crate::toolbar::BAR_PAD_X))
                .rounded(px(crate::toolbar::BAR_RADIUS))
                .border_1()
                .border_color(Token::DangerBorder.color(theme_mode))
                .bg(Token::DangerBg.color(theme_mode))
                .text_size(px(crate::toolbar::BAR_FONT))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink)
                .when(blocked, |button| button.opacity(0.45))
                .when(!blocked, |button| {
                    crate::toolbar::focus_ring(button, theme_mode)
                        .hover(move |s| {
                            s.bg(Token::DangerHover.color(theme_mode))
                                .border_color(Token::Danger.color(theme_mode))
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.request_batch_delete(window, cx)
                        }))
                })
                .child(glyph)
                .child(label);
            right = right.child(button.test_support().a11y_disabled(blocked));
        }
        right = right.child(
            keyboard_target(div().id("acct-toolbar-privacy"), theme_mode)
                .role(Role::Button)
                .flex()
                .items_center()
                .justify_center()
                .size(px(32.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Border.color(theme_mode))
                .bg(Token::Input.color(theme_mode))
                .cursor_pointer()
                .when(self.state.privacy_mode, |b| {
                    b.bg(Token::AccentSoft.color(theme_mode))
                        .border_color(Token::AccentSoftEdge.color(theme_mode))
                })
                .aria_toggled(self.state.privacy_mode.into())
                .aria_label(privacy_label.to_string())
                .tooltip(crate::chrome::tip(privacy_label.to_string()))
                .child(crate::icons::icon(
                    if self.state.privacy_mode {
                        "eyeOff"
                    } else {
                        "eye"
                    },
                    14.0,
                    crate::toolbar::mode_slot_ink(self.state.privacy_mode, theme_mode),
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.toggle_privacy();
                    cx.notify();
                }))
                .test_support(),
        );
        // A standalone accounts view has no shell tray or global shortcut.
        if self.bus.is_none() {
            right = right.child(
                keyboard_target(div().id("acct-quota-popover-trigger"), theme_mode)
                    .role(Role::Button)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(32.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Border.color(theme_mode))
                    .when(self.quota_popover_open, |this| {
                        this.border_color(Token::Accent.color(theme_mode))
                    })
                    .bg(Token::Input.color(theme_mode))
                    .aria_label(t(self.locale, "quotaPopover.triggerTip").to_string())
                    .tooltip(crate::chrome::tip(
                        t(self.locale, "quotaPopover.triggerTip").to_string(),
                    ))
                    .child(crate::icons::icon(
                        "gauge",
                        14.0,
                        Token::FgMuted.color(theme_mode),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_quota_popover(cx)))
                    .test_support(),
            );
        }
        bar = bar.child(right);
        bar.test_support()
    }

    fn auto_refresh_panel(&self, cx: &Context<Self>) -> AnyElement {
        let count = super::super::auto_refresh::eligible_count(
            &self.state.accounts,
            &self.auto_refresh_scheduler.slots,
            self.auto_refresh_now_ms(cx),
        );
        refresh_menu(
            ("acct-auto-refresh", 248.),
            self.mode,
            self.locale,
            self.state.auto_refresh_interval,
            count,
            cx,
            AccountsPage::set_auto_refresh_interval,
        )
    }

    fn filter_panel(&self, rows: &[AccountView], cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let mut panel = menu_panel("acct-filter-panel", self.mode);
        for (option, count) in crate::pages::accounts::filter::filter_counts(rows) {
            let label = if option == AccountFilter::All {
                tf(
                    self.locale,
                    "accountsPage.allCount",
                    &[("count", &count.to_string())],
                )
            } else {
                account_filter_label(self.locale, option, rows.len())
            };
            panel = panel.child(
                menu_row(
                    format!("acct-filter-opt-{}", option.as_str()),
                    label,
                    self.state.filter == option,
                    mode,
                )
                .when(option != AccountFilter::All, |el| {
                    el.child(
                        div()
                            .id(format!("acct-filter-count-{}", option.as_str()))
                            .text_size(px(crate::toolbar::BAR_FONT))
                            .text_color(Token::FgFaint.color(mode))
                            .aria_label(count.to_string())
                            .child(count.to_string())
                            .test_support(),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.filter = option;
                    this.filter_open = false;
                    cx.notify();
                }))
                .test_support(),
            );
        }
        panel.test_support()
    }

    pub(super) fn sort_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const OPTIONS: [AccountSortBy; 4] = [
            AccountSortBy::Default,
            AccountSortBy::Quota,
            AccountSortBy::LastUsed,
            AccountSortBy::CreatedAt,
        ];
        let mut panel = menu_panel("acct-sort-panel", self.mode);
        for option in OPTIONS {
            panel = panel.child(
                menu_row(
                    format!("acct-sort-opt-{}", option.as_str()),
                    account_sort_label(self.locale, option),
                    self.state.sort_by == option,
                    self.mode,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.sort_by = option;
                    this.sort_open = false;
                    cx.notify();
                }))
                .test_support(),
            );
        }
        panel.test_support()
    }
}

fn menu_trigger(
    id: &'static str,
    icon: &'static str,
    label: String,
    active: bool,
    mode: ThemeMode,
) -> Stateful<Div> {
    use crate::toolbar::*;
    let text = if active && mode.is_light() {
        Token::Accent
    } else {
        Token::Fg
    }
    .color(mode);
    let glyph = if active {
        text
    } else {
        Token::FgMuted.color(mode)
    };
    keyboard_target(div().id(id), mode)
        .role(Role::Button)
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(BAR_GAP))
        .h(px(BAR_H))
        .px(px(BAR_PAD_X))
        .rounded(px(BAR_RADIUS))
        .border_1()
        .border_color(
            if active {
                Token::AccentSoftEdge
            } else {
                Token::Border
            }
            .color(mode),
        )
        .bg(if active {
            Token::AccentSoft
        } else {
            Token::Input
        }
        .color(mode))
        .when(!active, |el| {
            el.hover(move |s| s.bg(Token::PanelHover.color(mode)))
        })
        .cursor_pointer()
        .text_size(px(BAR_FONT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text)
        .aria_label(label.clone())
        .child(crate::icons::icon(icon, BAR_ICON, glyph))
        .child(label)
        .child(crate::icons::icon("chevronDown", BAR_CHEVRON, glyph))
}

fn menu_panel(id: impl Into<ElementId>, mode: ThemeMode) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(crate::chrome_tokens::BAR_MENU_W))
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(6.))
        .rounded(px(12.))
        .bg(Token::Card.color(mode))
        .border_1()
        .border_color(Token::Border.color(mode))
}

fn menu_row(id: String, label: String, active: bool, mode: ThemeMode) -> Stateful<Div> {
    use crate::toolbar::*;
    let color = if active && mode.is_light() {
        Token::Accent
    } else {
        Token::Fg
    }
    .color(mode);
    keyboard_target(div().id(id), mode)
        .role(Role::MenuItem)
        .aria_selected(active)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(BAR_MENU_ROW_H))
        .px(px(8.))
        .gap(px(BAR_GAP))
        .rounded(px(BAR_SLOT_RADIUS))
        .cursor_pointer()
        .when(active, |el| el.bg(Token::AccentSoft.color(mode)))
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        .child(
            div()
                .flex_shrink_0()
                .w(px(BAR_ICON))
                .flex()
                .items_center()
                .justify_center()
                .when(active, |el| {
                    el.child(crate::icons::icon(
                        "check",
                        crate::chrome_tokens::BAR_MENU_GLYPH,
                        color,
                    ))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(BAR_FONT))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(color)
                .child(label),
        )
}

pub(in crate::pages::accounts) fn refresh_menu<V: 'static>(
    (id, max_height): (&'static str, f32),
    mode: ThemeMode,
    locale: Locale,
    interval: Option<i64>,
    count: usize,
    cx: &Context<V>,
    select: fn(&mut V, Option<i64>, &mut Context<V>),
) -> AnyElement {
    let mut list = div()
        .id(format!("{id}-scroll"))
        .flex()
        .flex_col()
        .gap(px(2.))
        .max_h(px(max_height))
        .overflow_y_scroll();
    for option in AUTO_REFRESH_OPTIONS {
        let key = option.map_or_else(|| "off".to_string(), |ms| ms.to_string());
        list = list.child(
            menu_row(
                format!("{id}-opt-{key}"),
                format_auto_refresh_option(locale, option),
                interval == option,
                mode,
            )
            .on_click(cx.listener(move |page, _, _, cx| select(page, option, cx)))
            .test_support(),
        );
    }
    if interval.is_some() {
        let preview = auto_refresh_preview_text(locale, interval, count);
        list = list.child(
            div()
                .id(format!("{id}-preview"))
                .px(px(10.))
                .pt(px(6.))
                .pb(px(4.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .text_color(Token::FgMuted.color(mode))
                .text_size(px(10.))
                .line_height(px(12.))
                .aria_label(preview.clone())
                .child(preview)
                .test_support(),
        );
    }
    menu_panel(format!("{id}-panel"), mode)
        .child(list.test_support())
        .test_support()
        .into_any_element()
}
