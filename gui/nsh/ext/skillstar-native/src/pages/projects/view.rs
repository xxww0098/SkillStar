//! 项目工作区和项目列表。
mod jobs;

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    chrome,
    i18n::{self, Locale},
    page::Cx,
    pages::projects::{
        bridge::ProjectsBridge,
        dialogs::{
            ForgetCopyConfirm, PathDialogState, RemoveDialogState, open_change_path_dialog,
            open_register_dialog, open_remove_dialog,
        },
        model::{ProjectEntry, matching_indices},
        state::ProjectsState,
    },
    theme::{ThemeMode, Token, mode},
    toolbar::{BAR_ICON, PageBarProps, page_bar, page_root},
};

/// 项目页的句柄。
pub(super) type PageCx = Cx<ProjectsPage>;

/// 项目页。
#[derive(Default)]
pub(crate) struct ProjectsPage {
    pub(super) state: ProjectsState,
    pub(super) probe_visible: bool,
    candidates_epoch: u64,
    pub(super) registry_loading: bool,
    pub(super) candidates_dirty: bool,
    selecting: Option<u64>,
    /// 项目列表（虚拟列表自己，不是它外面的滚动容器）：检索词变了把它滚回顶上。页面装进
    /// 壳的时候由 [`super::ProjectsHost::with`] 建好——句柄归建它那一刻所在的那一方，得在
    /// 页面的生命周期下建，不在 `Default` 里；也不能等第一次要它时再建：句柄要等一轮重画
    /// 才挂到节点上，连着打字时头几个字符的滚动命令发出去就没处去。
    rail: Option<ElementRef>,
    pub(super) page_active: bool,
    pub(super) picker_epoch: u64,
    pub(crate) locale: Locale,
    /// 顶栏量到的高度（[`page_bar`] 写）：壳给浮层让位的依据。
    pub(crate) bar_height: f32,
    /// ⌘F 交下来的那一次：下一轮重画把焦点放进搜索框，只管一轮。
    pub(crate) focus_search: bool,
    pub(super) path_dialog: Option<PathDialogState>,
    pub(super) remove_dialog: Option<RemoveDialogState>,
    pub(super) forget_confirm: Option<ForgetCopyConfirm>,
    pub(super) bridge: Option<Rc<dyn ProjectsBridge>>,
}

impl ProjectsPage {
    pub(crate) fn in_shell() -> Self {
        Self::default()
    }

    pub(super) fn state(&self) -> &ProjectsState {
        &self.state
    }

    pub(super) fn state_mut(&mut self) -> &mut ProjectsState {
        &mut self.state
    }

    pub(crate) fn set_bridge(&mut self, bridge: Rc<dyn ProjectsBridge>) {
        self.bridge = Some(bridge);
    }

    pub(super) fn open_change_path_dialog_for_selected(&mut self) {
        let Some(entry) = self.state.selected.clone() else {
            return;
        };
        self.path_dialog = open_change_path_dialog(&self.state, &entry);
    }

    pub(super) fn open_remove_dialog_for_selected(&mut self) {
        let Some(entry) = self.state.selected.clone() else {
            return;
        };
        self.remove_dialog = open_remove_dialog(&self.state, &entry.name);
    }

    /// 把项目列表滚回顶上。命令发给列表自己，不发给它外面的滚动容器：列表是虚拟的，
    /// 行数一变它会把「原来在视口最前面的那一行」留在原地（nsh 的滚动锚定，按行号算），
    /// 发给滚动容器的滚动先被它盖掉；发给列表的滚动排在锚定之后、取代它（nsh 的
    /// `viewport: parent` 约定）。检索后列表停在底下而不是顶上，就是这么来的。
    fn scroll_rail_to_top(&mut self) {
        if let Some(rail) = &self.rail {
            rail.scroll_to_offset(px(0.0), false);
        }
    }

    /// 页面装进壳的时候建列表的句柄（[`Self::rail`]）：在页面的生命周期下跑，归页面。
    pub(super) fn make_rail_handle(&mut self) {
        if self.rail.is_none() {
            self.rail = Some(element_ref());
        }
    }
}

/// 项目页的视图：顶栏，工作区面板（左边项目列表，右边详情）。
///
/// `focus_search`：这一轮重画把焦点交给搜索框（⌘F）。
pub(super) fn root(page: &ProjectsPage, cx: &PageCx, focus_search: bool) -> AnyElement {
    let theme = mode().get();
    let indices: Vec<usize> =
        matching_indices(&page.state.projects, &page.state.search_query).collect();
    // 窄窗口里详情收成紧凑排法。
    let compact = window().width.0 < 1000.0;
    page_root()
        .child(page_bar(
            PageBarProps {
                drag_id: Some("projects".into()),
                search: Some(search(page, cx, focus_search)),
                actions: vec![
                    count_pill(indices.len(), theme).into_element(),
                    register(page, theme, cx).into_element(),
                ],
                ..PageBarProps::default()
            },
            theme,
            cx,
            |page| &mut page.bar_height,
        ))
        .child(
            chrome::workspace_pane(theme)
                .test_id("projects-content")
                .child(rail(page, &indices, theme, cx))
                .child(detail(page, compact, theme, cx)),
        )
        .into_element()
}

fn search(page: &ProjectsPage, cx: &PageCx, focus: bool) -> AnyElement {
    chrome::field::field(
        cx,
        "projects-search-editor",
        &page.state.search_query,
        i18n::t(page.locale, "projects.searchPlaceholder"),
        |page, text, _cx| {
            if page.state.search_query != text {
                page.scroll_rail_to_top();
            }
            page.state.search_query = text;
        },
    )
    .request_focus(focus)
    .toolbar_search("projects-search", mode().get(), page.locale)
    .into_element()
}

/// 项目数的读数胶囊。
fn count_pill(count: usize, theme: ThemeMode) -> View {
    let count = count.to_string();
    let icon = if theme.is_light() {
        Token::Accent
    } else {
        Token::AccentFg
    }
    .color(theme);
    view()
        .test_id("projects-count")
        .label(count.clone())
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::Fg.color(theme))
        .child(crate::icons::icon("layers", BAR_ICON, icon))
        .child(text(count))
}

/// 「注册项目」：有改动没保存、或注册表还在读的时候灰着。
fn register(page: &ProjectsPage, theme: ThemeMode, cx: &PageCx) -> View {
    let blocked = page.state.mutation_blocked() || page.registry_loading;
    let label = i18n::t(page.locale, "projects.registerProject").to_string();
    let mut button = view()
        .test_id("projects-register-btn")
        .role(AccessibilityRole::Button)
        .label(label.clone())
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .bg(Token::Accent.color(theme))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::OnAccent.color(theme));
    if blocked {
        button = button.opacity(0.5);
    } else {
        button = button
            .cursor_pointer()
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                page.path_dialog = open_register_dialog(&page.state);
                cx.notify();
            }));
    }
    button
        .child(crate::icons::icon(
            "plus",
            BAR_ICON,
            Token::OnAccent.color(theme),
        ))
        .child(text(label))
}

fn rail(page: &ProjectsPage, indices: &[usize], theme: ThemeMode, cx: &PageCx) -> AnyElement {
    let no_projects = page.state.projects.is_empty();
    let rail = view()
        .test_id("projects-rail")
        .flex_shrink_0()
        .w(px(288.0))
        .h_full()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(Token::Border.color(theme))
        .p(px(8.0))
        .pt(px(if no_projects { 4.0 } else { 8.0 }));
    if !page.state.ready {
        return rail.child(skeleton(theme)).into_element();
    }
    if indices.is_empty() {
        return rail
            .child(
                view()
                    .test_id("projects-rail-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .child(rail_empty(page.locale, theme, no_projects)),
            )
            .into_element();
    }
    let scroller = crate::chrome::scroller()
        .test_id("projects-rail-scroll")
        .flex_1()
        .min_h(px(0.0))
        .w_full();
    // 列表是虚拟的（Kit 的 `uniform_list`）：只搭视口附近的行，检索时每敲一个字重画一轮
    // 也不用把全部卡片重搭一遍。行数据这一轮先拍一份快照，行闭包里只读快照；格子的内容
    // 只建一次，下标在 `dynamic` 里读（手册 §3.1 的 `uniform_list` 行）。
    let rows: Vec<Option<(ProjectEntry, bool)>> = indices
        .iter()
        .map(|at| {
            let entry = page.state.projects.get(*at)?;
            let selected = page.state
                .selected
                .as_ref()
                .is_some_and(|current| current.name == entry.name);
            Some((entry.clone(), selected))
        })
        .collect();
    let count = rows.len();
    let rows = Rc::new(rows);
    let row_cx = cx.clone();
    let card_list = list(count, move |at: Position| {
        let rows = rows.clone();
        let row_cx = row_cx.clone();
        dynamic(move || {
            let index = at.index();
            view()
                .h(px(42.0))
                .w_full()
                .pb(px(4.0))
                .child(match &rows[index] {
                    Some((entry, selected)) => project_card(entry, index, *selected, theme, &row_cx),
                    None => view().into_element(),
                })
        })
    })
    .estimated_item_size(px(42.0))
    .viewport(ListViewport::Parent);
    let card_list = match page.rail {
        Some(handle) => card_list.element_ref(&handle),
        None => card_list,
    };
    rail.child(
        scroller.child(view().flex().flex_col().w_full().child(card_list)),
    )
    .into_element()
}

/// 注册表还没读回来时的占位。
fn skeleton(theme: ThemeMode) -> View {
    let mut skeleton = view()
        .test_id("projects-rail-skeleton")
        .flex()
        .flex_col()
        .gap(px(6.0))
        .w_full();
    for index in 0..6 {
        skeleton = skeleton.child(
            view()
                .test_id(&format!("proj-skel-{index}"))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(6.0))
                .w_full()
                .h(px(58.0))
                .px(px(12.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .bg(Token::Card.color(theme))
                .flex_shrink_0()
                .child(
                    view()
                        .test_id(&format!("proj-skel-{index}-name"))
                        .w(px(96.0))
                        .h(px(14.0))
                        .rounded(px(6.0))
                        .bg(Token::Well.color(theme)),
                )
                .child(
                    view()
                        .test_id(&format!("proj-skel-{index}-path"))
                        .w(px(144.0))
                        .h(px(12.0))
                        .rounded(px(6.0))
                        .opacity(0.5)
                        .bg(Token::Well.color(theme)),
                ),
        );
    }
    skeleton
}

/// 列表里一行都没有：还没注册过项目，或者检索词筛掉了全部。
fn rail_empty(locale: Locale, theme: ThemeMode, no_projects: bool) -> AnyElement {
    let mut empty = view()
        .test_id("projects-rail-empty")
        .flex()
        .w_full()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(12.0));
    if no_projects {
        empty = empty
            .gap(px(6.0))
            .child(
                view()
                    .relative()
                    .top(px(-4.5))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(56.0))
                    .rounded(px(999.0))
                    .bg(Token::Well.color(theme))
                    .child(crate::icons::icon(
                        "folder",
                        28.0,
                        Token::FgMuted.color(theme),
                    )),
            )
            .child(
                view().relative().top(px(-1.5)).child(
                    text(i18n::t(locale, "projects.emptyTitle").to_string())
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(theme)),
                ),
            )
            .child(
                view().relative().top(px(2.0)).max_w(px(220.0)).child(
                    text(i18n::t(locale, "projects.emptyDesc").to_string())
                        .text_size(px(11.0))
                        .line_height(px(13.5))
                        .text_center()
                        .text_color(Token::FgMuted.color(theme)),
                ),
            );
    } else {
        empty = empty.child(
            text(i18n::t(locale, "projects.noMatching").to_string())
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(theme)),
        );
    }
    empty.into_element()
}

/// 一行项目：名字、路径，选中的那张换底色和打开的文件夹。
fn project_card(
    entry: &ProjectEntry,
    index: usize,
    selected: bool,
    theme: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let entry = entry.clone();
    let (name, path) = (entry.name.clone(), entry.path.clone());
    // 一行、尾部省略要写在文字上（写在包着它的 view 上不管用）：长名字折了行会把卡片撑高。
    let mut title = text(name.clone())
        .truncate()
        .text_size(px(13.0))
        .line_height(px(16.0))
        .text_color(Token::Fg.color(theme));
    if selected {
        title = title.font_weight(FontWeight::SEMIBOLD);
    }
    view()
        .test_id(&format!("project-card-{index}"))
        .label(name.clone())
        .flex()
        .items_center()
        .w_full()
        .flex_shrink_0()
        .gap(px(8.0))
        .cursor_pointer()
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(12.0))
        .border_1()
        .bg(if selected {
            Token::CardActive
        } else {
            Token::Card
        }
        .color(theme))
        .border_color(Token::Border.color(theme))
        .hover(move |style| {
            style.bg(
                if selected {
                    Token::CardActiveHover
                } else {
                    Token::CardHover
                }
                .color(theme),
            )
        })
        .child(crate::icons::icon(
            if selected { "folderOpen" } else { "folder" },
            16.0,
            if selected {
                Token::AccentFg
            } else {
                Token::FgMuted
            }
            .color(theme),
        ))
        .child(
            view()
                .test_id(&format!("proj-card-{name}"))
                .flex()
                .items_center()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    view()
                        .test_id(&format!("proj-name-{index}"))
                        .label(name.clone())
                        .tooltip(chrome::tip(name.clone()))
                        .min_w(px(0.0))
                        .max_w(relative(0.65))
                        .flex_shrink_0()
                        .child(title),
                )
                .child(
                    view()
                        .test_id(&format!("proj-path-{index}"))
                        .label(path.clone())
                        .tooltip(chrome::tip(path.clone()))
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            text(path.clone())
                                .truncate()
                                .text_size(px(11.0))
                                .line_height(px(15.0))
                                .text_color(Token::FgMuted.color(theme)),
                        ),
                ),
        )
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.choose_project(&entry, cx);
            cx.notify();
        }))
        .into_element()
}

/// 右半边：选了项目是详情，没选是提示。
fn detail(page: &ProjectsPage, compact: bool, theme: ThemeMode, cx: &PageCx) -> AnyElement {
    if page.state.selected.is_some() {
        return super::detail::detail(page, theme, compact, cx);
    }
    let mut column = view().flex_1().min_w(px(0.0)).h_full().flex().flex_col().items_center().gap(px(6.0)).px(px(24.0)).child(view().flex_1());
    column = column
        .child(
            view()
                .flex()
                .items_center()
                .justify_center()
                .size(px(56.0))
                .rounded(px(16.0))
                .bg(Token::AccentSoft.color(theme))
                .child(crate::icons::icon(
                    "briefcase",
                    28.0,
                    Token::AccentFg.color(theme),
                )),
        )
        .child(
            view()
                .test_id("projects-select-hint")
                .relative()
                .top(px(2.0))
                .child(
                    text(i18n::t(page.locale, "projects.selectProjectTitle").to_string())
                        .text_size(px(17.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(Token::Fg.color(theme)),
                ),
        )
        .child(
            view().relative().top(px(2.0)).max_w(px(280.0)).child(
                text(i18n::t(page.locale, "projects.selectProjectDesc").to_string())
                    .text_size(px(13.0))
                    .text_color(Token::FgMuted.color(theme))
                    .text_center(),
            ),
        )
        .child(view().flex_1());
    column.into_element()
}
