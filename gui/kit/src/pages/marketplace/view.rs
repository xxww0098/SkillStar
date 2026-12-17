//! 市场、发布者列表与技能详情。
use std::rc::Rc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::events::{PublisherRef, ShellEvent, ShellEventBus};
use crate::i18n::Locale;
use crate::pages::marketplace::board_state::{
    direct_source_headline, snapshot_banner_detail, snapshot_banner_headline,
};
use crate::pages::marketplace::bridge::MarketplaceBridge;
use crate::pages::marketplace::card_state::{
    card_exception, distinct_source, github_owner_for_skill, install_label_key, rank_badge_visible,
    stars_label, stars_visible,
};
use crate::pages::marketplace::detail_state::{
    DetailApplyOutcome, DetailIdentity, DetailPhase, DetailReaderState, resolve_identity,
    shown_description, shown_readme, skill_detail_scope,
};
use crate::pages::marketplace::detail_translate::{FillOutcome, TranslateSessionState};
use crate::pages::marketplace::market_strings::{mt, mtf, snapshot_label};
use crate::pages::marketplace::progress::{Job, Jobs};
use crate::pages::marketplace::read_side::{MarketSort, ReadSideState, scope_for};
use crate::pages::marketplace::types::{
    MarketSkill, MarketTabId, SnapshotErrorInfo, SnapshotStatusTag, skill_blurb,
};
use crate::theme::{ThemeMode, Token};

pub const MARKET_TAB_IDS: [MarketTabId; 4] = [
    MarketTabId::All,
    MarketTabId::Trending,
    MarketTabId::Hot,
    MarketTabId::Official,
];

fn tab_label_key(tab: MarketTabId) -> &'static str {
    match tab {
        MarketTabId::All => "toolbar.all",
        MarketTabId::Trending => "marketplace.trending",
        MarketTabId::Hot => "marketplace.hot",
        MarketTabId::Official => "marketplace.official",
    }
}

#[derive(Default)]
pub struct MarketplacePage {
    pub(crate) jobs: Option<Entity<Jobs>>,
    pub board_scroll: crate::scroll_top::BoardScroll,
    pub board_width: crate::card_shell::BoardWidth,
    state: ReadSideState,
    pub(super) requests: super::load::BoardRequests,
    pub(super) repository: Option<super::publisher::view::RepositoryBoard>,
    detail: DetailReaderState,
    detail_skeleton: Option<u64>,
    translate: TranslateSessionState,
    cards: translation::CardTranslations,
    skill_md: Option<(String, String)>,
    focus_search: std::cell::Cell<bool>,
    pub(crate) locale: Locale,
    pub(crate) mode: ThemeMode,
    bus: Option<Entity<ShellEventBus>>,
    pub(super) bridge: Option<Rc<dyn MarketplaceBridge>>,
}

mod banner;
pub(super) use banner::SnapshotBanner;
mod board;
mod detail;
mod official;
pub(crate) use detail::skill_md_overlay;
mod install;
mod toolbar;
mod translation;

impl MarketplacePage {
    pub fn new(state: ReadSideState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    pub fn state(&self) -> &ReadSideState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut ReadSideState {
        &mut self.state
    }

    /// ShellView 建好事件总线后挂进来：官方 tab 的发布者卡用 `SelectPublisher` 下钻。
    pub fn set_bus(&mut self, bus: Entity<ShellEventBus>) {
        self.bus = Some(bus);
    }

    /// 接上真实安装/卸载桥（产品入口由 `ShellView::new_bootstrapped` 设置）。
    pub fn set_bridge(&mut self, bridge: Rc<dyn MarketplaceBridge>) {
        self.bridge = Some(bridge);
    }

    pub fn detail(&self) -> &DetailReaderState {
        &self.detail
    }

    pub fn detail_mut(&mut self) -> &mut DetailReaderState {
        &mut self.detail
    }

    pub(crate) fn focus_search(&self, cx: &mut Context<Self>) {
        self.focus_search.set(true);
        cx.notify();
    }

    pub fn skill_md(&self) -> Option<&(String, String)> {
        self.skill_md.as_ref()
    }

    fn fetch_detail(
        &mut self,
        at_epoch: u64,
        identity: DetailIdentity,
        was_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        let (Some(source), Some(bridge)) = (identity.source.clone(), self.bridge.clone()) else {
            return;
        };
        if matches!(self.detail.phase, DetailPhase::Loading) {
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(
                        crate::delayed_flag::APPEAR_MS,
                    ))
                    .await;
                if let Some(page) = view.upgrade() {
                    page.update(cx, |page, cx| {
                        if page.detail.epoch == at_epoch
                            && matches!(page.detail.phase, DetailPhase::Loading)
                        {
                            page.detail_skeleton = Some(at_epoch);
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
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

    fn sync_marketplace(&mut self, cx: &mut Context<Self>) {
        if self.state.refreshing {
            return;
        }
        let scope = scope_for(self.state.tab, &self.state.query);
        let Some(bridge) = self.bridge.clone() else {
            self.reload_from_local(cx);
            return;
        };
        let jobs = self.jobs.get_or_insert_with(|| cx.new(|_| Jobs::default()));
        let Some(ticket) = jobs.update(cx, |j, cx| j.begin(Job::Snapshot, false, cx)) else {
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
                ticket.finish(cx);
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
    fn ensure_detail_translation(&mut self, text: &str, showing: bool, cx: &mut Context<Self>) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let blocked = bridge.descriptions_blocked();
        let needs = bridge.needs_translation(text);
        let lookup = bridge.translation_lookup(text);
        let Some(source) =
            self.translate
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
            pending.as_ref(),
            cx,
            move |worker| worker.fill_descriptions(&[request]),
            move |page, result, _| {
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
                            || bridge.translation_lookup(&source).is_some()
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
    fn ensure_current_detail_translation(&mut self, cx: &mut Context<Self>) {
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

    fn toggle_detail_translate(
        &mut self,
        name: &str,
        text: &str,
        showing: bool,
        cx: &mut Context<Self>,
    ) {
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

    fn retry_detail_translate(&mut self, name: &str, text: &str, cx: &mut Context<Self>) {
        let source = self.translate.retry_transport(text);
        if let Some(bridge) = self.bridge.clone() {
            if bridge.set_description_choice(name, true).is_err() {
                // 重试时写选择失败不改流程：ensure 仍会再试一次 fill。
            }
            self.ensure_detail_translation(&source, true, cx);
        }
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut root = crate::chrome::workspace_pane(self.mode)
            .id("market-content")
            .flex_col();
        if let Some(error) = &self.state.snapshot_error {
            root = root.child(
                SnapshotBanner {
                    prefix: "mk",
                    mode: self.mode,
                    locale: self.locale,
                    open: self.state.snapshot_banner_detail_open,
                    refreshing: self.state.refreshing,
                }
                .element(
                    error,
                    cx,
                    |page| {
                        page.state.snapshot_banner_detail_open =
                            !page.state.snapshot_banner_detail_open
                    },
                    Self::sync_marketplace,
                ),
            );
        }
        if let Some(direct) = &self.state.direct_source {
            let input = direct.raw.clone();
            root = root.child(
                div()
                    .id("mk-direct-source-banner")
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
                    .border_color(Token::AccentSoftEdge.color(self.mode))
                    .bg(Token::AccentSoft.color(self.mode))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(220.))
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Token::AccentFg.color(self.mode))
                                    .child(direct_source_headline(self.locale, direct)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .text_color(Token::FgMuted.color(self.mode))
                                    .child(mt(self.locale, "marketplace.directSourceHint")),
                            ),
                    )
                    .child(
                        div()
                            .id("mk-direct-source-import")
                            .aria_label(mt(self.locale, "marketplace.directSourceAction"))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .flex_shrink_0()
                            .px(px(12.))
                            .py(px(7.))
                            .rounded(px(8.))
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .bg(Token::Accent.color(self.mode))
                            .text_color(Token::OnAccent.color(self.mode))
                            .hover(|el| el.opacity(0.9))
                            .child(crate::icons::icon(
                                "download",
                                13.,
                                Token::OnAccent.color(self.mode),
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(bus) = &this.bus {
                                    let request = crate::events::ImportSourceRequest {
                                        input: input.clone(),
                                        auto_scan: true,
                                    };
                                    bus.update(cx, |_, cx| {
                                        cx.emit(ShellEvent::RequestImportSource(request))
                                    });
                                }
                            }))
                            .child(mt(self.locale, "marketplace.directSourceAction"))
                            .test_support(),
                    )
                    .test_support(),
            );
        }
        let mut board = div().flex().flex_1().min_h(px(0.)).child(self.body(cx));
        if self.state.selected.is_some() {
            board = board.child(self.detail_column(cx));
        }
        root.child(board).test_support().into_any_element()
    }
}

pub(super) enum RepositoryChange {
    Selection(Option<super::read_side::MarketSkillId>),
    Installed { name: String, installed: bool },
}

impl gpui_kit::EventEmitter<RepositoryChange> for MarketplacePage {}
impl gpui_kit::EventEmitter<crate::toolbar::BarHeight> for MarketplacePage {}

impl Render for MarketplacePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = crate::caption::right(window, cx);
        let mut root = if let Some(repo) = &self.repository {
            div().size_full().flex().flex_col().child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .child(repo.header())
                            .child(if repo.rows.is_empty() {
                                repo.empty(!self.state.query.trim().is_empty())
                            } else {
                                self.skill_board(cx).into_any_element()
                            }),
                    )
                    .when(self.state.selected.is_some(), |board| {
                        board.child(self.detail_column(cx))
                    }),
            )
        } else {
            crate::toolbar::page_root(cx)
                .size_full()
                .flex()
                .flex_col()
                .child(crate::caption::band(self.page_bar(cx), caption))
                .child(self.content(cx))
        };
        if let Some(document) = &self.skill_md {
            root = root.child(skill_md_overlay(
                document,
                self.mode,
                self.locale,
                cx,
                |page| page.skill_md = None,
            ));
        }
        root
    }
}
