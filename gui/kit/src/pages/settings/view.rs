//! 设置页视图。
//!
//! settings-workbench / settings-nav-box（settings-{agents|general|network|translation|storage|about}）/
//! settings-breadcrumb-root + settings-breadcrumb-current / settings-search + settings-search-clear /
//! settings-results + settings-result-{key} / settings-search-empty。

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::base::A11yDisabledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::{self, Locale};
use crate::pages::settings::about_state::AboutSnapshot;
use crate::pages::settings::agent_connections_state::{
    AgentFilter, AgentProfileDto, DeployMode, ManagedStateDto, display_paths,
    managed_target_key_of, shared_names_by_dir, status_counts, visible_agent_rows,
};
use crate::pages::settings::bridge::SettingsBridge;
use crate::pages::settings::gh_mirror_state::{
    MirrorConfigDto, MirrorPresetDto, mirror_entries, mirror_order,
};
use crate::pages::settings::managed_skills_state::slug;
use crate::pages::settings::network_doctor_state::DiagnosisDto;
use crate::pages::settings::sections::{SETTINGS_BODY_W, SETTINGS_SECTIONS, SettingsSectionId};
use crate::pages::settings::settings_search::search_settings;
use crate::pages::settings::settings_state::{
    PROXY_SCHEMES, PrefsDto, ProxyDto, ProxyForm, ProxyScheme,
};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::skill_updates_state::{SKILL_UPDATE_INTERVALS, SkillUpdatesDto};
use crate::pages::settings::storage_state::{BackupEntryDto, DeleteTarget, StorageOverviewDto};
use crate::pages::settings::translation_state::TranslationConfigDto;
use crate::theme::{ThemeMode, Token};

#[derive(Default)]
pub struct SettingsPageState {
    pub active_section: SettingsSectionId,
    pub query: String,
    pub prefs: PrefsDto,
    pub proxy: ProxyDto,
    pub proxy_form: ProxyForm,
    pub proxy_status: Option<String>,
    pub proxy_expanded: bool,
    pub proxy_type_open: bool,
    pub translation: TranslationConfigDto,
    pub translation_models: Vec<String>,
    pub translation_model_menu_open: bool,
    pub llm_key_saved: bool,
    pub storage: Option<StorageOverviewDto>,
    pub storage_loading: bool,
    pub storage_path_structure_open: bool,
    pub about: AboutSnapshot,
    pub skill_updates: SkillUpdatesDto,
    pub agent_profiles: Vec<AgentProfileDto>,
    pub agent_query: String,
    pub agent_filter: AgentFilter,
    pub show_all_agents: bool,
    pub expanded_agent: Option<String>,
    pub linked_skills: BTreeMap<String, Vec<String>>,
    pub managed_states: BTreeMap<String, ManagedStateDto>,
    pub deploy_mode_available: bool,
    pub default_deploy_mode: DeployMode,
    pub agent_overrides: BTreeMap<String, DeployMode>,
    pub deploy_pending: bool,
    pub links_pending: std::collections::BTreeSet<String>,
    pub mirror_config: MirrorConfigDto,
    pub mirror_presets: Vec<MirrorPresetDto>,
    pub mirror_expanded: bool,
    pub mirror_testing_id: Option<String>,
    pub storage_backups: Vec<BackupEntryDto>,
    pub backup_error: Option<String>,
    pub disallow_junction: Vec<String>,
    pub storage_status: Option<String>,
    pub storage_busy: Option<String>,
    pub storage_requested: bool,
    pub about_checking: bool,
    pub about_error: Option<String>,
    pub doctor_diagnosis: Option<DiagnosisDto>,
    pub doctor_error: Option<String>,
    pub doctor_diagnosing: bool,
    pub doctor_slow: bool,
    pub translation_models_loading: bool,
    pub translation_models_error: Option<String>,
    pub translation_model_query: String,
    pub llm_key_draft: String,
    pub mirror_status: Option<String>,
    pub mirror_test_results: BTreeMap<String, Result<u64, String>>,
    pub mirror_custom_url: String,
    pub edit_field: Option<String>,
    pub edit_draft: String,
}

/// `normalizeSelected(language)`：en / en-* → 1，其余 0。
pub fn normalize_selected(language: &str) -> usize {
    let normalized = language.trim().to_lowercase();
    if normalized == "en" || normalized.starts_with("en-") {
        1
    } else {
        0
    }
}

#[derive(Default)]
pub struct SettingsPage {
    pub(crate) translation_revision: u64,
    pub(crate) agent_revision: u64,
    pub(super) agent_loads: super::actions::agents::AgentLoads,
    pub state: SettingsPageState,
    directory: bool,
    sliders: std::cell::RefCell<BTreeMap<&'static str, crate::motion::Glide>>,
    pub(super) model_request: u64,
    pub(crate) storage_preview: Option<Task<()>>,
    storage_delay: Option<Task<()>>,
    storage_skeleton: bool,
    pub(super) about_requested: bool,
    pub(super) about_pending: bool,
    /// 壳的事件总线（产品入口由 `ShellView::new` 注入）；「安装并重启」经它交给壳。
    bus: Option<Entity<crate::events::ShellEventBus>>,
    /// 打开关于页后，后台下载的状态已经从 `release_update::subscribe` 到过：
    /// 之后才返回的环境快照不再用旧状态盖掉它。
    pub(super) about_update_seen: bool,
    /// 已经在跟 `release_update::subscribe`。
    pub(super) about_update_following: bool,
    /// 已经在跟 `release_check::subscribe`（后台的版本检查写下的记录）。
    pub(super) about_checks_following: bool,
    copied_command: Option<String>,
    pub(super) doctor_delay: Option<Task<()>>,
    focus_search: std::cell::Cell<bool>,
    pub(super) focus_agent_search: std::cell::Cell<bool>,
    focus_section: bool,
    scroll: ScrollHandle,
    model_scroll: ScrollHandle,
    model_scope: Option<crate::chrome::focus::Scope>,
    reveal_key: Option<String>,
    reveal_anchor: std::cell::Cell<Option<ScrollAnchor>>,
    pub locale: Locale,
    pub mode: ThemeMode,
    /// 真设置桥（`ShellView::new_bootstrapped` 经 `bridge::attach_settings_bridge` 注入）。
    pub(crate) bridge: Option<Rc<dyn SettingsBridge>>,
}

mod about;
mod about_environment;
mod agents;
mod controls;
mod doctor;
mod mirrors;
mod preferences;
mod storage;
mod translation;

impl SettingsPage {
    pub fn new(state: SettingsPageState) -> Self {
        let locale = i18n::normalize_locale(&state.prefs.language);
        let mode = if state.prefs.background_style == "paper" {
            ThemeMode::Paper
        } else {
            ThemeMode::Current
        };
        Self {
            state,
            locale,
            mode,
            ..Self::default()
        }
    }

    /// 接上设置桥（产品入口由 `ShellView::new_bootstrapped` 经
    /// `bridge::attach_settings_bridge(page)` 注入）。
    pub fn set_bridge(&mut self, bridge: Rc<dyn SettingsBridge>) {
        self.bridge = Some(bridge);
    }

    /// 接上壳的事件总线（`ShellView::new`）。
    pub fn set_bus(&mut self, bus: Entity<crate::events::ShellEventBus>) {
        self.bus = Some(bus);
    }

    /// 「安装并重启」交给壳：弹窗、退出和重新拉起都由壳做。
    pub(super) fn request_update_restart(&self, cx: &mut Context<Self>) {
        if let Some(bus) = &self.bus {
            bus.update(cx, |_, cx| cx.emit(crate::events::ShellEvent::RestartForUpdate));
        }
    }

    fn editor(
        &self,
        id: &'static str,
        value: &str,
        hint: &str,
        cx: &Context<Self>,
    ) -> crate::chrome::field::Field {
        let text = if self.state.edit_field.as_deref() == Some(id) {
            &self.state.edit_draft
        } else {
            value
        };
        let input = crate::chrome::field::field(
            cx,
            format!("{id}-editor"),
            text,
            hint.to_string(),
            move |this, text, _| {
                if id.starts_with("proxy-") {
                    this.state.proxy_status = None;
                } else if id == "gh-custom-url" {
                    this.state.mirror_status = None;
                    this.state
                        .mirror_test_results
                        .remove(super::gh_mirror_state::CUSTOM_ENTRY_ID);
                }
                this.state.edit_field = Some(id.into());
                this.state.edit_draft = text;
            },
        )
        .on_commit(cx, move |this, _| {
            if this.state.edit_field.as_deref() == Some(id) {
                super::actions::commit_text_edit(this);
            }
        });
        if matches!(id, "proxy-pass" | "tran-llm-key") {
            input.secret()
        } else {
            input
        }
    }

    fn active_section_entry(
        &self,
    ) -> &'static crate::pages::settings::sections::SettingsSectionEntry {
        SETTINGS_SECTIONS
            .iter()
            .find(|entry| entry.id == self.state.active_section)
            .unwrap_or(&SETTINGS_SECTIONS[0])
    }

    pub(crate) fn focus_search(&self, cx: &mut Context<Self>) {
        self.focus_search.set(true);
        cx.notify();
    }
    fn choose_section(&mut self, section: SettingsSectionId, key: &str, cx: &mut Context<Self>) {
        if section == SettingsSectionId::Storage && self.state.active_section != section {
            self.state.storage_requested = false;
        }
        self.state.active_section = section;
        self.reveal_key = (key != self.active_section_entry().label_key).then(|| key.to_owned());
        self.state.query.clear();
        self.directory = false;
        self.focus_section = true;
        self.scroll.set_offset(Point::default());
        if key == "settings.networkProxy" {
            self.state.proxy_expanded = true;
        } else if key == "settings.githubMirror" {
            self.state.mirror_expanded = true;
        }
        cx.notify();
    }
    // 首次绘制目标项时才安排滚动。加载中的占位内容没有锚点。
    fn setting_anchor(&self, key: &str) -> Option<Stateful<Div>> {
        if self.reveal_key.as_deref() != Some(key)
            || (self.state.active_section == SettingsSectionId::Storage
                && self.state.storage_loading)
        {
            return None;
        }
        let anchor = ScrollAnchor::for_handle(self.scroll.clone());
        self.reveal_anchor.set(Some(anchor.clone()));
        Some(
            div()
                .id("settings-scroll-target")
                .absolute()
                .left_0()
                .top_0()
                .size(px(0.))
                .anchor_scroll(Some(anchor)),
        )
    }

    fn nav(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        const HEIGHT: f32 = 38.;
        const GAP: f32 = 4.;
        let browsing = self.directory || !self.state.query.trim().is_empty();
        let mut nav = div().relative().flex().flex_col().gap(px(GAP)).w_full();
        if !browsing {
            let marker = div()
                .id("settings-nav-box")
                .absolute()
                .left_0()
                .w_full()
                .h(px(HEIGHT))
                .rounded(px(10.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::PanelActive.color(mode));
            let id = "settings-nav-motion";
            nav = nav.child(self.sliders.borrow_mut().entry(id).or_default().position(
                marker,
                id,
                self.state.active_section as usize,
                cx.reduce_motion(),
                |el, index| el.top(px(index * (HEIGHT + GAP))),
            ));
        }
        let move_focus = std::mem::take(&mut self.focus_section);
        for section in SETTINGS_SECTIONS {
            let selected = !browsing && section.id == self.state.active_section;
            let label = st(self.locale, section.label_key);
            let focus = window
                .use_keyed_state(section.dom_id, cx, |_, cx| cx.focus_handle().tab_stop(true))
                .read(cx)
                .clone();
            if move_focus && selected {
                focus.focus(window, cx);
            }
            nav = nav.child(
                div()
                    .id(section.dom_id)
                    .cursor_pointer()
                    .role(Role::Tab)
                    .aria_selected(selected)
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .focus_visible(|el| el.border_color(Token::Accent.color(mode)))
                    .when(!selected, |el| {
                        el.hover(move |el| el.bg(Token::PanelHover.color(mode)))
                    })
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .h(px(HEIGHT))
                    .flex_shrink_0()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .pl(px(5.0))
                    .pr(px(9.0))
                    .rounded(px(10.0))
                    .text_size(px(12.0))
                    .text_color(if selected {
                        Token::Fg.color(mode)
                    } else {
                        Token::FgMuted.color(mode)
                    })
                    .child(
                        div()
                            .size(px(24.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(7.0))
                            .child(crate::icons::icon(
                                section.icon,
                                15.0,
                                if selected {
                                    Token::Fg.color(mode)
                                } else {
                                    Token::FgMuted.color(mode)
                                },
                            )),
                    )
                    .aria_label(label.clone())
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_section(section.id, section.label_key, cx);
                    }))
                    .test_support()
                    .track_focus(&focus),
            );
        }
        nav
    }

    fn search_field(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut field = div()
            .id("settings-search")
            .h(px(32.0))
            .w_full()
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(8.0))
            .rounded(px(7.0))
            .focusable()
            .tab_stop(false)
            .in_focus(|el| el.bg(Token::Well.color(self.mode)))
            .on_click(cx.listener(|page, _, _, cx| page.focus_search(cx)))
            .text_size(px(13.0))
            .text_color(Token::FgMuted.color(self.mode))
            .child(crate::icons::icon(
                "search",
                15.0,
                Token::FgFaint.color(self.mode),
            ))
            .child(
                crate::chrome::field::field(
                    cx,
                    "settings-search-editor",
                    &self.state.query,
                    i18n::t(self.locale, "common.search"),
                    |page, text, _| {
                        page.reveal_key = None;
                        page.directory = false;
                        page.state.query = text;
                        page.scroll.set_offset(Point::default());
                    },
                )
                .code_size(13.)
                .request_focus(self.focus_search.take())
                .on_submit(cx, |page, cx| {
                    if (page.directory || !page.state.query.trim().is_empty())
                        && let Some(hit) = search_settings(page.locale, &page.state.query).first()
                    {
                        page.choose_section(hit.section, &hit.key, cx);
                    }
                }),
            )
            .test_support();
        if self.state.query.is_empty() {
            field = field.child(
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .bg(Token::PanelActive.color(self.mode))
                    .text_size(px(12.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .child("/"),
            );
        } else {
            field = field.child(
                div()
                    .id("settings-search-clear")
                    .cursor_pointer()
                    .p(px(4.))
                    .aria_label(i18n::t(self.locale, "common.clear").to_owned())
                    .child(crate::icons::icon(
                        "x",
                        12.,
                        Token::FgMuted.color(self.mode),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.query.clear();
                        this.focus_search(cx);
                    }))
                    .test_support(),
            );
        }
        field
    }

    fn results(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let matches = search_settings(self.locale, &self.state.query);
        let mut list = div()
            .id("settings-results")
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(3.0));
        if matches.is_empty() {
            list = list.child(
                div()
                    .id("settings-search-empty")
                    .p(px(12.))
                    .text_size(px(13.))
                    .text_color(Token::FgMuted.color(self.mode))
                    .child(i18n::t(self.locale, "common.noResults"))
                    .test_support(),
            );
        }
        for hit in matches {
            let section = hit.section;
            let key = hit.key;
            let entry = &SETTINGS_SECTIONS[section as usize];
            let title = st(self.locale, &key);
            let name = st(self.locale, entry.label_key);
            let m = self.mode;
            list = list.child(
                div()
                    .id(format!("settings-result-{key}"))
                    .aria_label(format!("{name} / {title}"))
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .hover(move |el| el.bg(Token::PanelHover.color(m)))
                    .focus_visible(|el| el.border_2().border_color(Token::Accent.color(m)))
                    .h(px(36.))
                    .flex_shrink_0()
                    .px(px(10.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(13.))
                    .text_color(Token::Fg.color(m))
                    .child(crate::icons::icon(entry.icon, 15., Token::FgMuted.color(m)))
                    .child(div().flex_1().min_w(px(0.)).truncate().child(title))
                    .when(key != entry.label_key, |row| {
                        row.child(
                            div()
                                .text_size(px(11.))
                                .text_color(Token::FgFaint.color(m))
                                .child(name),
                        )
                    })
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.choose_section(section, &key, cx)),
                    )
                    .test_support(),
            );
        }
        list.test_support()
    }

    fn section_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let entry = self.active_section_entry();
        let body = div()
            .id("settings-section-body")
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full()
            .max_w(px(SETTINGS_BODY_W))
            .aria_label(st(self.locale, entry.subtitle_key));
        match self.state.active_section {
            SettingsSectionId::General => body
                .child(self.general_body(cx))
                .test_support()
                .into_any_element(),
            SettingsSectionId::Network => body
                .child(self.network_body(window, cx))
                .test_support()
                .into_any_element(),
            SettingsSectionId::Translation => body
                .child(self.translation_body(cx))
                .test_support()
                .into_any_element(),
            SettingsSectionId::Storage => body
                .child(self.storage_body(cx))
                .test_support()
                .into_any_element(),
            SettingsSectionId::About => body
                .child(self.about_body(cx))
                .test_support()
                .into_any_element(),
            SettingsSectionId::Agents => body
                .child(self.agents_body(cx))
                .test_support()
                .into_any_element(),
        }
    }
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 首屏从 state 的 prefs 对齐：`new_bootstrapped` 直接赋 state，不经 `new`。
        self.locale = i18n::normalize_locale(&self.state.prefs.language);
        self.mode = if self.state.prefs.background_style == "paper" {
            ThemeMode::Paper
        } else {
            ThemeMode::Current
        };
        let mode = self.mode;
        let breadcrumb = if self.state.query.trim().is_empty() {
            st(self.locale, self.active_section_entry().label_key)
        } else {
            i18n::t(self.locale, "common.search").to_string()
        };
        let results_open = self.directory || !self.state.query.trim().is_empty();
        if results_open || self.state.active_section != SettingsSectionId::Network {
            self.state.proxy_type_open = false;
        }
        if results_open
            || self.state.active_section != SettingsSectionId::Translation
            || self.state.translation.engine != super::translation_state::TranslationEngine::Llm
        {
            self.state.translation_model_menu_open = false;
        }
        if self.state.translation_model_menu_open {
            self.model_scope
                .get_or_insert_with(|| crate::chrome::focus::Scope::enter(window, cx));
        } else if let Some(scope) = self.model_scope.take() {
            self.model_scroll.set_offset(Point::default());
            scope.leave(window, cx);
        }
        self.sync_agent_panel(
            !results_open && self.state.active_section == SettingsSectionId::Agents,
            cx,
        );
        if !results_open
            && self.state.active_section == SettingsSectionId::About
            && !self.about_requested
            && self.bridge.is_some()
            && self.state.about == AboutSnapshot::default()
        {
            super::actions::load_about(self, cx);
        }
        if results_open || self.state.active_section != SettingsSectionId::Storage {
            self.cancel_storage_preview();
        } else if !self.state.storage_requested
            && self.bridge.is_some()
            && !self.state.storage_loading
            && self.state.storage_busy.is_none()
        {
            self.request_storage(super::actions::storage::Operation::Load, cx);
        }
        self.sync_storage_skeleton(
            !results_open && self.state.active_section == SettingsSectionId::Storage,
            cx,
        );
        let header = div()
            .id("settings-breadcrumb-bar")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .h(px(48.0))
            .flex_shrink_0()
            .pl(px(18.0))
            .pr(px(58.0))
            .border_b_1()
            .border_color(Token::BorderSoft.color(mode))
            .child(
                div()
                    .id("settings-breadcrumb-root")
                    .role(Role::Button)
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|el| el.text_color(Token::Accent.color(mode)))
                    .font_weight(FontWeight::MEDIUM)
                    .aria_label(i18n::t(self.locale, "sidebar.settings").to_owned())
                    .cursor_pointer()
                    .py(px(4.))
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.state.query.clear();
                        page.reveal_key = None;
                        page.directory = true;
                        page.scroll.set_offset(Point::default());
                        page.focus_search(cx);
                    }))
                    .text_size(px(13.0))
                    .text_color(Token::FgMuted.color(mode))
                    .child(i18n::t(self.locale, "sidebar.settings").to_string())
                    .test_support(),
            )
            .when(!self.directory, |head| {
                head.child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Token::FgFaint.color(mode))
                        .child("/"),
                )
                .child(
                    div()
                        .id("settings-breadcrumb-current")
                        .aria_label(breadcrumb.clone())
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .child(breadcrumb)
                        .test_support(),
                )
            });
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .child(header.test_support())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .id(("settings-scroll", self.state.active_section as usize))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .py(px(22.0))
                    .when(
                        !results_open && self.state.active_section == SettingsSectionId::Storage,
                        |s| s.mt(px(18.)).pt(px(4.)).pb(px(32.)),
                    )
                    .px(px(24.0))
                    .when(results_open, |this| this.p(px(16.)).child(self.results(cx)))
                    .when(!results_open, |this| {
                        this.child(self.section_body(window, cx))
                    }),
            );
        let workbench = div()
            .id("settings-workbench")
            .size_full()
            .flex()
            .flex_row()
            .rounded(px(21.))
            .bg(Token::Panel.color(mode))
            .child(
                div()
                    .w(px(188.0))
                    .h_full()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .rounded_tl(px(21.))
                    .rounded_bl(px(21.))
                    .bg(Token::Bg.color(mode))
                    .border_r_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .child(
                        div()
                            .w_full()
                            .h(px(48.0))
                            .flex()
                            .items_center()
                            .px(px(6.0))
                            .child(self.search_field(cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .flex_1()
                            .px(px(8.0))
                            .py(px(8.0))
                            .child(self.nav(window, cx)),
                    ),
            )
            .child(content)
            .test_support();
        if let Some(anchor) = self.reveal_anchor.take() {
            self.reveal_key = None;
            anchor.scroll_to(window, cx);
            window.request_animation_frame();
        }
        workbench
    }
}
