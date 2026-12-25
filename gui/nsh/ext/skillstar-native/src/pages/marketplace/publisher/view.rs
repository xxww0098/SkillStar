//! 发布者详情页视图。
//!
//! 静态骨架 = 顶栏区域（[`page_bar`]）+ 工作区面板（主题样式走绑定）里的两块并排
//! 区域：发布者自己的内容（横幅、主卡、仓库清单、占位）和下钻仓库的市场板面
//! （[`crate::pages::marketplace::view::MarketplacePage::embedded`]）。板面的状态由
//! [`PublisherPage::sync_board`] 在发布者的各个变更点上同步，不在渲染里改状态。

use std::rc::Rc;

use nsh_core::prelude::*;
use nsh_core::geometry::px;

use crate::i18n::Locale;
use crate::layout::{CARD_GAP, PAGE_PAD, SKILL_SCROLL_PT};
use crate::page::Cx;
use crate::pages::marketplace::bridge::MarketplaceBridge;
use crate::pages::marketplace::load;
use crate::pages::marketplace::market_strings::{mt, mtf};
use crate::pages::marketplace::progress::SharedJobs;
use crate::pages::marketplace::publisher::read_side::{
    HeroCounts, PublisherState, hero_counts,
};
use crate::pages::marketplace::types::{SnapshotErrorInfo, SnapshotStatusTag, format_installs};
use crate::pages::marketplace::view::{MarketplacePage, RepositoryChange};
use crate::scroll_top::BoardScroll;
use crate::theme::Token;

mod repos;
mod sync;

pub(crate) struct PublisherPage {
    pub(crate) jobs: SharedJobs,
    pub(crate) board_scroll: BoardScroll,
    pub(in crate::pages::marketplace) width: crate::card_shell::BoardWidth,
    /// 占位计时排给哪一轮装载（代数即取消：装载变了旧计时自己发现过期）。
    pub(in crate::pages::marketplace) skeleton_epoch: Option<u64>,
    pub(in crate::pages::marketplace) skeleton_ready: bool,
    pub(in crate::pages::marketplace) state: PublisherState,
    pub(in crate::pages::marketplace) error_expanded: bool,
    pub(in crate::pages::marketplace) auto: load::AutoRefresh,
    pub(crate) active: bool,
    watch: Option<sync::DescriptionWatch>,
    /// 下钻仓库用的市场板面（子状态，共用失效信号）。
    pub(crate) board: Cx<MarketplacePage>,
    /// 仓库上下文的代数：换发布者 / 换仓库时 +1，板面据此重置这次打开的状态。
    pub(in crate::pages::marketplace) board_epoch: u64,
    pub(crate) locale: Locale,
    pub(crate) bar_height: f32,
    pub(in crate::pages::marketplace) bridge: Option<Rc<dyn MarketplaceBridge>>,
}

impl Default for PublisherPage {
    /// 板面先给一块游离占位（`Cx` 没有默认值）；壳建页的组件体里
    /// [`Self::attach_board`] 马上换成接在页面下的真板面，占位不会活到被读。
    fn default() -> Self {
        Self {
            jobs: SharedJobs::default(),
            board_scroll: BoardScroll::default(),
            width: crate::card_shell::BoardWidth::default(),
            skeleton_epoch: None,
            skeleton_ready: false,
            state: PublisherState::default(),
            error_expanded: false,
            auto: load::AutoRefresh::default(),
            active: false,
            watch: None,
            board: Cx::detached(MarketplacePage::default()),
            board_epoch: 0,
            locale: Locale::default(),
            bar_height: 0.0,
            bridge: None,
        }
    }
}

impl PublisherPage {
    /// 壳建页：只定制任务簿记，其余走 [`Default`]（板面随后 `attach_board` 接上）。
    pub(crate) fn with_jobs(jobs: SharedJobs) -> Self {
        Self {
            jobs,
            ..Self::default()
        }
    }

    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn new(state: PublisherState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub(crate) fn state(&self) -> &PublisherState {
        &self.state
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub(crate) fn state_mut(&mut self) -> &mut PublisherState {
        &mut self.state
    }

    /// 壳建页（组件体）时把板面接成子状态并接上仓库回调。
    pub(crate) fn attach_board(page: &Cx<Self>) {
        let board = page.child(MarketplacePage::default());
        let pub_cx = page.clone();
        board.update(|board| {
            board.repository_listener = Some(Rc::new(move |change| {
                pub_cx.with(|page, cx| {
                    page.on_repository_change(change);
                    cx.notify();
                });
            }));
        });
        page.update(|page| page.board = board);
    }

    pub(crate) fn reset_translations(&mut self, cx: &Cx<Self>) {
        let board = self.board.clone();
        board.with(|board, cx| board.reset_translations(cx));
        cx.notify();
    }

    pub(crate) fn set_bridge(&mut self, bridge: Rc<dyn MarketplaceBridge>) {
        self.bridge = Some(bridge);
    }

    pub(crate) fn open_publisher(&mut self, name: &str, live: bool, cx: &Cx<Self>) {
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
            // 桥在壳建这一页时已经挂上（`PublisherHost::new`），这里不再换成真桥：
            // 测试挂的是假桥，首读经它答（Kit 在这里换成真桥，下钻读的是真数据）。
            self.reload(cx);
        }
        self.board_epoch = self.board_epoch.wrapping_add(1);
        self.sync_board(cx);
        cx.notify();
    }

    pub(crate) fn refresh_installed(&mut self, cx: &Cx<Self>) {
        if self.state.active_repo.is_some() {
            self.reload(cx);
        }
    }

    fn back(&mut self, cx: &Cx<Self>) {
        self.board_scroll.reset();
        self.watch = None;
        self.error_expanded = false;
        self.state.snapshot_error = None;
        self.state.snapshot_error_info = None;
        self.state.snapshot_status = SnapshotStatusTag::Unknown;
        if self.state.go_up() {
            self.board_epoch = self.board_epoch.wrapping_add(1);
            self.reload(cx);
        } else {
            self.state.open(None);
            cx.emit(crate::events::ShellEvent::SelectPage(crate::nav::PageId::Marketplace));
        }
        self.sync_board(cx);
        cx.notify();
    }

    /// 板面回调：仓库里选择或安装结果落回发布者的状态。
    fn on_repository_change(&mut self, change: RepositoryChange) {
        match change {
            RepositoryChange::Selection(selected) => self.state.selected = selected,
            RepositoryChange::Installed { name, installed } => {
                self.state.note_installed(&name, installed)
            }
        }
    }

    /// 把仓库上下文同步进板面（Kit 的 prepare_repository，改为事件驱动）。
    pub(crate) fn sync_board(&mut self, cx: &Cx<Self>) {
        let board = self.board.clone();
        let embedded = self.state.active_repo.clone();
        let changed_context = self.board_epoch != board.read(|b| b.synced_epoch);
        board.with(|board, _cx| {
            if changed_context {
                board.synced_epoch = self.board_epoch;
                board.repository = None;
                board.detail = Default::default();
                board.detail_skeleton = None;
                board.skill_md = None;
                board.translate = Default::default();
                board.board_scroll.reset();
            }
            match &embedded {
                None => {
                    board.repository = None;
                }
                Some(_source) => {
                    let hero = self.hero();
                    let rows: Vec<usize> =
                        crate::pages::marketplace::publisher::read_side::matching_skill_indices(
                            &self.state.skills,
                            &self.state.query,
                        )
                        .collect();
                    if rows.is_empty() {
                        board.board_scroll.reset();
                    }
                    board.repository = Some(RepositoryBoard { hero, rows });
                    board.jobs = self.jobs.clone();
                    board.locale = self.locale;
                    board.bridge = self.bridge.clone();
                    let state = &mut board.state;
                    state.started = self.state.started;
                    state.loading = false;
                    state.query.clone_from(&self.state.query);
                    state.skills.clone_from(&self.state.skills);
                    if changed_context {
                        state.selected = self.state.selected.clone();
                    }
                    state.selected = crate::pages::marketplace::read_side::retain_selection(
                        state.selected.take(),
                        &state.skills,
                    );
                }
            }
        });
        // 仓库清单被筛空（或清空）了：下一次进页面从顶上开始。
        if self.state.active_repo.is_none()
            && crate::pages::marketplace::publisher::read_side::filter_repos(
                &self.state.repos,
                &self.state.query,
            )
            .is_empty()
        {
            self.board_scroll.reset();
        }
        cx.notify();
    }

    fn waiting(&self) -> bool {
        let (loading, empty) = if self.state.active_repo.is_some() {
            (self.state.loading_skills, self.state.skills.is_empty())
        } else {
            (self.state.loading_repos, self.state.repos.is_empty())
        };
        empty && (loading || self.state.snapshot_status == SnapshotStatusTag::Seeding)
    }

    /// 占位只给空数据等 300ms 的装载（Kit 渲染期跑，这里挪到各变更点）。
    pub(crate) fn sync_skeleton(&mut self, cx: &Cx<Self>) {
        let epoch = self.state.load_epoch;
        if !self.waiting() || self.state.snapshot_status == SnapshotStatusTag::Seeding {
            self.skeleton_epoch = None;
            self.skeleton_ready = false;
        } else if self.skeleton_epoch != Some(epoch) {
            self.skeleton_ready = false;
            self.skeleton_epoch = Some(epoch);
            cx.spawn_with(|cx| async move {
                timer(std::time::Duration::from_millis(
                    crate::delayed_flag::APPEAR_MS,
                ))
                .await;
                // 页面已关闭或换了个装载时无需再展示占位。
                cx.with(|page, cx| {
                    if page.skeleton_epoch == Some(epoch) && page.waiting() {
                        page.skeleton_ready = true;
                        cx.notify();
                    }
                });
            });
        }
    }

    fn hero(&self) -> PublisherHero {
        let pending = self.state.repos.is_empty()
            && (self.waiting() || self.state.snapshot_error.is_some());
        PublisherHero {
            name: self.state.publisher_name.clone().unwrap_or_default(),
            counts: (!pending).then(|| hero_counts(None, &self.state.repos)),
            locale: self.locale,
        }
    }

    /// 面板第一块区域：快照错误横幅；没有错误时是一块零高度占位。
    /// 面板壳（主题样式）和第三块下钻板面在 [`crate::pages::marketplace::host`] 的骨架里。
    pub(crate) fn banner(page: &PublisherPage, cx: &Cx<Self>) -> AnyElement {
        let Some(error) = &page.state.snapshot_error else {
            return view().into_element();
        };
        let info = page.state.snapshot_error_info.clone().unwrap_or_else(|| {
            SnapshotErrorInfo {
                kind: SnapshotStatusTag::RemoteError,
                scope: crate::pages::marketplace::publisher::read_side::active_scope(
                    page.state.publisher_name.as_deref(),
                    page.state.active_repo.as_deref(),
                )
                .unwrap_or_default(),
                detail: error.clone(),
            }
        });
        let banner = crate::pages::marketplace::view::SnapshotBanner {
            prefix: "pd",
            locale: page.locale,
            open: page.error_expanded,
            refreshing: page.state.refreshing,
        };
        view()
            .test_id("pd-error")
            .child(banner.element(
                &info,
                cx,
                |page: &mut Self| page.error_expanded = !page.error_expanded,
                Self::sync_current_scope,
            ))
            .into_element()
    }

    /// 面板第二块区域：发布者自己的内容——没选发布者的占位、主卡加仓库清单（或装载
    /// 占位）；下钻进仓库时只剩主卡，技能清单交给第三块板面区域。
    pub(crate) fn body(page: &PublisherPage, cx: &Cx<Self>) -> AnyElement {
        let theme = crate::theme::mode().get();
        // Kit 的 content 把这些子块直接挂在面板的 flex_col 下；这里多一层 body
        // 包装，伸缩要自己带上：有内容（占位/主卡+清单）时 flex_1 撑满，给
        // 仓库清单的滚动壳高度；下钻时 body 是空的，保持 hug 不占板面的地。
        let mut body = view().flex().flex_col().min_h(px(0.)).min_w(px(0.));
        if page.state.publisher_name.is_none() {
            return body
                .flex_1()
                .child(
                    view()
                        .test_id("pd-none")
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(12.0))
                        .py(px(80.0))
                        .flex_1()
                        .child(crate::icons::icon("package", 32.0, Token::FgMuted.color(theme)))
                        .child(
                            text(mt(page.locale, "publisherDetail.noneSelected"))
                                .text_size(px(13.0))
                                .text_color(Token::FgMuted.color(theme)),
                        ),
                )
                .into_element();
        }
        let embedded = page.state.active_repo.is_some() && !page.waiting();
        if !embedded {
            body = body.flex_1().child(
                page.hero()
                    .header()
                    .pb(px(12.))
                    .into_element(),
            );
            if page.waiting() {
                if !page.skeleton_ready && page.state.snapshot_status != SnapshotStatusTag::Seeding
                {
                    body = body.child(view().flex_1());
                } else {
                    body = body.child(super::super::skeleton::Grid::Publisher.render(
                        &page.width,
                        false,
                        cx,
                    ));
                }
            } else {
                body = body.child(page.repo_list(cx));
            }
        }
        body.into_element()
    }

    /// 顶栏（静态骨架里的那块区域）。
    pub(crate) fn page_bar(page: &PublisherPage, cx: &Cx<Self>) -> AnyElement {
        let theme = crate::theme::mode().get();
        let name = page.state.publisher_name.clone().unwrap_or_default();
        let refresh_hint = mt(page.locale, "common.refresh");
        let placeholder = mtf(
            page.locale,
            "publisherDetail.searchPlaceholder",
            &[("name", name.as_str())],
        );
        let active_repo = page.state.active_repo.clone();
        let hover = Token::CardHover.color(theme);
        let mut extras = vec![
            view()
                .test_id("pd-back-btn")
                .role(AccessibilityRole::Button)
                .label(mt(page.locale, "publisherDetail.back"))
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
                .child(crate::icons::icon("arrowLeft", 16.0, Token::FgMuted.color(theme)))
                .child(
                    text(mt(page.locale, "publisherDetail.back"))
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(theme)),
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| page.back(cx)))
                .into_element(),
            view()
                .test_id("pd-crumb-publisher")
                .role(AccessibilityRole::Button)
                .cursor_pointer()
                .min_w(px(0.))
                .hover(move |s| s.bg(hover))
                .flex()
                .items_center()
                .h(px(32.0))
                .px(px(4.0))
                .rounded(px(10.0))
                .text_size(px(13.0))
                .text_color(if active_repo.is_some() {
                    Token::FgMuted.color(theme)
                } else {
                    Token::Fg.color(theme)
                })
                .tooltip(crate::chrome::tip(name.clone()))
                .child(
                    text(name.clone())
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(13.0)),
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| page.back(cx)))
                .into_element(),
        ];
        if let Some(repo) = &active_repo {
            extras.push(
                text("/")
                    .text_size(px(13.0))
                    .text_color(Token::FgMuted.color(theme))
                    .into_element(),
            );
            extras.push(
                text(repo.clone())
                    .test_id("pd-crumb-repo")
                    .min_w(px(0.))
                    .truncate()
                    .font_family(super::MONO_FONT)
                    .text_size(px(13.0))
                    .text_color(Token::Fg.color(theme))
                    .tooltip(crate::chrome::tip(repo.clone()))
                    .into_element(),
            );
        }
        extras.push(
            view()
                .w(px(1.0))
                .mx(px(4.))
                .h(px(18.0))
                .bg(Token::BorderSoft.color(theme))
                .into_element(),
        );
        let search = crate::chrome::field::field(
            cx,
            "pd-search-editor",
            &page.state.query,
            placeholder,
            |page, text, cx| {
                page.state.on_search_input(&text);
                page.sync_board(cx);
            },
        )
        .toolbar_search("pd-search", theme, page.locale);
        crate::toolbar::page_bar(
            crate::toolbar::PageBarProps {
                drag_id: Some("publisher".into()),
                title_extras: extras,
                search: Some(search.into_element()),
                filters: Vec::new(),
                actions: vec![
                    view()
                        .test_id("pd-sync-btn")
                        .role(AccessibilityRole::Button)
                        .label(refresh_hint.clone())
                        .cursor_pointer()
                        .tooltip(crate::chrome::tip(refresh_hint.clone()))
                        .hover(move |s| s.bg(Token::CardHover.color(theme)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(32.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(Token::Border.color(theme))
                        .child(if page.state.refreshing {
                            crate::icons::spin(
                                "snapshot-spin".into(),
                                "refresh",
                                14.,
                                Token::Accent.color(theme),
                            )
                        } else {
                            crate::icons::icon("refresh", 14., Token::FgMuted.color(theme))
                        })
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.sync_current_scope(cx);
                        }))
                        .into_element(),
                ],
            },
            theme,
            cx,
            |page| &mut page.bar_height,
        )
    }
}

/// 仓库技能和仓库列表共用这张信息卡。详情打开时它只占左栏。
pub(crate) struct PublisherHero {
    name: String,
    counts: Option<HeroCounts>,
    locale: Locale,
}

impl PublisherHero {
    fn header(&self) -> View {
        view()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .px(px(PAGE_PAD))
            .pt(px(SKILL_SCROLL_PT))
            .child(self.card())
    }

    fn stat(&self, glyph: &'static str, label: String) -> AnyElement {
        let theme = crate::theme::mode().get();
        view()
            .test_id(&format!("pd-stat-{glyph}"))
            .label(label.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .child(crate::icons::icon(glyph, 13.0, Token::FgMuted.color(theme)))
            .child(
                text(label)
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(theme)),
            )
            .into_element()
    }

    fn card(&self) -> impl IntoElement {
        let theme = crate::theme::mode().get();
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
        let repos_label = mtf(self.locale, "marketplace.repositoriesCount", &[("count", repos_count.as_str())]);
        let skills_label = mtf(self.locale, "marketplace.skillsTotal", &[("count", skills_count.as_str())]);
        let installs_label = mtf(self.locale, "marketplace.installsCount", &[("count", installs_count.as_str())]);
        let installs = counts.installs;
        view()
            .test_id("pd-hero")
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .p(px(16.0))
            .rounded(px(16.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Card.color(theme))
            .flex_shrink_0()
            .w_full()
            .child(
                view()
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
                        theme,
                    ))
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                view()
                                    .relative()
                                    .top(px(1.5))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w(px(0.0))
                                    .child(
                                        text(name)
                                            .text_size(px(13.0))
                                            .text_color(Token::Fg.color(theme))
                                            .min_w(px(0.))
                                            .truncate(),
                                    )
                                    .child(
                                        view()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(2.0))
                                            .flex_shrink_0()
                                            .px(px(8.0))
                                            .py(px(2.0))
                                            .rounded(px(999.0))
                                            .bg(Token::OkBg.color(theme))
                                            .border_1()
                                            .border_color(Token::OkBorder.color(theme))
                                            .child(crate::icons::icon(
                                                "badgeCheck",
                                                12.0,
                                                Token::Ok.color(theme),
                                            ))
                                            .child(
                                                text(mt(self.locale, "publisherDetail.official"))
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(Token::Ok.color(theme)),
                                            ),
                                    ),
                            )
                            .child(
                                view()
                                    .relative()
                                    .top(px(-3.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(16.0))
                                    .flex_wrap()
                                    .child(self.stat("folder", repos_label))
                                    .child(self.stat("package", skills_label))
                                    .when(installs > 0.0, |this| {
                                        this.child(self.stat("download", installs_label))
                                    }),
                            ),
                    ),
            )
    }
}

pub(crate) fn empty_block(glyph: &'static str, label: String) -> AnyElement {
    let theme = crate::theme::mode().get();
    view()
        .test_id("pd-empty")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.0))
        .py(px(64.0))
        .px(px(PAGE_PAD))
        .child(crate::icons::icon(glyph, 32.0, Token::FgMuted.color(theme)))
        .child(
            text(label)
                .text_size(px(15.0))
                .font_weight(FontWeight::BOLD)
                .text_color(Token::Fg.color(theme)),
        )
        .into_element()
}

pub(crate) struct RepositoryBoard {
    pub(crate) hero: PublisherHero,
    pub(crate) rows: Vec<usize>,
}

impl RepositoryBoard {
    /// 有行时首行的上间距由滚动区提供。
    pub(crate) fn header(&self) -> AnyElement {
        self.hero
            .header()
            .when(self.rows.is_empty(), |header| header.pb(px(12.)))
            .into_element()
    }

    pub(crate) fn empty(&self, searching: bool) -> AnyElement {
        let key = if searching {
            "publisherDetail.noMatch"
        } else {
            "publisherDetail.noSkills"
        };
        empty_block("package", mt(self.hero.locale, key))
    }
}
