//! 卡组页的页面状态：快照的代际门、骨架屏的延时门，和顶栏。
//!
//! 后台任务在 [`jobs`]（卡组级 toggle 与行操作）、[`editor`]（新建 / 编辑卡组的提交）和
//! [`transfer`]（导入、分享、导出，以及弹窗的开关状态机）；看板在 [`board`]，弹窗画在
//! `dialog_view`（壳经 [`super::host`] 挂）。
pub(in crate::pages::skill_cards) mod board;
pub(in crate::pages::skill_cards) mod editor;
pub(in crate::pages::skill_cards) mod jobs;
pub(in crate::pages::skill_cards) mod transfer;

use std::{rc::Rc, time::Instant};

use nsh_core::prelude::*;

use crate::{
    domain_task, events, i18n::Locale, page::Cx, pages::skill_cards::{
        bridge::{CreateGroupBridge, DeckImportBridge, DeckShareBridge, SkillCardsBridge},
        create_group_state::CreateGroupState,
        deck_import_state::ImportSessions,
        share_sheet_state::ShareSheetState,
        state::SkillCardsState,
    }, scroll_top::BoardScroll,
};

/// 卡组页的句柄。
pub(in crate::pages::skill_cards) type PageCx = Cx<SkillCardsPage>;

/// 骨架屏的延时门 + 快照的激活记录（Kit 的 `SnapshotLoad`）：连续 active 达
/// [`crate::delayed_flag::APPEAR_MS`] 才出骨架屏，显示后至少
/// [`crate::delayed_flag::HOLD_MS`] 才收；时间由 [`Instant`] 的差值给。
#[derive(Default)]
pub(super) struct SnapshotLoad {
    active: Option<bool>,
    dirty: bool,
    pending: bool,
    gate: crate::delayed_flag::DelayedGate,
    origin: Option<Instant>,
}

/// 卡组页。
#[derive(Default)]
pub(crate) struct SkillCardsPage {
    pub(in crate::pages::skill_cards) state: SkillCardsState,
    /// 看板的滚动记忆与量到的容器宽（`BoardScroll` 要 reactive 上下文，页面在组件体里
    /// 建的时候随建；字段默认值同 [`BoardScroll::new`]）。
    pub(in crate::pages::skill_cards) board_scroll: BoardScroll,
    pub(in crate::pages::skill_cards) board_width: crate::card_shell::BoardWidth,
    snapshot: SnapshotLoad,
    pub(crate) locale: Locale,
    /// 顶栏量到的高度（[`crate::toolbar::page_bar`] 写）：壳给浮层让位的依据。
    pub(crate) bar_height: f32,
    /// ⌘F 交下来的那一次：下一轮重画把焦点放进搜索框，只管一轮。
    pub(crate) focus_search: bool,
    pub(in crate::pages::skill_cards) create_group: Option<CreateGroupState>,
    pub(in crate::pages::skill_cards) editor_epoch: u64,
    pub(in crate::pages::skill_cards) imports: ImportSessions,
    /// 下一轮重画把焦点交给导入输入框，只管一次（`std::mem::take` 取走）。
    pub(in crate::pages::skill_cards) focus_import: bool,
    pub(in crate::pages::skill_cards) focus_editor: bool,
    pub(in crate::pages::skill_cards) share: ShareSheetState,
    pub(in crate::pages::skill_cards) skill_bridge: Option<Rc<dyn SkillCardsBridge>>,
    pub(in crate::pages::skill_cards) create_bridge: Option<Rc<dyn CreateGroupBridge>>,
    pub(in crate::pages::skill_cards) import_bridge: Option<Rc<dyn DeckImportBridge>>,
    pub(in crate::pages::skill_cards) share_bridge: Option<Rc<dyn DeckShareBridge>>,
    pub(in crate::pages::skill_cards) share_copied: bool,
    snapshot_epoch: u64,
}

impl SkillCardsPage {
    pub(crate) fn state(&self) -> &SkillCardsState {
        &self.state
    }

    pub(in crate::pages::skill_cards) fn state_mut(&mut self) -> &mut SkillCardsState {
        &mut self.state
    }

    pub(crate) fn locale(&self) -> Locale {
        self.locale
    }

    pub(crate) fn set_skill_bridge(&mut self, bridge: Rc<dyn SkillCardsBridge>) {
        self.skill_bridge = Some(bridge);
    }

    pub(crate) fn set_create_bridge(&mut self, bridge: Rc<dyn CreateGroupBridge>) {
        self.create_bridge = Some(bridge);
    }

    pub(crate) fn set_share_bridge(&mut self, bridge: Rc<dyn DeckShareBridge>) {
        self.share_bridge = Some(bridge);
    }

    pub(crate) fn set_import_bridge(&mut self, bridge: Rc<dyn DeckImportBridge>) {
        self.import_bridge = Some(bridge);
    }

    /// `SkillCards.snapshot`：走桥重读全量快照，成功后替换 state。
    #[allow(dead_code, reason = "Kit 的公开刷新入口原样搬来；壳里还没有调用方")]
    pub(crate) fn refresh(&mut self) -> bool {
        let Some(bridge) = self.skill_bridge.clone() else {
            return false;
        };
        self.snapshot_epoch = self.snapshot_epoch.wrapping_add(1);
        match bridge.snapshot() {
            Ok(snapshot) => {
                self.state.apply_snapshot(&snapshot);
                true
            }
            Err(error) => {
                events::toast(error, events::ToastTone::Error);
                false
            }
        }
    }

    /// 对真实卡组的一次阻塞读写在域线程执行（有 worker 桥时）；同步桥在页面上直接跑。
    pub(super) fn dispatch<T: Send + 'static>(
        &mut self,
        cx: &PageCx,
        work: impl FnOnce(&dyn SkillCardsBridge) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<T, String>, &PageCx) + 'static,
    ) {
        let Some(bridge) = self.skill_bridge.clone() else {
            return;
        };
        if let Some(worker) = bridge.worker() {
            domain_task::run(cx, move || work(worker.as_ref()), done);
        } else {
            done(self, work(bridge.as_ref()), cx);
            cx.notify();
        }
    }

    /// 页面不在前台：缓存一次失效，等回来再读（见 [`Self::read_if_dirty`]）。
    pub(crate) fn defer_snapshots(&mut self) {
        self.snapshot.active = Some(false);
        self.snapshot.dirty = true;
    }

    pub(in crate::pages::skill_cards) fn is_active(&self) -> bool {
        self.snapshot.active == Some(true)
    }

    pub(crate) fn set_active(&mut self, active: bool, cx: &PageCx) {
        self.snapshot.active = Some(active);
        self.update_placeholder(cx);
        if active {
            self.read_if_dirty(cx);
        }
        cx.notify();
    }

    /// 骨架屏的门：`loading` 连续达 APPEAR_MS 才亮，收的时候至少留 HOLD_MS。
    /// 到点的轮询走页面生命周期下的定时任务（Kit 的 gate timer）。
    fn update_placeholder(&mut self, cx: &PageCx) {
        let loading = self.is_active() && !self.state.loaded;
        let now = Instant::now();
        let origin = *self.snapshot.origin.get_or_insert(now);
        let millis = now.saturating_duration_since(origin).as_millis() as u64;
        self.snapshot.gate.set_active(loading, millis);
        let Some(deadline) = self.snapshot.gate.next_deadline() else {
            return;
        };
        let delay = std::time::Duration::from_millis(deadline.saturating_sub(millis));
        cx.spawn_with(|cx| async move {
            timer(delay).await;
            cx.update(|page| {
                let now = Instant::now();
                let origin = page.snapshot.origin.unwrap_or(now);
                let now_ms = now.saturating_duration_since(origin).as_millis() as u64;
                page.snapshot.gate.poll(now_ms);
            });
            cx.notify();
        });
    }

    /// 页面外的变化和一次扫描里连着来的多起失效只需要补一次读：dirty 上记一笔，
    /// 在前台、没有在飞的读写和挂起的 toggle 时才发。
    pub(in crate::pages::skill_cards) fn reload_snapshot(&mut self, cx: &PageCx) {
        self.snapshot_epoch = self.snapshot_epoch.wrapping_add(1);
        self.snapshot.dirty = true;
        self.read_if_dirty(cx);
    }

    fn read_if_dirty(&mut self, cx: &PageCx) {
        if self.snapshot.active == Some(false)
            || !self.snapshot.dirty
            || self.snapshot.pending
            || self.state.row_busy.is_some()
            || !self.state.link_pending.is_empty()
            || self.skill_bridge.is_none()
        {
            return;
        }
        let epoch = self.snapshot_epoch;
        self.snapshot.pending = true;
        self.snapshot.dirty = false;
        self.dispatch(
            cx,
            |bridge| bridge.snapshot(),
            move |page, result, cx| {
                page.snapshot.pending = false;
                if page.snapshot_epoch == epoch {
                    match result {
                        Ok(snapshot) => page.state.apply_snapshot(&snapshot),
                        Err(error) => {
                            page.state.loaded = true;
                            events::toast(error, events::ToastTone::Error);
                        }
                    }
                    page.update_placeholder(cx);
                }
                page.read_if_dirty(cx);
            },
        );
    }

    /// 链接作业收尾：让别的页面知道卡组变了（GroupsChanged 频道），再补读快照。
    /// toggle 还挂着的时代不补读（避免读到中间态），等最后一个回包再走。
    pub(in crate::pages::skill_cards) fn links_changed(&mut self, cx: &PageCx) {
        super::detail_drawer_actions::notify_deck_list_changed();
        if !self.state.link_pending.is_empty() {
            return;
        }
        self.reload_snapshot(cx);
        cx.emit(events::ShellEvent::GroupsChanged);
    }

    /// 卡组页的视图：顶栏，工作区面板（看板或骨架，右边是详情抽屉）。
    ///
    /// `focus_search`：这一轮重画把焦点交给搜索框（⌘F）。
    pub(in crate::pages::skill_cards) fn root(page: &SkillCardsPage, cx: &PageCx, focus_search: bool) -> AnyElement {
        let theme = crate::theme::mode().get();
        crate::toolbar::page_root()
            .child(crate::toolbar::page_bar(
                crate::toolbar::PageBarProps {
                    drag_id: Some("skill-cards".into()),
                    search: Some(board::search(page, cx, focus_search)),
                    filters: vec![board::count_pill(page, theme).into_element()],
                    actions: vec![
                        board::import_button(page, theme, cx).into_element(),
                        board::new_button(page, theme, cx).into_element(),
                        board::view_switcher(page, theme, cx).into_element(),
                    ],
                    ..crate::toolbar::PageBarProps::default()
                },
                theme,
                cx,
                |page| &mut page.bar_height,
            ))
            .child(
                crate::chrome::workspace_pane(theme)
                    .test_id("decks-content")
                    .child(board::content(page, cx)),
            )
            .into_element()
    }
}
