//! MCP 页各页签与抽屉的视图件。每个文件一个区域：`toolbar` 顶栏、`catalog` 服务列表
//! 与商店骨架、`server` 服务行、`details` 详情抽屉（`agents` 智能体、`tools` 工具）、
//! `discovery` 同步提醒 / 发现条 / 批量胶囊、`store` 商店卡、`status` 路由器状态条、
//! `calls` 监控页签、`monitor` 读数卡片与定时器。

pub(super) mod agents;
pub(super) mod calls;
pub(super) mod catalog;
pub(super) mod details;
pub(super) mod discovery;
pub(super) mod monitor;
pub(super) mod server;
pub(super) mod status;
pub(super) mod store;
pub(super) mod toolbar;
pub(super) mod tools;

use nsh_core::{AccessibilityState, Checked};

/// 勾选类控件的无障碍状态（Kit 的 `aria_toggled`）。
pub(super) fn toggled(on: bool) -> AccessibilityState {
    AccessibilityState {
        checked: Some(if on {
            Checked::True
        } else {
            Checked::False
        }),
        ..AccessibilityState::default()
    }
}

/// 选中类控件的无障碍状态（Kit 的 `aria_selected`）。
pub(super) fn selected_state(on: bool) -> AccessibilityState {
    AccessibilityState {
        selected: on,
        ..AccessibilityState::default()
    }
}

/// 展开 / 折叠类控件的无障碍状态（Kit 的 `aria_expanded`）。
pub(super) fn expanded_state(on: bool) -> AccessibilityState {
    AccessibilityState {
        expanded: Some(on),
        ..AccessibilityState::default()
    }
}

// MCP 页的页面状态与渲染入口。
//
// 页面状态是 [`McpPage`]（Kit 的 `McpPageState` 原样搬来，加上壳要的 `locale` /
// `bar_height` / `focus_search` 和域桥）。Kit 里 `Option<Task<()>>` 形态的定时器
// （商店搜索防抖、监控 20s 刷新、路由器落定复查）在 nsh 换成代数门：nsh 的任务不随
// 句柄 drop 而取消，重排时把代数加一，旧任务醒来比对代数自己退出。
//
// 各页签的渲染在 `view/`，弹窗在 `dialog_view`，动作接线在 `actions`。

use std::{collections::BTreeSet, rc::Rc};

use nsh_core::prelude::*;

use crate::{
    card_shell,
    i18n::Locale,
    pages::mcp::{
        bridge::McpBridge,
        calls_state::CallsState,
        mcp_strings::{ms, msf},
        state_filters::{
            McpTab, SortOrder, StatusFilter, filtered_server_indices, paused_count,
        },
        store_state::{StoreFilter, sort_project_snippets},
        types::{
            BackupEntry, CheckResult, FoundServer, McpAgentTarget, McpServerRecord, ProjectSnippet,
            StoreItem, SyncWarning,
        },
    },
    theme::{ThemeMode, Token},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum McpModalKind {
    #[default]
    Editor,
    StoreInstall,
    ImportConflict,
    Backups,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EditAddMode {
    #[default]
    Paste,
    Manual,
}

#[derive(Clone, Default)]
pub(crate) struct McpPageState {
    pub tab: McpTab,
    pub search: String,
    pub status_filter: StatusFilter,
    pub sort_order: SortOrder,
    pub servers: Vec<McpServerRecord>,
    pub agents: Vec<McpAgentTarget>,
    pub store_items: Vec<StoreItem>,
    pub store_width: card_shell::BoardWidth,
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
    pub expanded_servers: BTreeSet<String>,
    pub expanded_failure: Option<(String, String, String)>,
    pub calls_port_open: bool,
    pub calls_port_text: String,
    pub calls_copied: bool,
    /// 端点复制反馈的代数：URL 一变就 +1，旧收回定时器醒来发现过期退出。
    pub calls_copy_epoch: u64,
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
    pub selected_names: BTreeSet<String>,
    pub agent_query: String,
    pub agent_scope_installed: bool,
    pub editor_draft: McpServerRecord,
    pub editor_original: Option<String>,
    pub editor_error: Option<String>,
    pub probing: BTreeSet<String>,
    pub probe_queue: std::collections::VecDeque<String>,
    pub probe_results: std::collections::BTreeMap<String, CheckResult>,
    pub conflict_agent: String,
    pub conflict_name: String,
}

impl McpPageState {
    pub(crate) fn visible_server_indices(&self) -> Vec<usize> {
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

/// MCP 页。
#[derive(Default)]
pub(crate) struct McpPage {
    pub state: McpPageState,
    /// 批量胶囊挂上来的那一下入场（淡入 + 从下方升起）。
    pub(crate) batch_entrance: crate::motion::Entrance,
    pub(crate) page_active: bool,
    pub(crate) locale: Locale,
    /// 顶栏量到的高度（[`crate::toolbar::page_bar`] 写）：壳给浮层让位的依据。
    pub(crate) bar_height: f32,
    /// ⌘F 交下来的那一次：下一轮重画把焦点放进搜索框，只管一轮。
    pub(crate) focus_search: bool,
    /// 真 MCP 域桥（产品入口由 [`real_bridge::install_mcp_bridge`] 注入）。
    pub(crate) bridge: Option<Rc<dyn McpBridge>>,
    /// 首次激活已经把快照读过一遍：之后不再重复读（Kit 在建页时同步读）。只有
    /// [`real_bridge::install_mcp_bridge`] 装的真桥才置位（测试替身的台账由测试自备）。
    snapshot_loaded: bool,
    /// 真桥标记：第一次激活读一次快照。
    pub(crate) load_on_activate: bool,
    /// 商店搜索的防抖代数：改查询串就 +1，旧定时器醒来发现过期自己退出。
    pub(in crate::pages::mcp) store_debounce_epoch: u64,
    /// 骨架屏延时门：商店列表为空、第一次查询在飞时 `true`，超过
    /// [`crate::delayed_flag::APPEAR_MS`] 才亮骨架（Kit 的 `store_delay`）。
    pub(super) store_delay: bool,
    pub(in crate::pages::mcp) store_delay_epoch: u64,
    /// 监控 20s 刷新循环的代数：停掉就 +1，循环醒来发现过期退出（Kit 的 `calls_timer`）。
    pub(in crate::pages::mcp) calls_timer_epoch: u64,
    pub(in crate::pages::mcp) calls_timer_running: bool,
    /// 路由器落定复查的代数：再保存一次就让旧的 4s 定时器过期（Kit 的 `router_settle`）。
    pub(in crate::pages::mcp) router_settle_epoch: u64,
}

/// MCP 页的句柄。
pub(crate) type PageCx = crate::page::Cx<McpPage>;

impl McpPage {
    /// 壳里的 MCP 页：真实域桥由 [`real_bridge::install_mcp_bridge`] 装（壳建页之后）。
    pub(crate) fn in_shell() -> Self {
        Self {
            state: McpPageState {
                agent_scope_installed: true,
                ..McpPageState::default()
            },
            ..Self::default()
        }
    }

    /// 接上 MCP 域桥。
    pub(crate) fn set_bridge(&mut self, bridge: Rc<dyn McpBridge>) {
        self.bridge = Some(bridge);
    }

    /// 页面上的桥调用：worker 桥走阻塞线程（[`crate::domain_task::run`]），同步桥在
    /// 页面上直接跑（测试替身）。Kit 的动作在界面线程上同步调域接口；nsh 的红线是
    /// 阻塞的域调用不进界面线程，真桥都带 worker，所以产品路径全部走后台。
    pub(super) fn dispatch<T: Send + 'static>(
        &mut self,
        cx: &PageCx,
        work: impl FnOnce(&dyn McpBridge) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<T, String>, &PageCx) + 'static,
    ) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || work(worker.as_ref()), done);
        } else {
            done(self, work(bridge.as_ref()), cx);
            cx.notify();
        }
    }

    /// 页面不在前台：停监控刷新；回到前台：第一次读快照，之后把缺的监控读数补上
    /// （Kit 的 `set_page_active` + 建页时的 `load_mcp_state`）。
    pub(crate) fn set_page_active(&mut self, active: bool, cx: &PageCx) {
        self.page_active = active;
        self.sync_calls_timer(cx);
        if active {
            if !self.snapshot_loaded && self.load_on_activate {
                self.snapshot_loaded = true;
                super::real_data::load_initial_state(self, cx);
            }
            self.ensure_monitor(cx);
        }
        cx.notify();
    }

    pub(crate) fn active_snippet(&self) -> Option<&ProjectSnippet> {
        let installed: BTreeSet<String> = self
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

    /// MCP 页的视图：顶栏（页签 + 各页签的控件），工作区面板（当前页签的正文）。
    ///
    /// `focus_search`：这一轮重画把焦点交给服务检索框（⌘F）。
    pub(crate) fn root(page: &McpPage, cx: &PageCx, focus_search: bool) -> AnyElement {
        let mode = crate::theme::mode().get();
        crate::toolbar::page_root()
            .test_id("mcp-workbench")
            .child(toolbar::page_bar(page, cx, focus_search, mode))
            .child(body(page, cx, mode))
            .into_element()
    }
}

/// 批量胶囊入场的那一下（Kit 的 `mcp-batch-entrance`）：200 ms 从下方 14 pt 升到位（三次方的
/// ease-out），前 160 ms 线性淡入到全不透明。
const BATCH_ENTRANCE: crate::motion::Rise = crate::motion::Rise {
    drop: 14.0,
    ms: crate::motion::DURATION_SM as f32,
    fade_ms: crate::motion::DURATION_SM_OUT as f32,
    ease: Easing::Bezier(0.215, 0.61, 0.355, 1.0),
};

fn body(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    // 批量胶囊只在「服务」页签、多选态下在屏上：从不在到在的那一轮播入场（Kit 挂载时播一次）。
    page.batch_entrance.shown(
        matches!(page.state.tab, McpTab::Managed) && page.state.selection_mode,
        BATCH_ENTRANCE,
    );
    let pane = crate::chrome::workspace_pane(mode).test_id("mcp-content");
    let content = match page.state.tab {
        McpTab::Managed => {
            let mut pane = pane.child(catalog::library(page, cx, mode));
            if page.state.selected.is_some() {
                pane = pane.child(
                    crate::chrome::detail::track().child(details::detail_drawer(
                        page, cx, mode,
                    )),
                );
            }
            pane
        }
        McpTab::Store => pane
            .px(px(crate::layout::PAGE_PAD))
            .child(catalog::store_body(page, cx, mode)),
        McpTab::Project => pane
            .px(px(crate::layout::PAGE_PAD))
            .pt(px(14.))
            .pb(px(16.))
            .child(project_body(page, cx, mode)),
        McpTab::Calls => pane.child(
            crate::chrome::scroller()
                .test_id("mcp-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .p(px(crate::layout::PAGE_PAD))
                .pt(px(12.))
                .child(calls::calls_body(page, cx)),
        ),
    };
    content.into_element()
}

/// 「项目」页签：客户端胶囊栏 + 当前客户端的配置片段预览。
fn project_body(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    if page.state.project_snippets.is_empty() {
        return view()
            .test_id("mcp-project-view")
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .text_size(px(12.))
            .text_color(Token::FgMuted.color(mode))
            .child(crate::icons::icon(
                "folder",
                28.,
                Token::FgMuted.color(mode),
            ))
            .child(
                text(ms(page.locale, "projectTitle"))
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Fg.color(mode)),
            )
            .child(text(ms(page.locale, "projectEmpty")))
            .child(
                view()
                    .test_id("mcp-project-go-servers")
                    .cursor_pointer()
                    .rounded(px(8.))
                    .px(px(14.))
                    .py(px(8.))
                    .bg(Token::Accent.color(mode))
                    .text_color(Token::OnAccent.color(mode))
                    .child(text(ms(page.locale, "projectGoServersBtn")))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.select_tab(McpTab::Managed, cx);
                        cx.notify();
                    })),
            )
            .into_element();
    }
    let installed: BTreeSet<String> = page
        .state
        .agents
        .iter()
        .filter(|a| a.installed)
        .map(|a| a.id.clone())
        .collect();
    let sorted = sort_project_snippets(&page.state.project_snippets, &installed);
    let active_agent = page.active_snippet().map(|s| s.agent_id.clone());
    let mut pills_row = view().flex().flex_row().flex_shrink_0().gap(px(8.0));
    for snippet in &sorted {
        let agent = snippet.agent_id.clone();
        let active = active_agent.as_ref() == Some(&agent);
        let mut pill = view()
            .test_id(&format!("mcp-project-agent-{agent}"))
            .key(format!("mcp-project-agent-{agent}"))
            .cursor_pointer()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(7.))
            .h(px(34.))
            .px(px(11.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Card.color(mode))
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(11.));
        if active {
            pill = pill
                .bg(Token::AccentSoft.color(mode))
                .text_color(Token::AccentFg.color(mode))
                .border_color(Token::AccentSoftEdge.color(mode));
        }
        pill = pill
            .child(crate::agent_icons::agent_icon_image(
                &agent,
                mode.is_light(),
                16.,
                false,
            ))
            .child(text(snippet.agent_name.clone()));
        if installed.contains(&agent) {
            pill = pill.child(
                view()
                    .size(px(6.))
                    .rounded_full()
                    .bg(Token::Ok.color(mode)),
            );
        }
        pills_row = pills_row.child(
            pill.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state.selected_project_agent = Some(agent.clone());
                cx.notify();
            })),
        );
    }
    let count = page
        .state
        .servers
        .iter()
        .filter(|server| !server.paused)
        .count();
    let mut root = view()
        .test_id("mcp-project-view")
        .flex()
        .flex_col()
        .gap(px(10.))
        .flex_1()
        .min_h(px(0.))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(ms(page.locale, "projectTitle")))
                .child(
                    view()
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
                        .child(text(msf(
                            page.locale,
                            "projectCountBadge",
                            &[("n", &count.to_string())],
                        ))),
                ),
        )
        .child(
            crate::chrome::scroller()
                .horizontal()
                .test_id("mcp-project-agents")
                .flex_shrink_0()
                .w_full()
                .child(pills_row.into_element()),
        );
    if let Some(active) = page.active_snippet() {
        let copied = page.state.copied_snippet == active_agent;
        let header = view()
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
                view()
                    .test_id("mcp-project-path")
                    .min_w(px(0.))
                    .flex_1()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(active.rel_path.clone()).truncate()),
            )
            .child(
                view()
                    .test_id("mcp-project-format")
                    .flex_shrink_0()
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .text_size(px(10.))
                    .line_height(px(12.))
                    .text_color(Token::FgMuted.color(mode))
                    .bg(Token::Well.color(mode))
                    .child(text(active.format.to_uppercase())),
            )
            .child(view().flex_1())
            .child(
                view()
                    .test_id("mcp-project-copy")
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(5.))
                    .h(px(28.))
                    .px(px(11.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .bg(if copied {
                        Token::Ok
                    } else {
                        Token::Accent
                    }
                    .color(mode))
                    .text_color(Token::OnAccent.color(mode))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(move |s| {
                        s.bg(
                            if !copied {
                                Token::AccentHover
                            } else {
                                Token::Accent
                            }
                            .color(mode),
                        )
                    })
                    .child(crate::icons::icon(
                        if copied { "check" } else { "copy" },
                        12.,
                        Token::OnAccent.color(mode),
                    ))
                    .child(text(ms(
                        page.locale,
                        if copied {
                            "detailCopied"
                        } else {
                            "projectCopyBtn"
                        },
                    )))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.copy_project_snippet(cx);
                    })),
            );
        root = root.child(
            view()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .rounded(px(14.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::Card.color(mode))
                .overflow_hidden()
                .child(header.into_element())
                .child(
                    crate::chrome::scroller()
                        .test_id("mcp-project-code")
                        .flex_1()
                        .min_h(px(0.))
                        .bg(Token::Well.color(mode))
                        .p(px(14.))
                        .text_size(px(11.))
                        .line_height(px(19.))
                        .child(text(active.content.clone())),
                )
                .child(
                    view()
                        .test_id("mcp-project-note")
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(Token::BorderSoft.color(mode))
                        .px(px(14.))
                        .py(px(8.))
                        .text_size(px(10.))
                        .line_height(px(13.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(ms(page.locale, "projectSubtitle"))),
                ),
        );
    }
    root.into_element()
}

// 顶栏与各页签正文在各文件里：`view/toolbar.rs`（页签与顶栏）、`view/catalog.rs`
// （服务列表与商店）、`view/details.rs`（详情抽屉）、`view/calls.rs` +
// `view/monitor.rs`（监控）、`view/store.rs`（商店卡片）、`view/discovery.rs`
// （提醒条、发现条、批量胶囊）、`view/status.rs`（路由器状态条）、`view/server.rs`、
// `view/agents.rs`、`view/tools.rs`、`view/modals.rs`（弹窗卡片）。
