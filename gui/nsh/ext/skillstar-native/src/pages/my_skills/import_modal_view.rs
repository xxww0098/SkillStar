//! 卡宽、头部标题与相分派。

use crate::i18n::{t, Locale};
use crate::pages::my_skills::import_modal_state::Phase;

pub const IMPORT_CARD_W: f32 = 512.0;

/// `headerTitle`：pack 相是 `createGroupModal.newGroup`，其余 `common.import`。
pub fn header_title(locale: Locale, phase: Phase) -> String {
    if phase == Phase::Pack {
        t(locale, "createGroupModal.newGroup").to_string()
    } else {
        t(locale, "common.import").to_string()
    }
}

/// 非 pack 相的标题前缀有 32px accent 井（下载图标）；pack 相没有。
pub fn header_icon_well(phase: Phase) -> bool {
    phase != Phase::Pack
}

/// `phaseBody` 的相分派：返回该相根节点的 testID 标签后缀。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn phase_body_key(phase: Phase) -> &'static str {
    match phase {
        Phase::Input => "import-input",
        Phase::Scanning | Phase::Installing | Phase::ShareInstalling => "import-loading",
        Phase::Select => "import-select",
        Phase::Completed => "import-completed",
        Phase::Failed => "import-failed",
        Phase::SharePreview => "import-share-preview",
        Phase::Pack => "import-pack",
    }
}

/// `scanning` / `installing` / `shareInstalling` 共用 LoadingBody。
pub fn is_loading_phase(phase: Phase) -> bool {
    matches!(phase, Phase::Scanning | Phase::Installing | Phase::ShareInstalling)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_title_and_icon_well_follow_pack_phase() {
        assert_eq!(header_title(Locale::En, Phase::Pack), t(Locale::En, "createGroupModal.newGroup"));
        assert_eq!(header_title(Locale::En, Phase::Input), t(Locale::En, "common.import"));
        assert!(!header_icon_well(Phase::Pack));
        assert!(header_icon_well(Phase::Input));
    }

    #[test]
    fn phase_body_key_covers_all_nine_phases_and_loading_group() {
        let all = [
            Phase::Input,
            Phase::Scanning,
            Phase::Select,
            Phase::Installing,
            Phase::Completed,
            Phase::Failed,
            Phase::SharePreview,
            Phase::ShareInstalling,
            Phase::Pack,
        ];
        for phase in all {
            assert!(!phase_body_key(phase).is_empty());
        }
        assert!(is_loading_phase(Phase::Scanning));
        assert!(is_loading_phase(Phase::Installing));
        assert!(is_loading_phase(Phase::ShareInstalling));
        assert!(!is_loading_phase(Phase::Select));
        assert_eq!(phase_body_key(Phase::Select), "import-select");
    }
}
