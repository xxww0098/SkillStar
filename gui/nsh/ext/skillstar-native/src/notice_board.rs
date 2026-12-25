//! Notice band 的纯状态机。
//!
//! 一次只显示一条 toast：pinned 不过期但被新 toast 替换；action 至少 5s；progress
//! pending 期间不丢；同 replaceKey 原地换代（seq 不变 generation+1）；hold/release 冻结剩余时间。
//!
//! 不碰框架，迁自原 Kit 的 `notice_board.rs`（只改 `use`）；
//! 时间由调用方传毫秒，`gui/nsh/src/notice_band.rs` 用引擎的单调时钟喂它。
//! Kit 里的 `notice_remaining_ms` / `entry_count` 没搬：前者是 Kit 视图读剩余时间的
//! 旧路（这里换成 undo 倒计时的信号绑定），后者没有任何调用方。

use crate::events::{ToastKind, ToastRequest, ToastTone};

const NOTICE_TTL_MS: u32 = 5000;
/// 行的最宽；文案宽度按它折算。
pub const NOTICE_MAX_W: f32 = 560.0;
const NOTICE_ACTION_TTL_MS: u32 = 5000;
const NOTICE_RESTORED_MS: u32 = 1500;
const NOTICE_PROGRESS_TTL_MS: u32 = 3000;
const STATUS_MIN_MS: u32 = 3000;
const STATUS_MAX_MS: u32 = 5000;

/// 3s at 40 characters, 5s at 120, flat outside that.
pub fn status_ttl_ms(message: &str) -> u32 {
    let len = message.chars().count() as i64;
    let extra = (len - 40).max(0);
    let add = ((extra.min(80) as f64 / 80.0) * f64::from(STATUS_MAX_MS - STATUS_MIN_MS)).round() as u32;
    STATUS_MIN_MS + add
}

fn toast_kind_of(request: &ToastRequest) -> ToastKind {
    if let Some(kind) = request.kind {
        return kind;
    }
    if request.action.is_some() { ToastKind::Action } else { ToastKind::Status }
}

#[derive(Clone)]
pub struct NoticeEntry {
    pub request: ToastRequest,
    pub seq: u64,
    pub generation: u64,
    pub pinned: bool,
    pub closing: bool,
    pub kind: ToastKind,
    pub sheen: bool,
    pub restored: bool,
    pub held: bool,
    pub life_ms: Option<u32>,
    pub deadline: Option<u64>,
    pub remaining_ms: Option<u32>,
}

fn life_of(request: &ToastRequest, kind: ToastKind) -> Option<u32> {
    if request.pinned {
        return None;
    }
    match kind {
        ToastKind::Progress if request.pending != Some(false) => None,
        ToastKind::Action => Some(NOTICE_ACTION_TTL_MS.max(request.ttl_ms.unwrap_or_else(|| status_ttl_ms(&request.message)))),
        ToastKind::Progress => Some(request.ttl_ms.unwrap_or(NOTICE_PROGRESS_TTL_MS)),
        ToastKind::Status => {
            if let Some(ttl) = request.ttl_ms {
                Some(ttl)
            } else if request.tone == ToastTone::Warning {
                Some(NOTICE_TTL_MS)
            } else {
                Some(status_ttl_ms(&request.message))
            }
        }
    }
}

fn sheen_of(request: &ToastRequest, kind: ToastKind) -> bool {
    match kind {
        ToastKind::Action => false,
        ToastKind::Progress => request.pending == Some(false),
        ToastKind::Status => true,
    }
}

fn stamp(request: &ToastRequest, now: u64, seq: u64, generation: u64, held: bool) -> NoticeEntry {
    let kind = toast_kind_of(request);
    let life_ms = life_of(request, kind);
    NoticeEntry {
        request: request.clone(),
        seq,
        generation,
        pinned: request.pinned,
        closing: false,
        kind,
        sheen: sheen_of(request, kind),
        restored: false,
        held,
        life_ms,
        remaining_ms: if held { life_ms } else { None },
        deadline: if held { None } else { life_ms.map(|life| now + u64::from(life)) },
    }
}

#[derive(Clone, Default)]
pub struct NoticeBoard {
    pub current: Option<NoticeEntry>,
    next_seq: u64,
}

impl NoticeBoard {
    pub fn current(&self) -> Option<&NoticeEntry> { self.current.as_ref() }

    pub fn push(&mut self, request: &ToastRequest, now: u64) -> NoticeEntry {
        let same_key = self.current.as_ref().is_some_and(|current| {
            request.replace_key.is_some() && current.request.replace_key == request.replace_key
        });
        let prior = if same_key {
            self.current.as_ref().map(|current| (current.seq, current.generation, current.held))
        } else {
            None
        };
        let next = if let Some((seq, generation, held)) = prior {
            stamp(request, now, seq, generation + 1, held)
        } else {
            let seq = self.next_seq + 1;
            self.next_seq = seq;
            stamp(request, now, seq, 1, false)
        };
        self.current = Some(next.clone());
        next
    }

    pub fn hold(&mut self, seq: u64, now: u64) {
        let Some(entry) = self.current.as_mut() else { return };
        if entry.seq != seq || entry.closing || entry.held { return; }
        entry.remaining_ms = entry.deadline.map(|deadline| deadline.saturating_sub(now) as u32);
        entry.held = true;
        entry.deadline = None;
    }

    pub fn release(&mut self, seq: u64, now: u64) {
        let Some(entry) = self.current.as_mut() else { return };
        if entry.seq != seq || !entry.held { return; }
        let remaining = entry.remaining_ms;
        entry.held = false;
        entry.remaining_ms = None;
        entry.deadline = remaining.map(|remaining| now + u64::from(remaining));
    }

    pub fn due(&self, now: u64) -> Option<u64> {
        let entry = self.current.as_ref()?;
        if entry.closing || entry.held { return None; }
        let deadline = entry.deadline?;
        (now >= deadline).then_some(entry.seq)
    }

    pub fn show_restored(&mut self, seq: u64, now: u64) -> bool {
        let Some(entry) = self.current.as_mut() else { return false };
        if entry.seq != seq { return false; }
        entry.restored = true;
        entry.sheen = true;
        entry.generation += 1;
        entry.kind = ToastKind::Status;
        entry.request.action = None;
        entry.held = false;
        entry.life_ms = Some(NOTICE_RESTORED_MS);
        entry.remaining_ms = None;
        entry.deadline = Some(now + u64::from(NOTICE_RESTORED_MS));
        entry.closing = false;
        true
    }

    pub fn close(&mut self, seq: u64, animate: bool) -> bool {
        let Some(entry) = self.current.as_mut() else { return false };
        if entry.seq != seq || entry.closing { return false; }
        if !animate {
            self.current = None;
            return true;
        }
        entry.closing = true;
        entry.deadline = None;
        true
    }

    pub fn remove(&mut self, seq: u64) -> bool {
        if self.current.as_ref().is_some_and(|entry| entry.seq == seq) {
            self.current = None;
            true
        } else {
            false
        }
    }

    pub fn dismiss_replace_key(&mut self, key: &str) -> bool {
        if self.current.as_ref().is_some_and(|entry| entry.request.replace_key.as_deref() == Some(key)) {
            self.current = None;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::events::ToastAction;

    fn request(message: &str) -> ToastRequest {
        ToastRequest {
            tone: ToastTone::Info,
            message: message.into(),
            replace_key: None,
            pinned: false,
            action: None,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
        }
    }

    #[test]
    fn status_ttl_grows_with_message_length() {
        assert_eq!(status_ttl_ms(&"x".repeat(40)), 3000);
        assert_eq!(status_ttl_ms(&"x".repeat(120)), 5000);
        assert_eq!(status_ttl_ms(&"x".repeat(80)), 4000);
    }

    #[test]
    fn push_hold_release_and_due_follow_notice_board() {
        let mut board = NoticeBoard::default();
        let entry = board.push(&request("hello"), 100);
        assert_eq!(entry.seq, 1);
        assert_eq!(entry.life_ms, Some(3000));
        assert_eq!(board.due(3099), None);
        assert_eq!(board.due(3100), Some(1));
        board.hold(1, 500);
        assert_eq!(board.current().unwrap().remaining_ms, Some(2600));
        assert_eq!(board.due(9999), None);
        board.release(1, 600);
        assert_eq!(board.current().unwrap().deadline, Some(3200));
        assert_eq!(board.due(3200), Some(1));
    }

    #[test]
    fn replace_key_reuses_seq_and_restored_close_remove_work() {
        let mut board = NoticeBoard::default();
        let mut keyed = request("one");
        keyed.replace_key = Some("k".into());
        let first = board.push(&keyed, 0);
        let next = board.push(&keyed, 10);
        assert_eq!(next.seq, first.seq);
        assert_eq!(next.generation, 2);
        assert!(board.show_restored(next.seq, 20));
        assert!(board.current().unwrap().restored);
        assert_eq!(board.current().unwrap().life_ms, Some(NOTICE_RESTORED_MS));
        assert!(board.close(next.seq, true));
        assert!(board.current().unwrap().closing);
        assert!(board.remove(next.seq));
        assert!(board.current().is_none());
        let mut r = request("x");
        r.replace_key = Some("k".into());
        board.push(&r, 0);
        assert!(board.dismiss_replace_key("k"));
        assert!(board.current().is_none());
    }

    /// pinned 的没有 deadline、永远不到期，但下一条（不带 key 的也一样）把它顶掉。
    #[test]
    fn a_pinned_notice_never_expires_but_is_replaced_by_the_next_one() {
        let mut board = NoticeBoard::default();
        let mut stuck = request("stuck");
        stuck.pinned = true;
        let entry = board.push(&stuck, 0);
        assert_eq!(entry.life_ms, None);
        assert_eq!(board.due(9_999_999), None);
        let next = board.push(&request("next"), 100);
        assert_ne!(next.seq, entry.seq, "a new notice replaces the pinned one");
        assert!(board.current().is_some_and(|e| e.seq == next.seq));
    }

    /// progress 在 pending 期间没有寿命；报告完成（pending=false）后按收尾寿命走。
    #[test]
    fn pending_progress_stays_until_it_turns_false() {
        let mut board = NoticeBoard::default();
        let mut working = request("working");
        working.kind = Some(ToastKind::Progress);
        working.pending = Some(true);
        let entry = board.push(&working, 0);
        assert_eq!(entry.life_ms, None);
        assert_eq!(board.due(9_999_999), None);
        let mut done = working.clone();
        done.pending = Some(false);
        let entry = board.push(&done, 100);
        assert_eq!(entry.life_ms, Some(NOTICE_PROGRESS_TTL_MS));
        assert_eq!(board.due(100 + u64::from(NOTICE_PROGRESS_TTL_MS) - 1), None);
        assert_eq!(board.due(100 + u64::from(NOTICE_PROGRESS_TTL_MS)), Some(entry.seq));
    }

    /// 带 action 的至少留 5s：调用方给短 TTL 也拦不住。
    #[test]
    fn an_action_keeps_at_least_the_five_second_band() {
        let mut board = NoticeBoard::default();
        let mut undo = request("undo me");
        undo.action = Some(ToastAction { label: "Undo".into(), run: Rc::new(|| {}) });
        undo.undo = true;
        assert_eq!(board.push(&undo, 0).life_ms, Some(NOTICE_ACTION_TTL_MS));
        undo.ttl_ms = Some(1000);
        assert_eq!(board.push(&undo, 10).life_ms, Some(NOTICE_ACTION_TTL_MS));
    }
}
