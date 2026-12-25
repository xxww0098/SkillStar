//! 设置页的页面状态与工作台骨架。
//!
//! settings-workbench / settings-nav-box（settings-{agents|general|network|translation|storage|about}）/
//! settings-breadcrumb-root + settings-breadcrumb-current / settings-search + settings-search-clear /
//! settings-results + settings-result-{key} / settings-search-empty。
//!
//! 页面跑在壳的设置弹窗里：壳把 [`super::host::SettingsHost`] 的
//! [`crate::shell::PageHost::view`] 挂进弹窗卡片。整页重画（[`crate::page::Cx`]），
//! 渲染入口拿 `&mut P`（Kit 的 `render(&mut self, ..)` 开头有一段分区同步），分区内容
//! 各自一个只读函数。

mod about;
mod about_environment;
mod agents;
mod controls;
mod doctor;
mod mirrors;
mod preferences;
mod storage;
mod translation;

use std::cell::RefCell;
use std::rc::Rc;

use nsh_core::prelude::*;

use crate::i18n::{self, Locale};
use crate::page::Cx;
use crate::pages::settings::about_state::AboutSnapshot;
use crate::pages::settings::actions;
use crate::pages::settings::agent_connections_state::{
    AgentFilter, DeployMode, ManagedStateDto,
};
use crate::pages::settings::bridge::SettingsBridge;
use crate::pages::settings::gh_mirror_state::{MirrorConfigDto, MirrorPresetDto};
use crate::pages::settings::network_doctor_state::DiagnosisDto;
use crate::pages::settings::sections::{
    self, SETTINGS_BODY_W, SETTINGS_SECTIONS, SettingsSectionId,
};
use crate::pages::settings::settings_search::search_settings;
use crate::pages::settings::settings_state::{PrefsDto, ProxyDto, ProxyForm};
use crate::pages::settings::settings_strings::st;
use crate::pages::settings::skill_updates_state::SkillUpdatesDto;
use crate::pages::settings::storage_state::{BackupEntryDto, StorageOverviewDto};
use crate::pages::settings::translation_state::TranslationConfigDto;
use crate::theme::{self, Token};

/// 设置页各分区的字段集合（Kit 的 `SettingsPageState`，原样搬）。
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
    pub agent_profiles: Vec<crate::pages::settings::agent_connections_state::AgentProfileDto>,
    pub agent_query: String,
    pub agent_filter: AgentFilter,
    pub show_all_agents: bool,
    pub expanded_agent: Option<String>,
    pub linked_skills: std::collections::BTreeMap<String, Vec<String>>,
    pub managed_states: std::collections::BTreeMap<String, ManagedStateDto>,
    pub deploy_mode_available: bool,
    pub default_deploy_mode: DeployMode,
    pub agent_overrides: std::collections::BTreeMap<String, DeployMode>,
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
    pub mirror_test_results: std::collections::BTreeMap<String, Result<u64, String>>,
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

/// 设置页。
pub(crate) struct SettingsPage {
    pub(crate) translation_revision: u64,
    pub(crate) agent_revision: u64,
    pub(super) agent_loads: super::actions::agents::AgentLoads,
    pub state: SettingsPageState,
    /// 面包屑根按下后的「分区目录」浏览模式。
    pub(super) browsing: bool,
    pub(super) model_request: u64,
    /// 卸载预览的在飞任务：离开存储分区或拿到结果时收掉。
    pub(super) storage_preview: Option<Spawned<()>>,
    pub(super) about_requested: bool,
    pub(super) about_pending: bool,
    /// 打开关于页后，后台下载的状态已经从 `release_update::subscribe` 到过：
    /// 之后才返回的环境快照不再用旧状态盖掉它。
    pub(super) about_update_seen: bool,
    /// 已经在跟 `release_update::subscribe`。
    pub(super) about_update_following: bool,
    /// 已经在跟 `release_check::subscribe`（后台的版本检查写下的记录）。
    pub(super) about_checks_following: bool,
    copied_command: Option<String>,
    /// 存储占位条的延时任务代数：旧任务醒来对不上就不管。
    pub(super) storage_epoch: u64,
    /// 占位条的延时任务已排下（同一轮加载只排一次）。
    pub(super) storage_delay_live: bool,
    storage_skeleton: bool,
    /// 网络诊断的「等久了」延时任务代数：旧任务醒来对不上就不管。
    pub(super) doctor_epoch: u64,
    pub(crate) locale: Locale,
    /// 真设置桥（产品入口由 [`super::host::SettingsHost::new`] 注入）。
    pub(crate) bridge: Option<Rc<dyn SettingsBridge>>,
    /// 弹窗里的 `/`：这一轮重画把焦点交给搜索框，只管一轮。
    pub(super) focus_search: bool,
    pub(super) focus_agent_search: bool,
    /// 检索选中后把键盘焦点交给导航里的选中项，只管一轮。
    pub(super) focus_section: bool,
    /// 检索选中要滚到的那一项（分区的键或分区内设置的键）。
    reveal_key: Option<String>,
    /// 目标行布局报上来的框：reveal 任务读它算滚动位置。
    reveal_bounds: Rc<RefCell<Option<Bounds<Points>>>>,
    /// 工作台滚动容器的句柄：复位和 reveal 滚动。监听器里惰性建。
    scroll: Option<ElementRef>,
    /// 翻译模型列表的滚动句柄：过滤输入时回到顶。打开菜单的监听器里惰性建。
    pub(super) model_scroll: Option<ElementRef>,
    /// 导航里选中项的句柄：焦点跳转。监听器里惰性建。
    nav_focus: Option<ElementRef>,
}

impl Default for SettingsPage {
    fn default() -> Self {
        Self {
            translation_revision: 0,
            agent_revision: 0,
            agent_loads: Default::default(),
            state: SettingsPageState::default(),
            browsing: false,
            model_request: 0,
            storage_preview: None,
            about_requested: false,
            about_pending: false,
            about_update_seen: false,
            about_update_following: false,
            about_checks_following: false,
            copied_command: None,
            storage_epoch: 0,
            storage_delay_live: false,
            storage_skeleton: false,
            doctor_epoch: 0,
            locale: i18n::normalize_locale("zh-CN"),
            bridge: None,
            focus_search: false,
            focus_agent_search: false,
            focus_section: false,
            reveal_key: None,
            reveal_bounds: Rc::new(RefCell::new(None)),
            scroll: None,
            model_scroll: None,
            nav_focus: None,
        }
    }
}

/// 设置页的句柄。
pub(crate) type PageCx = Cx<SettingsPage>;

impl SettingsPage {
    /// 壳里的设置页：首屏把落盘的设置读回来（读失败回落默认），语言跟着偏好。
    pub(crate) fn in_shell() -> Self {
        let mut page = Self {
            state: super::real_data::load_settings_state(),
            ..Self::default()
        };
        page.locale = i18n::normalize_locale(&page.state.prefs.language);
        page
    }

    pub(crate) fn set_bridge(&mut self, bridge: Rc<dyn SettingsBridge>) {
        self.bridge = Some(bridge);
    }

    /// 应用菜单的「关于」：切到「关于」那一节（弹窗壳已经打开）。
    pub(crate) fn show_about(&mut self) {
        self.state.active_section = SettingsSectionId::About;
        self.state.query.clear();
        self.browsing = false;
    }

    fn active_section_entry(&self) -> &'static sections::SettingsSectionEntry {
        SETTINGS_SECTIONS
            .iter()
            .find(|entry| entry.id == self.state.active_section)
            .unwrap_or(&SETTINGS_SECTIONS[0])
    }

    /// 选一个分区（导航、检索命中都落在这）。检索命中还要滚到那一行、把键盘
    /// 焦点交给导航里的选中项——目标下一帧才在屏上，任务等两帧再做。
    pub(super) fn choose_section(&mut self, section: SettingsSectionId, key: &str, cx: &PageCx) {
        if section == SettingsSectionId::Storage && self.state.active_section != section {
            self.state.storage_requested = false;
        }
        self.state.active_section = section;
        self.reveal_key = (key != self.active_section_entry().label_key).then(|| key.to_owned());
        self.state.query.clear();
        self.browsing = false;
        self.reset_scroll();
        if key == "settings.networkProxy" {
            self.state.proxy_expanded = true;
        } else if key == "settings.githubMirror" {
            self.state.mirror_expanded = true;
        }
        // 句柄在这里建（监听器里）：归页面的生命周期，渲染里不建。
        let _ = self.scroll.get_or_insert_with(element_ref);
        if self.focus_section {
            let _ = self.nav_focus.get_or_insert_with(element_ref);
        }
        let target = self.reveal_key.clone();
        let wanted = std::mem::take(&mut self.focus_section);
        cx.spawn_with(|cx| async move {
            for _ in 0..5 {
                next_frame().await;
                let mut ready = None;
                cx.update(|page| {
                    if wanted
                        && let Some(handle) = page.nav_focus
                    {
                        handle.focus();
                    }
                    if target.is_none() || page.reveal_key.is_none() {
                        return;
                    }
                    let bounds = page.reveal_bounds.borrow_mut().take();
                    if let Some(bounds) = bounds {
                        ready = Some((bounds.origin.y.0, page.scroll));
                        page.reveal_key = None;
                    }
                });
                if let Some((top, handle)) = ready {
                    if let Some(handle) = handle {
                        handle.scroll_to(point(px(0.), px((top - 8.0).max(0.))), false);
                    }
                    return;
                }
            }
        });
        cx.notify();
    }

    fn reset_scroll(&mut self) {
        if let Some(handle) = self.scroll {
            handle.scroll_to(point(px(0.), px(0.)), false);
        }
        *self.reveal_bounds.borrow_mut() = None;
    }

    /// 目标项挂上锚点：reveal 任务读它的布局框滚过去。渲染里调用——只碰
    /// `RefCell` 与元素构建器，不改页面字段。加载中的占位没有锚点。
    pub(super) fn setting_anchor(&self, key: &str, loading: bool) -> Option<AnyElement> {
        if self.reveal_key.as_deref() != Some(key) || loading {
            return None;
        }
        let bounds = self.reveal_bounds.clone();
        Some(
            view()
                .test_id("settings-scroll-target")
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .size(px(0.0))
                .on_layout(move |frame: &Bounds<Points>| {
                    *bounds.borrow_mut() = Some(*frame);
                })
                .border_1()
                .border_color(transparent_black())
                .into_element(),
        )
    }

    /// Esc 的页面半边（壳的 [`super::host::SettingsHost`] 先问这个）：开着的模型
    /// 菜单先收，这一下不算关弹窗。
    pub(super) fn escape_consumed(&mut self) -> bool {
        if self.state.translation_model_menu_open {
            self.state.translation_model_menu_open = false;
            true
        } else {
            false
        }
    }

    /// 分区内设置的锚点（[`Self::setting_anchor`]）：加载中的存储分区不出。
    pub(super) fn anchor_for(&self, key: &str) -> Option<AnyElement> {
        let loading = self.state.active_section == SettingsSectionId::Storage
            && self.state.storage_loading;
        self.setting_anchor(key, loading)
    }
}

/// 设置页的视图：工作台（左列检索与分区导航，右列面包屑与滚动内容）。
pub(super) fn root(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    sync_before_render(page, cx);
    let mode = theme::mode().get();
    let breadcrumb = if page.state.query.trim().is_empty() {
        st(page.locale, page.active_section_entry().label_key)
    } else {
        i18n::t(page.locale, "common.search").to_string()
    };
    let results_open = page.browsing || !page.state.query.trim().is_empty();
    let mut head = view()
        .test_id("settings-breadcrumb-bar")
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
            view()
                .test_id("settings-breadcrumb-root")
                .role(AccessibilityRole::Button)
                .label(i18n::t(page.locale, "sidebar.settings").to_owned())
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .py(px(4.0))
                .text_size(px(13.0))
                .text_color(Token::FgMuted.color(mode))
                .child(text(i18n::t(page.locale, "sidebar.settings").to_string()))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.query.clear();
                    page.reveal_key = None;
                    page.browsing = true;
                    page.reset_scroll();
                    page.focus_search = true;
                    cx.notify();
                })),
        );
    if !page.browsing {
        head = head
            .child(
                view()
                    .text_size(px(13.0))
                    .text_color(Token::FgFaint.color(mode))
                    .child(text("/")),
            )
            .child(
                view()
                    .test_id("settings-breadcrumb-current")
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Fg.color(mode))
                    .child(text(breadcrumb.clone())),
            );
    }
    let mut scroller = crate::chrome::scroller()
        .test_id("settings-scroll")
        .smooth_wheel(true)
        .flex_1()
        .min_h(px(0.0))
        .py(px(22.0))
        .px(px(24.0));
    if let Some(handle) = page.scroll {
        scroller = scroller.element_ref(&handle);
    }
    if !results_open && page.state.active_section == SettingsSectionId::Storage {
        scroller = scroller.mt(px(18.0)).pt(px(4.0)).pb(px(32.0));
    }
    if results_open {
        scroller = scroller.p(px(16.0)).child(results(page, cx));
    } else {
        scroller = scroller.child(section_body(page, cx));
    }
    let content = view()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .child(head)
        .child(scroller);
    view()
        .test_id("settings-workbench")
        .size_full()
        .flex()
        .flex_row()
        .rounded(px(21.0))
        .bg(Token::Card.color(mode))
        .text_color(Token::Fg.color(mode))
        .text_size(px(12.0))
        .child(
            view()
                .w(px(sections::SETTINGS_NAV_W))
                .h_full()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .rounded_tl(px(21.0))
                .rounded_bl(px(21.0))
                .bg(Token::Bg.color(mode))
                .border_r_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(
                    view()
                        .w_full()
                        .h(px(48.0))
                        .flex()
                        .items_center()
                        .px(px(6.0))
                        .child(search_field(page, cx)),
                )
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .px(px(8.0))
                        .py(px(8.0))
                        .child(nav(page, cx)),
                ),
        )
        .child(content)
        .into_element()
}

/// 渲染开头的分区同步（Kit 的 `render` 开头那段）：菜单跟着分区收、面板加载、
/// 首读快照。都带「只做一次」的标志。
fn sync_before_render(page: &mut SettingsPage, cx: &PageCx) {
    let results_open = page.browsing || !page.state.query.trim().is_empty();
    if results_open || page.state.active_section != SettingsSectionId::Network {
        page.state.proxy_type_open = false;
    }
    if results_open
        || page.state.active_section != SettingsSectionId::Translation
        || page.state.translation.engine != super::translation_state::TranslationEngine::Llm
    {
        page.state.translation_model_menu_open = false;
    }
    page.sync_agent_panel(
        !results_open && page.state.active_section == SettingsSectionId::Agents,
        cx,
    );
    if !results_open
        && page.state.active_section == SettingsSectionId::About
        && !page.about_requested
        && page.bridge.is_some()
        && page.state.about == AboutSnapshot::default()
    {
        super::actions::load_about(page, cx);
    }
    if results_open || page.state.active_section != SettingsSectionId::Storage {
        page.cancel_storage_preview();
    } else if !page.state.storage_requested
        && page.bridge.is_some()
        && !page.state.storage_loading
        && page.state.storage_busy.is_none()
    {
        page.request_storage(super::actions::storage::Operation::Load, cx);
    }
    storage::sync_storage_skeleton(
        page,
        !results_open && page.state.active_section == SettingsSectionId::Storage,
        cx,
    );
}

fn nav(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let mode = theme::mode().get();
    const HEIGHT: f32 = sections::NAV_ROW_H;
    const GAP: f32 = sections::NAV_ROW_GAP;
    let browsing = page.browsing || !page.state.query.trim().is_empty();
    let mut nav = view().flex().flex_col().gap(px(GAP)).w_full();
    if !browsing {
        // 选中框滑到当前分区那一行（Kit 的 `Glide`：200 ms、ease-in-out）。位移交给过渡去滑；
        // 系统开了「减少动态效果」时引擎不过渡、直接到位。
        nav = nav.child(
            view()
                .test_id("settings-nav-box")
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .translate_y(px(sections::nav_box_offset(page.state.active_section)))
                .w_full()
                .h(px(HEIGHT))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::PanelActive.color(mode))
                .transition_transform()
                .duration(crate::motion::DURATION_SM as f32)
                .ease_in_out(),
        );
    }
    for section in SETTINGS_SECTIONS {
        let selected = !browsing && section.id == page.state.active_section;
        let label = st(page.locale, section.label_key);
        let mut row = view()
            .test_id(section.dom_id)
            .cursor_pointer()
            .role(AccessibilityRole::Tab)
            .accessibility_state(AccessibilityState {
                selected,
                ..AccessibilityState::default()
            })
            .border_1()
            .border_color(transparent_black())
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
                view()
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
            .label(label.clone())
            .child(text(label.clone()));
        if selected {
            row = row.map(|el| crate::toolbar::focus_ring(el, mode));
            // reveal 任务的焦点跳转读它：选中项挂着句柄。
            if let Some(handle) = page.nav_focus {
                row = row.element_ref(&handle);
            }
        } else {
            row = row.hover(move |style| style.bg(Token::PanelHover.color(mode)));
        }
        let entry = section;
        nav = nav.child(
            row.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.choose_section(entry.id, entry.label_key, cx);
            })),
        );
    }
    view()
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .child(nav)
        .into_element()
}

fn search_field(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let mode = theme::mode().get();
    let focus = std::mem::take(&mut page.focus_search);
    let query = page.state.query.clone();
    let placeholder = i18n::t(page.locale, "common.search");
    let mut field = view()
        .test_id("settings-search")
        .h(px(32.0))
        .w_full()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .rounded(px(7.0))
        .text_size(px(13.0))
        .text_color(Token::FgMuted.color(mode))
        .child(crate::icons::icon("search", 15.0, Token::FgFaint.color(mode)))
        .child(
            controls::editor(
                page,
                cx,
                "settings-search-editor",
                &query,
                placeholder,
                |page, text, _cx| {
                    page.reveal_key = None;
                    page.browsing = false;
                    page.state.query = text;
                    page.reset_scroll();
                },
            )
            .on_submit(|page, cx| {
                if (page.browsing || !page.state.query.trim().is_empty())
                    && let Some(hit) = search_settings(page.locale, &page.state.query).first()
                {
                    page.choose_section(hit.section, &hit.key, cx);
                }
            })
            .code_size(13.0)
            .request_focus(focus)
            .into_element(),
        );
    if page.state.query.is_empty() {
        field = field.child(
            view()
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(4.0))
                .bg(Token::PanelActive.color(mode))
                .text_size(px(12.0))
                .text_color(Token::FgMuted.color(mode))
                .child(text("/")),
        );
    } else {
        field = field.child(
            view()
                .test_id("settings-search-clear")
                .label(i18n::t(page.locale, "common.clear").to_owned())
                .cursor_pointer()
                .p(px(4.0))
                .child(crate::icons::icon("x", 12.0, Token::FgMuted.color(mode)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.query.clear();
                    page.focus_search = true;
                    cx.notify();
                })),
        );
    }
    field.into_element()
}

fn results(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let mode = theme::mode().get();
    let matches = search_settings(page.locale, &page.state.query);
    let mut list = view()
        .test_id("settings-results")
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(3.0));
    if matches.is_empty() {
        list = list.child(
            view()
                .test_id("settings-search-empty")
                .p(px(12.0))
                .text_size(px(13.0))
                .text_color(Token::FgMuted.color(mode))
                .child(text(i18n::t(page.locale, "common.noResults").to_string())),
        );
    }
    for hit in matches {
        let section = hit.section;
        let key = hit.key.clone();
        let entry = &SETTINGS_SECTIONS[section as usize];
        let title = st(page.locale, &key);
        let name = st(page.locale, entry.label_key);
        list = list.child(
            view()
                .test_id(&format!("settings-result-{}", key))
                .label(format!("{name} / {title}"))
                .cursor_pointer()
                .hover(move |style| style.bg(Token::PanelHover.color(mode)))
                .h(px(36.0))
                .flex_shrink_0()
                .px(px(10.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(13.0))
                .text_color(Token::Fg.color(mode))
                .child(crate::icons::icon(
                    entry.icon,
                    15.0,
                    Token::FgMuted.color(mode),
                ))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(text(title.clone()).truncate()),
                )
                .children((key != entry.label_key).then(|| {
                    view()
                        .text_size(px(11.0))
                        .text_color(Token::FgFaint.color(mode))
                        .child(text(name.clone()))
                }))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.choose_section(section, &key, cx);
                })),
        );
    }
    list.into_element()
}

fn section_body(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let entry = page.active_section_entry();
    let body = view()
        .test_id("settings-section-body")
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .w_full()
        .max_w(px(SETTINGS_BODY_W))
        .label(st(page.locale, entry.subtitle_key));
    match page.state.active_section {
        SettingsSectionId::General => {
            body.child(preferences::general_body(page, cx)).into_element()
        }
        SettingsSectionId::Network => {
            body.child(preferences::network_body(page, cx)).into_element()
        }
        SettingsSectionId::Translation => body
            .child(translation::translation_body(page, cx))
            .into_element(),
        SettingsSectionId::Storage => {
            body.child(storage::storage_body(page, cx)).into_element()
        }
        SettingsSectionId::About => body.child(about::about_body(page, cx)).into_element(),
        SettingsSectionId::Agents => {
            body.child(agents::agents_body(page, cx)).into_element()
        }
    }
}
