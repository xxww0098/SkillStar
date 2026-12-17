//! 延时显示门控。
//!
//! 连续 active 达 APPEAR_MS 才显示；显示后至少 HOLD_MS 才允许隐藏；隐藏前可等
//! spinner 转到「正」的边界（coast_ms）。时间由调用方传入，便于测试。

pub const APPEAR_MS: u64 = crate::motion::DURATION_MD as u64;
pub const HOLD_MS: u64 = 500;
pub const TURN_MS: u64 = 800;
pub const SLOW_MS: u64 = 10_000;

/// 下次可停到 upright 且满足 hold 的等待毫秒（SpinnerGate）。
pub fn coast_ms(now: u64, shown_at: u64, hold_ms: u64, turn_ms: u64) -> u64 {
    let held = now.saturating_sub(shown_at);
    let hold_remain = hold_ms.saturating_sub(held);
    let into = held % turn_ms;
    let to_boundary = if into == 0 { 0 } else { turn_ms - into };
    if to_boundary >= hold_remain { return to_boundary; }
    let extra = (hold_remain - to_boundary).div_ceil(turn_ms);
    to_boundary + extra * turn_ms
}

#[derive(Clone, Debug)]
pub struct DelayedGate {
    appear_ms: u64,
    hold_ms: u64,
    active: bool,
    shown: bool,
    shown_at: u64,
    deadline: Option<u64>,
    dead: bool,
}

impl Default for DelayedGate {
    fn default() -> Self { Self::new(APPEAR_MS, HOLD_MS) }
}

impl DelayedGate {
    pub fn new(appear_ms: u64, hold_ms: u64) -> Self {
        Self { appear_ms, hold_ms, active: false, shown: false, shown_at: 0, deadline: None, dead: false }
    }

    pub fn is_shown(&self) -> bool { self.shown }
    pub fn next_deadline(&self) -> Option<u64> { self.deadline }

    pub fn set_active(&mut self, active: bool, now: u64) -> Option<bool> {
        if self.dead { return None; }
        self.active = active;
        self.pump(now);
        None
    }

    fn pump(&mut self, now: u64) {
        self.deadline = None;
        if !self.shown {
            if self.active { self.deadline = Some(now + self.appear_ms); }
            return;
        }
        if self.active { return; }
        let remain = self.hold_ms.saturating_sub(now.saturating_sub(self.shown_at));
        if remain == 0 {
            self.shown = false;
        } else {
            self.deadline = Some(now + remain);
        }
    }

    /// 到点了就切换显示，返回新的 shown。
    pub fn poll(&mut self, now: u64) -> Option<bool> {
        if self.dead { return None; }
        let deadline = self.deadline?;
        if now < deadline { return None; }
        self.deadline = None;
        if self.active && !self.shown {
            self.shown = true;
            self.shown_at = now;
            return Some(true);
        }
        if !self.active && self.shown {
            self.shown = false;
            return Some(false);
        }
        None
    }

    pub fn dispose(&mut self) {
        self.dead = true;
        self.deadline = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coast_waits_for_the_next_upright_boundary() {
        assert_eq!(coast_ms(800, 0, 500, 800), 0);
        assert_eq!(coast_ms(100, 0, 500, 800), 700);
        assert_eq!(coast_ms(500, 0, 500, 800), 300);
        assert_eq!(coast_ms(850, 0, 500, 800), 750);
    }

    #[test]
    fn delayed_gate_shows_after_appear_and_holds_after_inactive() {
        let mut gate = DelayedGate::default();
        assert!(gate.set_active(true, 0).is_none());
        assert_eq!(gate.next_deadline(), Some(300));
        assert_eq!(gate.poll(299), None);
        assert_eq!(gate.poll(300), Some(true));
        assert!(gate.is_shown());
        assert!(gate.set_active(false, 400).is_none());
        assert_eq!(gate.next_deadline(), Some(800));
        assert_eq!(gate.poll(799), None);
        assert_eq!(gate.poll(800), Some(false));
        assert!(!gate.is_shown());
    }

    #[test]
    fn inactive_before_appear_never_shows_and_dispose_stops() {
        let mut gate = DelayedGate::default();
        gate.set_active(true, 0);
        gate.set_active(false, 100);
        assert_eq!(gate.next_deadline(), None);
        assert_eq!(gate.poll(999), None);
        gate.set_active(true, 1000);
        gate.dispose();
        assert_eq!(gate.poll(99_999), None);
    }
}
