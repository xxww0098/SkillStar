//! 市场、发布者列表与技能详情。
//!
//! 产品壳里的市场页整页重画（[`MarketplacePage::root`]）；发布者详情页
//! （`publisher`）把下钻仓库用的市场板面作为子状态并排挂载在静态骨架里
//! （[`MarketplacePage::embedded`]），状态同步走事件（[`RepositoryChange`] 回调 +
//! 发布者各变更点的 `sync_board`），不在渲染里改状态。

use std::rc::Rc;

use nsh_core::prelude::*;
use nsh_core::geometry::px;

use crate::i18n::Locale;
use crate::layout::{CARD_GAP, PAGE_PAD, SKILL_SCROLL_PB, SKILL_SCROLL_PT};
use crate::page::Cx;
use crate::pages::marketplace::board_state::{
    direct_source_headline, show_skeleton, snapshot_banner_detail, snapshot_banner_headline,
};
use crate::pages::marketplace::bridge::MarketplaceBridge;
use crate::pages::marketplace::card_state::{
    card_exception, distinct_source, github_owner_for_skill, install_label_key, rank_badge_visible,
    stars_label, stars_visible,
};
use crate::pages::marketplace::card_translations::CardTranslations;
use crate::pages::marketplace::detail_state::{
    DetailApplyOutcome, DetailIdentity, DetailPhase, DetailReaderState, resolve_identity,
    shown_description, shown_readme, skill_detail_scope,
};
use crate::pages::marketplace::detail_translate::{FillOutcome, TranslateSessionState};
use crate::pages::marketplace::load::BoardRequests;
use crate::pages::marketplace::market_strings::{mt, mtf, snapshot_label};
use crate::pages::marketplace::progress::{Job, SharedJobs};
use crate::pages::marketplace::publisher::view::RepositoryBoard;
use crate::pages::marketplace::read_side::{
    DirectSourceMatch, MarketSkillId, MarketSort, ReadSideState, scope_for,
};
use crate::pages::marketplace::types::{
    MarketSkill, MarketTabId, SnapshotErrorInfo, SnapshotStatusTag,
};
use crate::theme::{ThemeMode, Token};

pub(crate) const MARKET_TAB_IDS: [MarketTabId; 4] = [
    MarketTabId::All,
    MarketTabId::Trending,
    MarketTabId::Hot,
    MarketTabId::Official,
];

pub(crate) fn tab_label_key(tab: MarketTabId) -> &'static str {
    match tab {
        MarketTabId::All => "toolbar.all",
        MarketTabId::Trending => "marketplace.trending",
        MarketTabId::Hot => "marketplace.hot",
        MarketTabId::Official => "marketplace.official",
    }
}

/// 板面给仓库回调的那几件事（Kit 的 EventEmitter<RepositoryChange>）。
#[derive(Clone, Debug)]
pub(crate) enum RepositoryChange {
    Selection(Option<MarketSkillId>),
    Installed { name: String, installed: bool },
}

#[derive(Default)]
pub(crate) struct MarketplacePage {
    /// 两页共享的任务簿记（`hosts()` 建一份分给市场和发布者）。
    pub(crate) jobs: SharedJobs,
    pub(crate) board_scroll: crate::scroll_top::BoardScroll,
    /// 详情里「翻译」在等时的那枚扫光图标。
    pub(crate) translation_sweep: crate::icons::Sweep,
    pub(crate) board_width: crate::card_shell::BoardWidth,
    pub(super) state: ReadSideState,
    pub(super) requests: BoardRequests,
    /// 下钻仓库板面的配置（发布者详情打开仓库时同步进来）。
    pub(super) repository: Option<RepositoryBoard>,
    /// 仓库回调（发布者详情建板面时接上）。
    pub(crate) repository_listener: Option<Rc<dyn Fn(RepositoryChange)>>,
    /// 板面最后一次同步的仓库上下代号数（发布者页换仓库时重置这次打开的状态）。
    pub(super) synced_epoch: u64,
    pub(super) detail: DetailReaderState,
    pub(super) detail_skeleton: Option<u64>,
    pub(super) translate: TranslateSessionState,
    pub(super) cards: CardTranslations,
    pub(super) skill_md: Option<(String, String)>,
    pub(super) focus_search: bool,
    pub(crate) locale: Locale,
    pub(crate) bar_height: f32,
    pub(super) bridge: Option<Rc<dyn MarketplaceBridge>>,
}

mod banner;
pub(super) use banner::SnapshotBanner;
mod board;
mod detail;
pub(crate) use detail::skill_md_layer;
mod install;
mod official;
mod toolbar;

impl MarketplacePage {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn new(state: ReadSideState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub(crate) fn state(&self) -> &ReadSideState {
        &self.state
    }

    pub(crate) fn state_mut(&mut self) -> &mut ReadSideState {
        &mut self.state
    }

    /// 接上真实安装/卸载桥（产品入口由 `host` 设置）。
    pub(crate) fn set_bridge(&mut self, bridge: Rc<dyn MarketplaceBridge>) {
        self.bridge = Some(bridge);
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub(crate) fn detail(&self) -> &DetailReaderState {
        &self.detail
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub(crate) fn detail_mut(&mut self) -> &mut DetailReaderState {
        &mut self.detail
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub(crate) fn skill_md(&self) -> Option<&(String, String)> {
        self.skill_md.as_ref()
    }

    /// 下钻板面把选择/安装结果回给发布者。
    pub(crate) fn emit_repository_change(&self, change: RepositoryChange) {
        if let Some(listener) = &self.repository_listener {
            listener(change);
        }
    }

    fn fetch_detail(
        &mut self,
        at_epoch: u64,
        identity: DetailIdentity,
        was_refresh: bool,
        cx: &Cx<Self>,
    ) {
        let (Some(source), Some(bridge)) = (identity.source.clone(), self.bridge.clone()) else {
            return;
        };
        if matches!(self.detail.phase, DetailPhase::Loading) {
            cx.spawn_with(|cx| async move {
                timer(std::time::Duration::from_millis(
                    crate::delayed_flag::APPEAR_MS,
                ))
                .await;
                cx.with(|page, cx| {
                    if page.detail.epoch == at_epoch
                        && matches!(page.detail.phase, DetailPhase::Loading)
                    {
                        page.detail_skeleton = Some(at_epoch);
                        cx.notify();
                    }
                });
            });
        }
        let name = identity.name.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| {
                if was_refresh {
                    // Local content can still be used when the network is down.
                    if let Err(error) = worker.sync_scope(&skill_detail_scope(&source, &name)) {
                        eprintln!("Market detail sync failed: {error}");
                    }
                }
                worker.skill_detail(&source, &name)
            },
            move |page, result, cx| {
                if page.detail.epoch != at_epoch || page.detail.current.as_ref() != Some(&identity)
                {
                    return;
                }
                let outcome = match result {
                    Ok(payload) => DetailApplyOutcome::Ok(payload),
                    Err(error) => DetailApplyOutcome::Failed(error),
                };
                if page.detail.apply(at_epoch, &identity, was_refresh, outcome) {
                    page.fetch_detail(at_epoch, identity, true, cx);
                } else {
                    page.ensure_current_detail_translation(cx);
                }
            },
        );
    }

    fn sync_marketplace(&mut self, cx: &Cx<Self>) {
        if self.state.refreshing {
            return;
        }
        let scope = scope_for(self.state.tab, &self.state.query);
        let Some(bridge) = self.bridge.clone() else {
            self.reload_from_local(cx);
            return;
        };
        let Some(ticket) = super::progress::begin_job(&self.jobs, Job::Snapshot, false, cx) else {
            return;
        };
        self.requests.auto.reset_attempts(&scope);
        self.state.refreshing = true;
        self.state.synced_flash = false;
        self.state.load_epoch += 1;
        let epoch = self.state.load_epoch;
        let request = scope.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.sync_scope(&request),
            move |page, outcome, cx| {
                super::progress::finish_job(&page.jobs, &ticket, cx);
                page.state.refreshing = false;
                if page.state.load_epoch != epoch
                    || scope != scope_for(page.state.tab, &page.state.query)
                {
                    return;
                }
                match outcome {
                    Ok(()) => {
                        page.state.synced_flash = true;
                        page.state.snapshot_error = None;
                        page.state.snapshot_banner_detail_open = false;
                        crate::events::toast(
                            mt(page.locale, "marketplace.snapshotSynced"),
                            crate::events::ToastTone::Success,
                        );
                        page.reload_from_local(cx);
                        page.schedule_backfill(cx);
                    }
                    Err(detail) => {
                        if page.state.load_epoch == epoch {
                            page.state.loading = false;
                        }
                        page.state.snapshot_error = Some(SnapshotErrorInfo {
                            kind: SnapshotStatusTag::RemoteError,
                            scope,
                            detail,
                        })
                    }
                }
            },
        );
    }

    fn detail_translation_showing(&self, name: &str) -> bool {
        let Some(bridge) = self.bridge.as_ref() else {
            return false;
        };
        self.translate.resolve_translate(
            bridge.description_choice(name),
            self.locale == Locale::ZhCn && bridge.descriptions_enabled(),
        )
    }

    /// `ensureTranslation`：显示译文且缓存未命中时排一次 `fill_descriptions`。
    fn ensure_detail_translation(&mut self, text: &str, showing: bool, cx: &Cx<Self>) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let blocked = bridge.descriptions_blocked();
        let needs = bridge.needs_translation(text);
        let lookup = bridge.translation_lookup(text);
        let Some(source) = self
            .translate
            .begin_ensure(text, showing, blocked, needs, lookup.as_deref())
        else {
            return;
        };
        self.cards.queue.pending.remove(&source);
        let request = source.clone();
        let epoch = self.detail.epoch;
        let prefs_epoch = self.cards.queue.prefs_epoch;
        let pending = bridge.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.fill_descriptions(&[request]),
            move |page, result, _cx| {
                if page.cards.queue.prefs_epoch != prefs_epoch {
                    return;
                }
                if page.detail.epoch != epoch {
                    page.translate.inflight.remove(&source);
                    return;
                }
                match result {
                    Ok(report) => {
                        page.cards.queue.record_translations(&report.done);
                        let outcome = if let Some(rejection) = report.rejection {
                            FillOutcome::Rejection(rejection)
                        } else if report.done.iter().any(|(done, _)| done == &source)
                            || pending.translation_lookup(&source).is_some()
                        {
                            FillOutcome::Done
                        } else {
                            FillOutcome::Nothing
                        };
                        page.translate.finish_fill(&source, outcome);
                    }
                    Err(_) => page.translate.fail_transport(&source),
                }
            },
        );
    }

    /// 详情读回（或读失败回落到列表描述）后：当前显示译文且未命中缓存就排一次 fill。
    fn ensure_current_detail_translation(&mut self, cx: &Cx<Self>) {
        let Some(selected) = self.state.selected.clone() else {
            return;
        };
        let Some(skill) = self
            .state
            .skills
            .iter()
            .find(|skill| skill.name == selected.name)
            .cloned()
        else {
            return;
        };
        let Some(text) = shown_description(&skill, &self.detail.phase) else {
            return;
        };
        let showing = self.detail_translation_showing(&skill.name);
        self.ensure_detail_translation(&text, showing, cx);
    }

    fn toggle_detail_translate(&mut self, name: &str, text: &str, showing: bool, cx: &Cx<Self>) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let next = self.translate.apply_choice(showing);
        if bridge.set_description_choice(name, next).is_err() {
            if bridge.set_description_choice(name, showing).is_err() {
                // 回滚失败同样只能记一次传输失败，后续重试仍走 set_choice。
            }
            self.translate.fail_transport(text);
            return;
        }
        self.cards.choices.insert(name.to_string(), next);
        if next {
            self.ensure_detail_translation(text, true, cx);
        }
    }

    fn retry_detail_translate(&mut self, name: &str, text: &str, cx: &Cx<Self>) {
        let source = self.translate.retry_transport(text);
        if let Some(bridge) = self.bridge.clone() {
            if bridge.set_description_choice(name, true).is_err() {
                // 重试时写选择失败不改流程：ensure 仍会再试一次 fill。
            }
            self.ensure_detail_translation(&source, true, cx);
        }
    }

    /// 产品壳里的整页渲染（仓库下钻时由发布者详情页接走，走 [`Self::embedded`]）。
    pub(crate) fn root(&mut self, cx: &Cx<Self>, focus_search: bool) -> AnyElement {
        // skill-md 弹窗由壳单独挂（PageHost::layer_view），页面本体不带。
        let root = crate::toolbar::page_root()
            .relative()
            .child(Self::page_bar(self, cx, focus_search))
            .child(self.content(cx));
        root.into_element()
    }

    fn content(&self, cx: &Cx<Self>) -> AnyElement {
        let theme = crate::theme::mode().get();
        let mut pane = crate::chrome::workspace_pane(theme)
            .test_id("market-content")
            .flex_col();
        if let Some(error) = &self.state.snapshot_error {
            pane = pane.child(
                SnapshotBanner {
                    prefix: "mk",
                    locale: self.locale,
                    open: self.state.snapshot_banner_detail_open,
                    refreshing: self.state.refreshing,
                }
                .element(
                    error,
                    cx,
                    |page: &mut Self| page.state.snapshot_banner_detail_open = !page.state.snapshot_banner_detail_open,
                    Self::sync_marketplace,
                ),
            );
        }
        if let Some(direct) = &self.state.direct_source {
            let input = direct.raw.clone();
            pane = pane.child(direct_source_banner(self.locale, direct, input, cx));
        }
        // 上面两条横幅会来去（同步失败 / 重试成功，识别到直连来源 / 换了检索词）。横幅自己带着
        // 可滚动的详情，不塞进每轮重画都重来的区域；改成板面这一行认键对回去（nsh 的无键对位
        // 是「游标之后第一个同类旧兄弟」，不认键的话横幅一出现就把它顶到别的节点上整块重来，
        // 滚回顶上）。
        let mut row = view()
            .key("market-board")
            .flex()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(self.body(cx));
        if self.state.selected.is_some() {
            row = row.child(self.detail_column(cx));
        }
        pane.child(row).into_element()
    }

    /// 发布者详情页里的下钻板面：仓库配置（`repository`）由发布者同步进来，这里只画。
    pub(crate) fn embedded(page: &Self, cx: &Cx<Self>) -> AnyElement {
        let Some(repo) = &page.repository else {
            return view().into_element();
        };
        let root = view()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(
                view()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .child(repo.header())
                            .child(if repo.rows.is_empty() {
                                repo.empty(!page.state.query.trim().is_empty())
                            } else {
                                page.skill_board(cx)
                            }),
                    )
                    .when(page.state.selected.is_some(), |row| {
                        row.child(page.detail_column(cx))
                    }),
            );
        root.into_element()
    }
}

/// 直连来源横幅（`mk-direct-source-banner`）：识别到安装命令 / 仓库来源时出，
/// 「前往导入安装」发给壳（`requestImportSource`）。
fn direct_source_banner(
    locale: Locale,
    direct: &DirectSourceMatch,
    input: String,
    cx: &Cx<MarketplacePage>,
) -> AnyElement {
    let theme = crate::theme::mode().get();
    view()
        .test_id("mk-direct-source-banner")
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .flex_shrink_0()
        .mx(px(crate::layout::PAGE_PAD))
        .mt(px(crate::layout::SKILL_SCROLL_PT))
        .px(px(14.))
        .py(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::AccentSoftEdge.color(theme))
        .bg(Token::AccentSoft.color(theme))
        .child(
            view()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(220.))
                .gap(px(2.))
                .child(
                    text(direct_source_headline(locale, direct))
                        .text_size(px(12.))
                        .line_height(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::AccentFg.color(theme)),
                )
                .child(
                    text(mt(locale, "marketplace.directSourceHint"))
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(Token::FgMuted.color(theme)),
                ),
        )
        .child(
            view()
                .test_id("mk-direct-source-import")
                .role(AccessibilityRole::Button)
                .label(mt(locale, "marketplace.directSourceAction"))
                .cursor_pointer()
                .focusable(true)
                .focus_visible(move |s| s.shadow(crate::material::focus_ring(theme)))
                .flex()
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .px(px(12.))
                .py(px(7.))
                .rounded(px(8.))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .bg(Token::Accent.color(theme))
                .text_color(Token::OnAccent.color(theme))
                .hover(move |el| el.opacity(0.9))
                .child(crate::icons::icon(
                    "download",
                    13.,
                    Token::OnAccent.color(theme),
                ))
                .on_press(cx.listener(move |_page, cx, _event: &PressEvent| {
                    cx.emit(crate::events::ShellEvent::RequestImportSource(
                        crate::events::ImportSourceRequest {
                            input: input.clone(),
                            auto_scan: true,
                        },
                    ));
                }))
                .child(text(mt(locale, "marketplace.directSourceAction"))),
        )
        .into_element()
}

/// 本页视图的当前主题（各渲染函数开头读一次全局信号）。
pub(super) fn mode() -> ThemeMode {
    crate::theme::mode().get()
}
