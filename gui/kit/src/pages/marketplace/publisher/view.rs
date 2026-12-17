//! 发布者详情页视图。
//!
//! pd-page / pd-back-btn / pd-crumb-publisher / pd-search / pd-sync-btn / pd-none /
//! pd-hero / pd-scroll / pd-skeletons / pd-empty / pub-repo-row-{repo} / mk-card-{name}。

use crate::pages::marketplace::view::{MarketplacePage, RepositoryChange};
use std::rc::Rc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::layout::{CARD_GAP, PAGE_PAD, SKILL_SCROLL_PT, TOOLBAR_H};
use crate::pages::marketplace::bridge::MarketplaceBridge;
use crate::pages::marketplace::market_strings::{mt, mtf};
use crate::pages::marketplace::progress::{Job, Jobs};
use crate::pages::marketplace::publisher::read_side::{
    HeroCounts, PublisherRepoRow, PublisherState, active_scope, filter_repos, hero_counts,
    matching_skill_indices,
};
use crate::pages::marketplace::types::{SnapshotErrorInfo, SnapshotStatusTag, format_installs};
use crate::theme::{ThemeMode, Token};

mod repos;
mod sync;
#[derive(Default)]
pub struct PublisherPage {
    pub(crate) jobs: Option<Entity<Jobs>>,
    pub board_scroll: crate::scroll_top::BoardScroll,
    width: crate::card_shell::BoardWidth,
    skeleton_timer: Option<(u64, Task<()>)>,
    skeleton_ready: bool,
    state: PublisherState,
    error_expanded: bool,
    auto: super::super::load::AutoRefresh,
    pub(crate) active: bool,
    watch: Option<sync::DescriptionWatch>,
    repository: Option<(Entity<MarketplacePage>, Subscription)>,
    pub(crate) locale: Locale,
    pub(crate) mode: ThemeMode,
    bridge: Option<Rc<dyn MarketplaceBridge>>,
    bus: Option<Entity<crate::events::ShellEventBus>>,
}

impl PublisherPage {
    pub fn new(state: PublisherState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    pub fn state(&self) -> &PublisherState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut PublisherState {
        &mut self.state
    }

    pub(crate) fn reset_translations(&mut self, cx: &mut Context<Self>) {
        if let Some((page, _)) = &self.repository {
            page.update(cx, |page, cx| page.reset_translations(cx));
        }
    }
    pub(crate) fn set_bus(&mut self, bus: Entity<crate::events::ShellEventBus>) {
        self.bus = Some(bus);
    }

    pub(crate) fn open_publisher(&mut self, name: &str, live: bool, cx: &mut Context<Self>) {
        self.repository = None;
        self.watch = None;
        self.error_expanded = false;
        self.state.snapshot_error = None;
        self.state.snapshot_error_info = None;
        self.state.snapshot_status = SnapshotStatusTag::Unknown;
        self.board_scroll.reset();
        self.state.open(Some(name));
        self.state.loading_skills = false;
        self.state.started = live;
        if live {
            self.set_bridge(super::super::bridge::real_bridge());
            self.reload(cx);
        }
        cx.notify();
    }

    pub(crate) fn refresh_installed(&mut self, cx: &mut Context<Self>) {
        if self.state.active_repo.is_some() {
            self.reload(cx);
        }
    }
    fn back(&mut self, cx: &mut Context<Self>) {
        self.board_scroll.reset();
        self.repository = None;
        self.watch = None;
        self.error_expanded = false;
        self.state.snapshot_error = None;
        self.state.snapshot_error_info = None;
        self.state.snapshot_status = SnapshotStatusTag::Unknown;
        if self.state.go_up() {
            self.reload(cx);
        } else {
            self.state.open(None);
            if let Some(bus) = &self.bus {
                bus.update(cx, |_, cx| {
                    cx.emit(crate::events::ShellEvent::SelectPage(
                        crate::nav::PageId::Marketplace,
                    ))
                });
            }
        }
        cx.notify();
    }

    /// 接上市集域桥：`pd-sync-btn` 的 `sync_scope` 走 `sync_marketplace_scope`。
    pub fn set_bridge(&mut self, bridge: Rc<dyn MarketplaceBridge>) {
        self.bridge = Some(bridge);
    }

    fn page_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.state.publisher_name.clone().unwrap_or_default();
        let refresh_hint = mt(self.locale, "common.refresh");
        let placeholder = mtf(
            self.locale,
            "publisherDetail.searchPlaceholder",
            &[("name", name.as_str())],
        );
        let active_repo = self.state.active_repo.clone();
        let hover = Token::CardHover.color(self.mode);
        let mut bar = div()
            .id("publisher-toolbar-drag")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .w_full()
            .flex_shrink_0()
            .min_h(px(TOOLBAR_H))
            .flex_wrap()
            .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
            .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
            .child(
                div()
                    .id("pd-back-btn")
                    .cursor_pointer()
                    .flex_shrink_0()
                    .hover(move |s| s.bg(hover))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(8.0))
                    .rounded(px(10.0))
                    .child(crate::icons::icon(
                        "arrowLeft",
                        16.0,
                        Token::FgMuted.color(self.mode),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(mt(self.locale, "publisherDetail.back")),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.back(cx);
                    }))
                    .test_support(),
            )
            .child(
                div()
                    .id("pd-crumb-publisher")
                    .cursor_pointer()
                    .min_w(px(0.))
                    .hover(move |s| s.bg(hover))
                    .flex()
                    .items_center()
                    .h(px(32.0))
                    .px(px(4.0))
                    .rounded(px(10.0))
                    .text_size(px(13.0))
                    .text_color(
                        if active_repo.is_some() {
                            Token::FgMuted
                        } else {
                            Token::Fg
                        }
                        .color(self.mode),
                    )
                    .child(div().min_w(px(0.)).truncate().child(name.clone()))
                    .tooltip(move |window, cx| {
                        component::tooltip::Tooltip::new(name.clone()).build(window, cx)
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.back(cx)))
                    .test_support(),
            );
        if let Some(repo) = active_repo {
            bar = bar
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .child("/"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Token::Fg.color(self.mode))
                        .id("pd-crumb-repo")
                        .child(repo.clone())
                        .min_w(px(0.))
                        .truncate()
                        .font_family(component::Theme::global(cx).mono_font_family.clone())
                        .tooltip(move |window, cx| {
                            component::tooltip::Tooltip::new(repo.clone()).build(window, cx)
                        })
                        .test_support(),
                );
        }
        bar.child(
            div()
                .w(px(1.0))
                .mx(px(4.))
                .h(px(18.0))
                .bg(Token::BorderSoft.color(self.mode)),
        )
        .child(
            crate::chrome::field::field(
                cx,
                "pd-search-editor",
                &self.state.query,
                placeholder,
                |page, text, _| {
                    page.state.on_search_input(&text);
                },
            )
            .toolbar_search("pd-search", self.mode, self.locale)
            .test_support(),
        )
        .child(crate::caption::drag_space())
        .child(
            div()
                .id("pd-sync-btn")
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .aria_label(refresh_hint.clone())
                .tooltip(move |window, cx| {
                    component::tooltip::Tooltip::new(refresh_hint.clone()).build(window, cx)
                })
                .flex()
                .items_center()
                .justify_center()
                .size(px(32.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Border.color(self.mode))
                .child(if self.state.refreshing {
                    crate::icons::spin(
                        "snapshot-spin".into(),
                        "refresh",
                        14.,
                        Token::Accent.color(self.mode),
                        cx,
                    )
                } else {
                    crate::icons::icon("refresh", 14., Token::FgMuted.color(self.mode))
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.sync_current_scope(cx);
                    cx.notify();
                }))
                .test_support(),
        )
    }

    fn hero(&self) -> PublisherHero {
        let pending =
            self.state.repos.is_empty() && (self.waiting() || self.state.snapshot_error.is_some());
        PublisherHero {
            name: self.state.publisher_name.clone().unwrap_or_default(),
            counts: (!pending).then(|| hero_counts(None, &self.state.repos)),
            locale: self.locale,
            mode: self.mode,
        }
    }

    fn prepare_repository(&mut self, cx: &mut Context<Self>) {
        if self.state.active_repo.is_none() {
            self.repository = None;
            return;
        }
        let hero = self.hero();
        let (page, _) = self.repository.get_or_insert_with(|| {
            let page = cx.new(|_| {
                MarketplacePage::new(crate::pages::marketplace::read_side::ReadSideState {
                    selected: self.state.selected.clone(),
                    ..Default::default()
                })
            });
            // 渲染可能早于通知回调，直接消费事件携带的值，避免读回覆盖后的快照。
            let subscription = cx.subscribe(&page, |publisher, _, event: &RepositoryChange, cx| {
                match event {
                    RepositoryChange::Selection(selected) => {
                        publisher.state.selected.clone_from(selected)
                    }
                    RepositoryChange::Installed { name, installed } => {
                        publisher.state.note_installed(name, *installed)
                    }
                }
                cx.notify();
            });
            (page, subscription)
        });
        page.update(cx, |page, _| {
            let rows: Vec<_> =
                matching_skill_indices(&self.state.skills, &self.state.query).collect();
            if rows.is_empty() {
                page.board_scroll.reset();
            }
            page.repository = Some(RepositoryBoard { hero, rows });
            page.jobs.clone_from(&self.jobs);
            page.mode = self.mode;
            page.locale = self.locale;
            if let Some(bridge) = &self.bridge {
                page.set_bridge(bridge.clone());
            }
            if let Some(bus) = &self.bus {
                page.set_bus(bus.clone());
            }
            let state = page.state_mut();
            state.started = self.state.started;
            state.loading = false;
            state.query.clone_from(&self.state.query);
            state.skills.clone_from(&self.state.skills);
            state.selected = crate::pages::marketplace::read_side::retain_selection(
                state.selected.take(),
                &state.skills,
            );
        });
    }

    fn waiting(&self) -> bool {
        let (loading, empty) = if self.state.active_repo.is_some() {
            (self.state.loading_skills, self.state.skills.is_empty())
        } else {
            (self.state.loading_repos, self.state.repos.is_empty())
        };
        empty && (loading || self.state.snapshot_status == SnapshotStatusTag::Seeding)
    }

    fn sync_skeleton(&mut self, cx: &mut Context<Self>) {
        let epoch = self.state.load_epoch;
        if !self.waiting() || self.state.snapshot_status == SnapshotStatusTag::Seeding {
            self.skeleton_timer = None;
            self.skeleton_ready = false;
        } else if self
            .skeleton_timer
            .as_ref()
            .is_none_or(|(load, _)| *load != epoch)
        {
            self.skeleton_ready = false;
            let timer = cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(
                        crate::delayed_flag::APPEAR_MS,
                    ))
                    .await;
                // 页面已关闭时无需再展示占位。
                view.update(cx, |page, cx| {
                    if page.state.load_epoch == epoch && page.waiting() {
                        page.skeleton_ready = true;
                        cx.notify();
                    }
                })
                .ok();
            });
            self.skeleton_timer = Some((epoch, timer));
        }
    }

    fn board(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.waiting() {
            if !self.skeleton_ready && self.state.snapshot_status != SnapshotStatusTag::Seeding {
                return div().flex_1().into_any_element();
            }
            return super::super::skeleton::Grid::Publisher.render(
                &self.width,
                self.mode,
                false,
                cx,
            );
        }
        if let Some((page, _)) = &self.repository {
            return page.clone().into_any_element();
        }
        self.repo_list(cx)
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut root = crate::chrome::workspace_pane(self.mode)
            .id("publisher-content")
            .flex_col();
        if self.state.publisher_name.is_none() {
            root = root.child(
                div()
                    .id("pd-none")
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(12.0))
                    .py(px(80.0))
                    .flex_1()
                    .child(crate::icons::icon(
                        "package",
                        32.0,
                        Token::FgMuted.color(self.mode),
                    ))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(mt(self.locale, "publisherDetail.noneSelected")),
                    )
                    .test_support(),
            );
            return root.test_support().into_any_element();
        }
        if let Some(error) = &self.state.snapshot_error {
            let info =
                self.state
                    .snapshot_error_info
                    .clone()
                    .unwrap_or_else(|| SnapshotErrorInfo {
                        kind: SnapshotStatusTag::RemoteError,
                        scope: active_scope(
                            self.state.publisher_name.as_deref(),
                            self.state.active_repo.as_deref(),
                        )
                        .unwrap_or_default(),
                        detail: error.clone(),
                    });
            let banner = crate::pages::marketplace::view::SnapshotBanner {
                prefix: "pd",
                mode: self.mode,
                locale: self.locale,
                open: self.error_expanded,
                refreshing: self.state.refreshing,
            };
            root = root.child(
                div()
                    .id("pd-error")
                    .child(banner.element(
                        &info,
                        cx,
                        |page| page.error_expanded = !page.error_expanded,
                        Self::sync_current_scope,
                    ))
                    .test_support(),
            );
        }
        let embedded = self.repository.is_some() && !self.waiting();
        root.when(!embedded, |root| {
            root.child(self.hero().header().pb(px(12.)))
        })
        .child(self.board(cx))
        .test_support()
        .into_any_element()
    }
}

impl gpui_kit::EventEmitter<crate::toolbar::BarHeight> for PublisherPage {}

impl Render for PublisherPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = crate::caption::right(window, cx);
        self.sync_skeleton(cx);
        self.prepare_repository(cx);
        crate::toolbar::page_root(cx)
            .id("pd-page")
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .child(crate::caption::band(self.page_bar(cx), caption))
            .child(self.content(cx))
            .test_support()
    }
}

/// 仓库技能和仓库列表共用这张信息卡。详情打开时它只占左栏。
struct PublisherHero {
    name: String,
    counts: Option<HeroCounts>,
    mode: ThemeMode,
    locale: Locale,
}

impl PublisherHero {
    fn header(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .px(px(PAGE_PAD))
            .pt(px(SKILL_SCROLL_PT))
            .child(self.card())
    }

    fn stat(&self, glyph: &'static str, label: String) -> AnyElement {
        div()
            .id(format!("pd-stat-{glyph}"))
            .aria_label(label.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .child(crate::icons::icon(
                glyph,
                13.0,
                Token::FgMuted.color(self.mode),
            ))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .child(label),
            )
            .test_support()
            .into_any_element()
    }

    fn card(&self) -> impl IntoElement {
        let name = self.name.clone();
        let count = |value: f64| {
            if self.counts.is_some() {
                (value as i64).to_string()
            } else {
                "—".to_string()
            }
        };
        let counts = self.counts.unwrap_or_default();
        let repos_count = count(counts.repos);
        let skills_count = count(counts.skills);
        let installs_count = format_installs(counts.installs);
        let repos_label = mtf(
            self.locale,
            "marketplace.repositoriesCount",
            &[("count", repos_count.as_str())],
        );
        let skills_label = mtf(
            self.locale,
            "marketplace.skillsTotal",
            &[("count", skills_count.as_str())],
        );
        let installs_label = mtf(
            self.locale,
            "marketplace.installsCount",
            &[("count", installs_count.as_str())],
        );
        div()
            .id("pd-hero")
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .p(px(16.0))
            .rounded(px(16.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .flex_shrink_0()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(16.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(crate::repo_avatar::repo_avatar_element(
                        Some(name.as_str()),
                        false,
                        false,
                        56.0,
                        16.0,
                        self.mode,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .relative()
                                    .top(px(1.5))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(Token::Fg.color(self.mode))
                                            .min_w(px(0.))
                                            .truncate()
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(2.0))
                                            .flex_shrink_0()
                                            .px(px(8.0))
                                            .py(px(2.0))
                                            .rounded(px(999.0))
                                            .bg(Token::OkBg.color(self.mode))
                                            .border_1()
                                            .border_color(Token::OkBorder.color(self.mode))
                                            .child(crate::icons::icon(
                                                "badgeCheck",
                                                12.0,
                                                Token::Ok.color(self.mode),
                                            ))
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(Token::Ok.color(self.mode))
                                                    .child(mt(
                                                        self.locale,
                                                        "publisherDetail.official",
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .relative()
                                    .top(px(-3.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(16.0))
                                    .flex_wrap()
                                    .child(self.stat("folder", repos_label))
                                    .child(self.stat("package", skills_label))
                                    .when(counts.installs > 0.0, |this| {
                                        this.child(self.stat("download", installs_label))
                                    }),
                            ),
                    ),
            )
            .test_support()
    }
}

fn empty_block(mode: ThemeMode, glyph: &'static str, label: String) -> AnyElement {
    div()
        .id("pd-empty")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.0))
        .py(px(64.0))
        .px(px(PAGE_PAD))
        .child(crate::icons::icon(glyph, 32.0, Token::FgMuted.color(mode)))
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::BOLD)
                .text_color(Token::Fg.color(mode))
                .child(label),
        )
        .test_support()
        .into_any_element()
}

pub(in crate::pages::marketplace) struct RepositoryBoard {
    hero: PublisherHero,
    pub(in crate::pages::marketplace) rows: Vec<usize>,
}

impl RepositoryBoard {
    pub(in crate::pages::marketplace) fn header(&self) -> Div {
        // 有行时首行的上间距由滚动区提供。
        self.hero
            .header()
            .when(self.rows.is_empty(), |header| header.pb(px(12.)))
    }
    pub(in crate::pages::marketplace) fn empty(&self, searching: bool) -> AnyElement {
        let key = if searching {
            "publisherDetail.noMatch"
        } else {
            "publisherDetail.noSkills"
        };
        empty_block(self.hero.mode, "package", mt(self.hero.locale, key))
    }
}
