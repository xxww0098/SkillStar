//! 项目工作区和项目列表。
mod jobs;
use std::rc::Rc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::{self, Locale};
use crate::pages::projects::bridge::ProjectsBridge;
use crate::pages::projects::dialogs::{
    ForgetCopyConfirm, PathDialogState, RemoveDialogState, open_change_path_dialog,
    open_register_dialog, open_remove_dialog,
};
use crate::pages::projects::flow;
use crate::pages::projects::model::ProjectEntry;
use crate::pages::projects::state::ProjectsState;
use crate::theme::{ThemeMode, Token};

/// 项目页。
#[derive(Default)]
pub struct ProjectsPage {
    state: ProjectsState,
    probe_visible: bool,
    candidates_epoch: u64,
    pub(super) registry_loading: bool,
    pub(super) candidates_dirty: bool,
    selecting: Option<u64>,
    rail_scroll: UniformListScrollHandle,
    rail_query: String,
    hosted: bool,
    pub(crate) page_active: bool,
    pub(super) picker_epoch: u64,
    pub(crate) locale: Locale,
    pub(crate) mode: ThemeMode,
    pub path_dialog: Option<PathDialogState>,
    pub remove_dialog: Option<RemoveDialogState>,
    pub forget_confirm: Option<ForgetCopyConfirm>,
    pub bridge: Option<Rc<dyn ProjectsBridge>>,
}

impl ProjectsPage {
    pub(crate) fn in_shell() -> Self {
        Self {
            hosted: true,
            ..Default::default()
        }
    }
    pub fn new(state: ProjectsState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    pub fn state(&self) -> &ProjectsState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut ProjectsState {
        &mut self.state
    }

    pub fn set_bridge(&mut self, bridge: Rc<dyn ProjectsBridge>) {
        self.bridge = Some(bridge);
    }

    pub fn open_change_path_dialog_for_selected(&mut self) {
        let Some(entry) = self.state.selected.clone() else {
            return;
        };
        self.path_dialog = open_change_path_dialog(&self.state, &entry);
    }

    pub fn open_remove_dialog_for_selected(&mut self) {
        let Some(entry) = self.state.selected.clone() else {
            return;
        };
        self.remove_dialog = open_remove_dialog(&self.state, &entry.name);
    }

    fn page_bar(&self, count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .min_h(px(crate::toolbar::PAGE_BAR_BAND_MIN_HEIGHT))
            .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
            .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
            .w_full()
            .flex_shrink_0()
            .pl(px(0.0))
            .child(
                crate::chrome::field::field(
                    cx,
                    "projects-search-editor",
                    &self.state.search_query,
                    i18n::t(self.locale, "projects.searchPlaceholder"),
                    |page, text, _| page.state.search_query = text,
                )
                .toolbar_search("projects-search", self.mode, self.locale)
                .test_support(),
            )
            .child(
                div()
                    .id("projects-count")
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Well.color(mode))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::Fg.color(mode))
                    .aria_label(count.to_string())
                    .child(crate::icons::icon(
                        "layers",
                        14.0,
                        if mode.is_light() {
                            Token::Accent.color(mode)
                        } else {
                            Token::AccentFg.color(mode)
                        },
                    ))
                    .child(count.to_string())
                    .test_support(),
            )
            .child(crate::caption::drag_space())
            .child(
                div()
                    .id("projects-register-btn")
                    .when(
                        self.state.mutation_blocked() || self.registry_loading,
                        |s| s.opacity(0.5),
                    )
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .bg(Token::Accent.color(mode))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::OnAccent.color(mode))
                    .child(crate::icons::icon(
                        "plus",
                        14.0,
                        Token::OnAccent.color(mode),
                    ))
                    .child(i18n::t(self.locale, "projects.registerProject").to_string())
                    .when(
                        !self.registry_loading && !self.state.mutation_blocked(),
                        |el| {
                            el.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                                this.path_dialog = open_register_dialog(&this.state);
                                cx.notify();
                            }))
                        },
                    )
                    .test_support(),
            )
    }

    fn rail(&self, indices: Vec<usize>, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        if !self.state.ready {
            let mut skeleton = div()
                .id("projects-rail-skeleton")
                .flex()
                .flex_col()
                .gap(px(6.0))
                .p(px(8.0))
                .w(px(288.))
                .flex_shrink_0();
            for index in 0..6 {
                skeleton = skeleton.child(
                    div()
                        .id(format!("proj-skel-{index}"))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(6.0))
                        .w_full()
                        .h(px(58.0))
                        .px(px(12.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Card.color(mode))
                        .flex_shrink_0()
                        .child(
                            div()
                                .id(format!("proj-skel-{index}-name"))
                                .w(px(96.0))
                                .h(px(14.0))
                                .rounded(px(6.0))
                                .bg(Token::Well.color(mode))
                                .test_support(),
                        )
                        .child(
                            div()
                                .id(format!("proj-skel-{index}-path"))
                                .w(px(144.0))
                                .h(px(12.0))
                                .rounded(px(6.0))
                                .opacity(0.5)
                                .bg(Token::Well.color(mode))
                                .test_support(),
                        )
                        .test_support(),
                );
            }
            return skeleton.test_support();
        }
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .w_full()
            .flex_1()
            .min_h(px(0.0));
        if indices.is_empty() {
            if self.state.projects.is_empty() {
                list = list
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("projects-rail-empty")
                            .relative()
                            .top(px(-4.5))
                            .flex()
                            .w_full()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .px(px(12.0))
                            .child(
                                div()
                                    .relative()
                                    .top(px(-4.5))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(56.0))
                                    .rounded(px(999.0))
                                    .bg(Token::Well.color(mode))
                                    .child(crate::icons::icon(
                                        "folder",
                                        28.0,
                                        Token::FgMuted.color(mode),
                                    )),
                            )
                            .child(
                                div()
                                    .relative()
                                    .top(px(-1.5))
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Token::Fg.color(mode))
                                    .child(i18n::t(self.locale, "projects.emptyTitle").to_string()),
                            )
                            .child(
                                div()
                                    .relative()
                                    .top(px(2.0))
                                    .max_w(px(220.0))
                                    .text_size(px(11.0))
                                    .line_height(px(13.5))
                                    .text_align(TextAlign::Center)
                                    .text_color(Token::FgMuted.color(mode))
                                    .child(i18n::t(self.locale, "projects.emptyDesc").to_string()),
                            )
                            .test_support(),
                    )
                    .child(div().flex_1());
            } else {
                list = list.child(div().flex_1()).child(
                    div()
                        .id("projects-rail-empty")
                        .flex()
                        .w_full()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .px(px(12.0))
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(mode))
                        .child(i18n::t(self.locale, "projects.noMatching").to_string())
                        .test_support(),
                );
                list = list.child(div().flex_1());
            }
        } else {
            let rows = uniform_list(
                "project-rows",
                indices.len(),
                cx.processor(move |page, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|index| {
                            let entry = page.state.projects.get(*indices.get(index)?)?;
                            Some(
                                div()
                                    .h(px(42.))
                                    .w_full()
                                    .pb(px(4.))
                                    .child(page.project_card(entry.clone(), index, cx)),
                            )
                        })
                        .collect()
                }),
            )
            .track_scroll(&self.rail_scroll)
            .size_full();
            list = list.child(rows);
        }
        div()
            .id("projects-rail")
            .flex_shrink_0()
            .w(px(288.0))
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(Token::Border.color(mode))
            .p(px(8.0))
            .pt(px(if self.state.projects.is_empty() {
                4.
            } else {
                8.
            }))
            .child(
                div()
                    .id("projects-rail-scroll")
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .child(list)
                    .test_support(),
            )
            .test_support()
    }

    fn project_card(
        &self,
        entry: ProjectEntry,
        index: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let mode = self.mode;
        let selected = self
            .state
            .selected
            .as_ref()
            .is_some_and(|current| current.name == entry.name);
        div()
            .id(SharedString::from(format!("project-card-{index}")))
            .flex()
            .items_center()
            .w_full()
            .flex_shrink_0()
            .gap(px(8.))
            .cursor_pointer()
            .px(px(12.))
            .py(px(10.))
            .rounded(px(12.))
            .border_1()
            .bg(if selected {
                Token::CardActive
            } else {
                Token::Card
            }
            .color(mode))
            .border_color(Token::Border.color(mode))
            .hover(move |style| {
                style.bg(if selected {
                    Token::CardActiveHover
                } else {
                    Token::CardHover
                }
                .color(mode))
            })
            .child(crate::icons::icon(
                if selected { "folderOpen" } else { "folder" },
                16.,
                if selected {
                    Token::AccentFg
                } else {
                    Token::FgMuted
                }
                .color(mode),
            ))
            .child(
                div()
                    .id(format!("proj-card-{}", entry.name))
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .id(format!("proj-name-{index}"))
                            .min_w(px(0.))
                            .max_w(relative(0.65))
                            .flex_shrink_0()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .text_color(Token::Fg.color(mode))
                            .when(selected, |name| name.font_weight(FontWeight::SEMIBOLD))
                            .aria_label(entry.name.clone())
                            .tooltip(crate::chrome::tip(entry.name.clone()))
                            .child(entry.name.clone())
                            .test_support(),
                    )
                    .child(
                        div()
                            .id(format!("proj-path-{index}"))
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .text_color(Token::FgMuted.color(mode))
                            .aria_label(entry.path.clone())
                            .tooltip(crate::chrome::tip(entry.path.clone()))
                            .child(entry.path.clone())
                            .test_support(),
                    )
                    .test_support(),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.choose_project(&entry, cx);
                cx.notify();
            }))
            .test_support()
    }

    fn detail(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        match &self.state.selected {
            Some(_) => super::detail::detail(
                &self.state,
                self.locale,
                mode,
                self.probe_visible,
                compact,
                cx,
            )
            .into_any_element(),
            None => div()
                .id("projects-select-hint")
                .relative()
                .top(px(-5.0))
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .px(px(24.0))
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(56.0))
                        .rounded(px(16.0))
                        .bg(Token::AccentSoft.color(mode))
                        .child(crate::icons::icon(
                            "briefcase",
                            28.0,
                            Token::AccentFg.color(mode),
                        )),
                )
                .child(
                    div()
                        .relative()
                        .top(px(2.0))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(Token::Fg.color(mode))
                        .child(i18n::t(self.locale, "projects.selectProjectTitle").to_string()),
                )
                .child(
                    div()
                        .relative()
                        .top(px(2.0))
                        .max_w(px(280.0))
                        .text_size(px(13.0))
                        .text_color(Token::FgMuted.color(mode))
                        .text_align(TextAlign::Center)
                        .child(i18n::t(self.locale, "projects.selectProjectDesc").to_string()),
                )
                .child(div().flex_1())
                .into_any_element(),
        }
    }
}

impl gpui_kit::EventEmitter<crate::toolbar::BarHeight> for ProjectsPage {}

impl Render for ProjectsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = crate::caption::right(window, cx);
        if self.rail_query != self.state.search_query {
            self.rail_query.clone_from(&self.state.search_query);
            self.rail_scroll
                .0
                .borrow()
                .base_handle
                .set_offset(Point::default());
        }
        let indices: Vec<_> =
            super::model::matching_indices(&self.state.projects, &self.state.search_query)
                .collect();
        crate::toolbar::page_root(cx)
            .size_full()
            .flex()
            .flex_col()
            .child(crate::caption::band(
                self.page_bar(indices.len(), cx),
                caption,
            ))
            .child(
                crate::chrome::workspace_pane(self.mode)
                    .id("projects-content")
                    .child(self.rail(indices, cx))
                    .child(self.detail(window.viewport_size().width < px(1000.), cx)),
            )
            .when(!self.hosted, |s| s.children(self.dialog_layer(cx)))
    }
}
