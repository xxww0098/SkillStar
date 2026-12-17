//! MCP 页视图。
//!
//! mcp-workbench / mcp-tabs（mcp-tab-managed / mcp-tab-store / mcp-tab-project / mcp-calls-tab）/
//! mcp-content / mcp-library-list（mcp-card-{name} / mcp-status-{name} / mcp-pause-{name}）/
//! mcp-library-skeleton / mcp-empty-state / mcp-store-* / mcp-project-view / mcp-calls-view。

use std::rc::Rc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::pages::mcp::bridge::McpBridge;
use crate::pages::mcp::calls_format::PERIODS;
use crate::pages::mcp::calls_state::CallsState;
use crate::pages::mcp::detail_helpers::header_subtitle;
use crate::pages::mcp::mcp_strings::ms;
use crate::pages::mcp::state_filters::{
    McpTab, SortOrder, StatusFilter, filtered_found, filtered_server_indices, paused_count,
};
use crate::pages::mcp::store_state::{StoreFilter, sort_project_snippets};
use crate::pages::mcp::types::{
    BackupEntry, CheckResult, FoundServer, McpAgentTarget, McpServerRecord, ProjectSnippet,
    StoreItem, SyncWarning,
};
use crate::theme::{ThemeMode, Token};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum McpModalKind {
    #[default]
    Editor,
    StoreInstall,
    ImportConflict,
    Backups,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditAddMode {
    #[default]
    Paste,
    Manual,
}

#[derive(Default)]
pub struct McpPageState {
    pub tab: McpTab,
    pub search: String,
    pub status_filter: StatusFilter,
    pub sort_order: SortOrder,
    pub servers: Vec<McpServerRecord>,
    pub agents: Vec<McpAgentTarget>,
    pub store_items: Vec<StoreItem>,
    pub store_width: crate::card_shell::BoardWidth,
    pub store_filter: StoreFilter,
    pub loading: bool,
    pub store_loading: bool,
    pub store_query: String,
    pub store_query_epoch: u64,
    pub store_online_error: Option<String>,
    pub selected: Option<String>,
    pub detail_dismissed: bool,
    pub more_open: bool,
    pub selection_mode: bool,
    pub calls: CallsState,
    pub expanded_servers: std::collections::BTreeSet<String>,
    pub expanded_failure: Option<(String, String, String)>,
    pub calls_port_open: bool,
    pub calls_port_text: String,
    pub calls_copied: bool,
    pub project_snippets: Vec<ProjectSnippet>,
    pub selected_project_agent: Option<String>,
    pub copied_snippet: Option<String>,
    pub copy_epoch: u64,
    pub endpoint_copied: bool,
    pub endpoint_copy_epoch: u64,
    pub modal: Option<McpModalKind>,
    pub modal_info: Option<String>,
    pub modal_error: Option<String>,
    pub add_mode: EditAddMode,
    pub store_request: super::types::StoreInstallRequest,
    pub store_error: Option<String>,
    pub store_installed_only: bool,
    pub editor: super::forms::EditorText,
    pub backups: Vec<BackupEntry>,
    pub warnings: Vec<SyncWarning>,
    pub warnings_expanded: bool,
    pub found: Vec<FoundServer>,
    pub found_open: bool,
    pub found_open_chosen: bool,
    pub store_online: bool,
    pub selected_names: std::collections::BTreeSet<String>,
    pub agent_query: String,
    pub agent_scope_installed: bool,
    pub editor_draft: McpServerRecord,
    pub editor_original: Option<String>,
    pub editor_error: Option<String>,
    pub probing: std::collections::BTreeSet<String>,
    pub probe_queue: std::collections::VecDeque<String>,
    pub probe_results: std::collections::BTreeMap<String, CheckResult>,
    pub conflict_agent: String,
    pub conflict_name: String,
}

#[derive(Default)]
pub struct McpPage {
    pub state: McpPageState,
    hosted: bool,
    pub(crate) page_active: bool,
    pub(super) store_delay: Option<Task<()>>,
    calls_timer: Option<Task<()>>,
    router_settle: Option<Task<()>>,
    pub(super) calls_copy_timer: Option<Task<()>>,
    pub locale: Locale,
    pub mode: ThemeMode,
    /// 真 MCP 域桥（`ShellView::new_bootstrapped` 经 `bridge::attach_mcp_bridge` 注入）。
    pub bridge: Option<Rc<dyn McpBridge>>,
}

mod agents;
mod calls;
mod catalog;
mod details;
mod discovery;
mod modals;
mod monitor;
mod server;
mod status;
mod store;
mod toolbar;
mod tools;

impl McpPageState {
    fn visible_server_indices(&self) -> Vec<usize> {
        filtered_server_indices(
            &self.servers,
            &self.search,
            self.sort_order,
            self.status_filter,
            paused_count(&self.servers),
        )
    }

    pub(super) fn select_server(&mut self, name: Option<String>) {
        self.endpoint_copied = false;
        self.detail_dismissed = name.is_none();
        self.selected = name;
        self.agent_query.clear();
    }

    pub(super) fn reconcile_servers(&mut self) {
        let names: Vec<_> = self.servers.iter().map(|s| s.name.clone()).collect();
        let next = super::state_filters::reconciled_selection(
            self.selected.as_deref(),
            &names,
            self.detail_dismissed,
        );
        if next != self.selected {
            self.endpoint_copied = false;
            self.selected = next;
            self.agent_query.clear();
        }
        self.selected_names.retain(|name| names.contains(name));
    }

    pub(super) fn matching_agents(&self) -> Vec<McpAgentTarget> {
        super::state_filters::filtered_agents(
            &self.agents,
            &self.servers,
            self.agent_scope_installed,
            &self.agent_query,
        )
    }
}

impl McpPage {
    pub(crate) fn in_shell() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    pub fn new(state: McpPageState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    /// 接上 MCP 域桥（产品入口由 `bridge::attach_mcp_bridge(page)` 注入）。
    pub fn set_bridge(&mut self, bridge: Rc<dyn McpBridge>) {
        self.bridge = Some(bridge);
    }

    pub fn active_snippet(&self) -> Option<&ProjectSnippet> {
        let installed: std::collections::BTreeSet<String> = self
            .state
            .agents
            .iter()
            .filter(|a| a.installed)
            .map(|a| a.id.clone())
            .collect();
        let sorted = sort_project_snippets(&self.state.project_snippets, &installed);
        match self.state.selected_project_agent.as_deref() {
            Some(agent) => sorted
                .iter()
                .find(|s| s.agent_id == agent)
                .or_else(|| sorted.first())
                .copied(),
            None => sorted.first().copied(),
        }
    }

    fn project_body(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.state.project_snippets.is_empty() {
            return div()
                .id("mcp-project-view")
                .flex()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .text_size(px(12.))
                .text_color(Token::FgMuted.color(self.mode))
                .child(crate::icons::icon(
                    "folder",
                    28.,
                    Token::FgMuted.color(self.mode),
                ))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(self.mode))
                        .child(ms(self.locale, "projectTitle")),
                )
                .child(ms(self.locale, "projectEmpty"))
                .child(
                    div()
                        .id("mcp-project-go-servers")
                        .cursor_pointer()
                        .rounded(px(8.))
                        .px(px(14.))
                        .py(px(8.))
                        .bg(Token::Accent.color(self.mode))
                        .text_color(Token::OnAccent.color(self.mode))
                        .child(ms(self.locale, "projectGoServersBtn"))
                        .on_click(cx.listener(|page, _, _, cx| {
                            page.select_tab(McpTab::Managed, cx);
                            cx.notify();
                        }))
                        .test_support(),
                )
                .test_support()
                .into_any_element();
        }
        let installed: std::collections::BTreeSet<String> = self
            .state
            .agents
            .iter()
            .filter(|a| a.installed)
            .map(|a| a.id.clone())
            .collect();
        let sorted = sort_project_snippets(&self.state.project_snippets, &installed);
        let active_agent = self.active_snippet().map(|s| s.agent_id.clone());
        let mut pills = div()
            .id("mcp-project-agents")
            .flex()
            .overflow_x_scroll()
            .flex_shrink_0()
            .gap(px(8.0));
        for snippet in &sorted {
            let agent = snippet.agent_id.clone();
            pills = pills.child(
                div()
                    .id(format!("mcp-project-agent-{agent}"))
                    .cursor_pointer()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(7.))
                    .h(px(34.))
                    .px(px(11.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(Token::Border.color(self.mode))
                    .bg(Token::Card.color(self.mode))
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(11.))
                    .when(active_agent.as_ref() == Some(&agent), |pill| {
                        pill.bg(Token::AccentSoft.color(self.mode))
                            .text_color(Token::AccentFg.color(self.mode))
                            .border_color(Token::AccentSoftEdge.color(self.mode))
                    })
                    .children(crate::agent_icons::agent_icon_image(
                        &agent,
                        self.mode.is_light(),
                        16.,
                        false,
                    ))
                    .child(snippet.agent_name.clone())
                    .when(installed.contains(&agent), |pill| {
                        pill.child(
                            div()
                                .size(px(6.))
                                .rounded_full()
                                .bg(Token::Ok.color(self.mode)),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.selected_project_agent = Some(agent.clone());
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        let mode = self.mode;
        let count = self
            .state
            .servers
            .iter()
            .filter(|server| !server.paused)
            .count();
        let mut root = div()
            .id("mcp-project-view")
            .flex()
            .flex_col()
            .gap(px(10.))
            .flex_1()
            .min_h(px(0.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ms(self.locale, "projectTitle"))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(Token::FgMuted.color(mode))
                            .rounded_full()
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .border_1()
                            .border_color(Token::BorderSoft.color(mode))
                            .px(px(8.))
                            .bg(Token::Well.color(mode))
                            .child(crate::pages::mcp::mcp_strings::msf(
                                self.locale,
                                "projectCountBadge",
                                &[("n", &count.to_string())],
                            )),
                    ),
            )
            .child(pills.test_support());
        if let Some(active) = self.active_snippet() {
            let mono = gpui_kit::component::Theme::global(cx)
                .mono_font_family
                .clone();
            let copied = self.state.copied_snippet == active_agent;
            let header = div()
                .flex()
                .items_center()
                .h(px(49.))
                .px(px(14.))
                .gap(px(8.))
                .flex_shrink_0()
                .border_b_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(crate::icons::icon(
                    "fileText",
                    14.,
                    Token::Accent.color(mode),
                ))
                .child(
                    div()
                        .id("mcp-project-path")
                        .min_w(px(0.))
                        .truncate()
                        .font_family(mono.clone())
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(active.rel_path.clone())
                        .test_support(),
                )
                .child(
                    div()
                        .id("mcp-project-format")
                        .flex_shrink_0()
                        .font_family(mono.clone())
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(Token::BorderSoft.color(mode))
                        .text_size(px(10.))
                        .line_height(px(12.))
                        .text_color(Token::FgMuted.color(mode))
                        .bg(Token::Well.color(mode))
                        .child(active.format.to_uppercase())
                        .test_support(),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .id("mcp-project-copy")
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(5.))
                        .h(px(28.))
                        .px(px(11.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .bg(if copied { Token::Ok } else { Token::Accent }.color(mode))
                        .when(!copied, |s| {
                            s.hover(move |s| s.bg(Token::AccentHover.color(mode)))
                        })
                        .text_color(Token::OnAccent.color(mode))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(crate::icons::icon(
                            if copied { "check" } else { "copy" },
                            12.,
                            Token::OnAccent.color(mode),
                        ))
                        .child(ms(
                            self.locale,
                            if copied {
                                "detailCopied"
                            } else {
                                "projectCopyBtn"
                            },
                        ))
                        .on_click(cx.listener(|page, _, _, cx| {
                            crate::pages::mcp::actions::copy_project_snippet(page, cx)
                        }))
                        .test_support(),
                );
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Card.color(mode))
                    .overflow_hidden()
                    .child(header)
                    .child(
                        div()
                            .id("mcp-project-code")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .bg(Token::Well.color(mode))
                            .p(px(14.))
                            .font_family(mono)
                            .text_size(px(11.))
                            .line_height(px(19.))
                            .child(active.content.clone())
                            .test_support(),
                    )
                    .child(
                        div()
                            .id("mcp-project-note")
                            .flex_shrink_0()
                            .border_t_1()
                            .border_color(Token::BorderSoft.color(mode))
                            .px(px(14.))
                            .py(px(8.))
                            .text_size(px(10.))
                            .line_height(px(13.))
                            .text_color(Token::FgMuted.color(mode))
                            .child(ms(self.locale, "projectSubtitle"))
                            .test_support(),
                    ),
            );
        }
        root.test_support().into_any_element()
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let pane = crate::chrome::workspace_pane(self.mode).id("mcp-content");
        let content = match self.state.tab {
            McpTab::Managed => pane
                .child(self.library(cx))
                .when(self.state.selected.is_some(), |el| {
                    el.child(crate::chrome::detail::track().child(self.detail_drawer(cx)))
                }),
            McpTab::Store => pane
                .px(px(crate::layout::PAGE_PAD))
                .child(self.store_body(cx)),
            McpTab::Project => pane
                .px(px(crate::layout::PAGE_PAD))
                .pt(px(14.))
                .pb(px(16.))
                .child(self.project_body(cx)),
            McpTab::Calls => pane.child(
                div()
                    .id("mcp-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .p(px(crate::layout::PAGE_PAD))
                    .pt(px(12.))
                    .overflow_y_scroll()
                    .child(self.calls_body(cx))
                    .test_support(),
            ),
        };
        content.test_support().into_any_element()
    }
}

impl gpui_kit::EventEmitter<crate::toolbar::BarHeight> for McpPage {}

impl Render for McpPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = crate::caption::right(window, cx);
        crate::toolbar::page_root(cx)
            .id("mcp-workbench")
            .size_full()
            .flex()
            .flex_col()
            .child(crate::caption::band(self.toolbar(window, cx), caption))
            .child(self.body(cx))
            .when(!self.hosted && self.state.modal.is_some(), |s| {
                s.child(self.modal_host(cx))
            })
            .test_support()
    }
}
