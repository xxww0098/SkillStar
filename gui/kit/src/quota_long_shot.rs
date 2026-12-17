//! 托盘额度弹出窗「分享长截图」的状态机。

/// 提示条停留时长（毫秒）。
pub const NOTICE_MS: u64 = 2600;
/// 复制成功那枚勾停留的时长（毫秒）。
pub const COPIED_MS: u64 = 1600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaShotNoticeKind {
    Unsupported,
    Copied,
    Failed,
}

/// 一次长截图分享的输入（异步依赖的同步观测结果）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuotaShotInputs {
    pub supported: bool,
    pub laid_out: bool,
    pub captured: bool,
    pub copied: bool,
    pub shared: bool,
}

/// `runQuotaLongShot` 的终态与对外效果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuotaShotOutcome {
    pub notices: Vec<QuotaShotNoticeKind>,
    pub copied: bool,
    pub shared: bool,
    pub close_popover: bool,
    pub busy: bool,
    pub working: bool,
    pub rendering: bool,
    pub pinned: bool,
}

pub fn run_quota_long_shot(inputs: QuotaShotInputs) -> QuotaShotOutcome {
    let mut outcome = QuotaShotOutcome { busy: true, working: true, pinned: true, ..Default::default() };
    if !inputs.supported {
        outcome.notices.push(QuotaShotNoticeKind::Unsupported);
        outcome.busy = false;
        outcome.working = false;
        outcome.pinned = false;
        return outcome;
    }
    outcome.rendering = true;
    let captured = inputs.laid_out && inputs.captured;
    if captured {
        outcome.rendering = false;
        if inputs.copied {
            outcome.copied = true;
            outcome.notices.push(QuotaShotNoticeKind::Copied);
        }
        outcome.working = false;
        if inputs.shared {
            outcome.shared = true;
        } else if !inputs.copied {
            outcome.notices.push(QuotaShotNoticeKind::Failed);
        }
    } else {
        outcome.notices.push(QuotaShotNoticeKind::Failed);
    }
    outcome.rendering = false;
    outcome.working = false;
    outcome.pinned = false;
    outcome.busy = false;
    outcome.close_popover = outcome.shared;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_long_shot_covers_supported_copy_share_and_failure_outputs() {
        let unsupported = run_quota_long_shot(QuotaShotInputs::default());
        assert_eq!(unsupported.notices, vec![QuotaShotNoticeKind::Unsupported]);
        assert!(!unsupported.busy && !unsupported.pinned);
        let ok = run_quota_long_shot(QuotaShotInputs { supported: true, laid_out: true, captured: true, copied: true, shared: true });
        assert_eq!(ok.notices, vec![QuotaShotNoticeKind::Copied]);
        assert!(ok.copied && ok.shared && ok.close_popover);
        let copy_ok_share_fail = run_quota_long_shot(QuotaShotInputs { supported: true, laid_out: true, captured: true, copied: true, shared: false });
        assert_eq!(copy_ok_share_fail.notices, vec![QuotaShotNoticeKind::Copied]);
        assert!(!copy_ok_share_fail.shared && !copy_ok_share_fail.close_popover);
        let failed = run_quota_long_shot(QuotaShotInputs { supported: true, laid_out: true, captured: true, copied: false, shared: false });
        assert_eq!(failed.notices, vec![QuotaShotNoticeKind::Failed]);
        let capture_failed = run_quota_long_shot(QuotaShotInputs { supported: true, laid_out: true, captured: false, copied: true, shared: true });
        assert_eq!(capture_failed.notices, vec![QuotaShotNoticeKind::Failed]);
    }
}
