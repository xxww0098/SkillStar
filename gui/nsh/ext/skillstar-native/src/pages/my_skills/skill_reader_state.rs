//! 阅读器几何、Phase 派生、
//! 翻译门与批量排程。

use std::collections::BTreeSet;

use ss_core::translation::ReaderDisplayMode;

use crate::pages::my_skills::drawer_translate::ButtonGate;
use crate::pages::my_skills::reader_blocks::MdBlock;

#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/skill_reader_state.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const ENTRANCE_MS: u64 = 320;
pub const DIALOG_MARGIN: f32 = 32.0;
pub const DIALOG_CHROME: f32 = 34.0;
pub const WINDOW_INSET: f32 = 48.0;
pub const FILL_BATCH_CAP: usize = 24;

/// `reader_shell_height`：剩余高度而非预算高度（clamp 400..840）。
pub fn reader_shell_height(vh: f32) -> f32 {
    (vh - DIALOG_MARGIN - DIALOG_CHROME - WINDOW_INSET).clamp(400.0, 840.0)
}

/// 阅读卡最宽多少（`cardWidth` 的上限）。
pub const CARD_MAX_WIDTH: f32 = 1040.0;

/// `cardWidth`：clamp(vw−80, 720, 1040)。
pub fn card_width(vw: f32) -> f32 {
    (vw - 80.0).clamp(720.0, CARD_MAX_WIDTH)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ReaderPhase {
    #[default]
    Loading,
    Ready {
        markdown: String,
    },
    Failed {
        error: String,
    },
}

impl ReaderPhase {
    pub fn markdown(&self) -> &str {
        match self {
            Self::Ready { markdown } => markdown,
            _ => "",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReaderBodyState {
    pub ready: bool,
    pub body_ready: bool,
    pub ready_empty: bool,
    pub ready_content: bool,
    pub failed_error: String,
}

/// `ReaderBody` 的 `bodyReady` / `readyMarkdown` / `failedError` /
/// `isReadyEmpty` / `isReadyContent`。
pub fn reader_body_state(phase: &ReaderPhase, revealed: bool) -> ReaderBodyState {
    let markdown = phase.markdown();
    let ready = matches!(phase, ReaderPhase::Ready { .. });
    ReaderBodyState {
        ready,
        body_ready: revealed && ready,
        ready_empty: ready && markdown.trim().is_empty(),
        ready_content: ready && !markdown.trim().is_empty(),
        failed_error: match phase {
            ReaderPhase::Failed { error } => error.clone(),
            _ => String::new(),
        },
    }
}

/// `parsedBlocks` 的 prose 抽取：`proseSources`。
pub fn prose_sources(blocks: &[MdBlock]) -> Vec<String> {
    blocks
        .iter()
        .filter_map(|block| match block {
            MdBlock::Prose(text) => Some(text.clone()),
            MdBlock::Code(_) => None,
        })
        .collect()
}

/// `proseResolved`：空段 / 不需要译 / 已缓存 / 会话级拒绝 / 已失败 都算落定。
pub fn prose_resolved(
    source: &str,
    needs: bool,
    rejection: bool,
    cached: &BTreeSet<String>,
    failed: &BTreeSet<String>,
) -> bool {
    let trimmed = source.trim();
    if trimmed.is_empty() || !needs {
        return true;
    }
    if rejection || cached.contains(trimmed) {
        return true;
    }
    failed.contains(trimmed)
}

#[derive(Clone, Debug)]
pub struct ReaderGateInput<'a> {
    pub prose: &'a [String],
    pub needs: &'a [bool],
    pub show_translation: bool,
    pub blocked: bool,
    pub rejection: bool,
    pub cached: &'a BTreeSet<String>,
    pub failed: &'a BTreeSet<String>,
}

/// `translateGate`：offers_translation / translation_pending。
pub fn translate_gate(input: &ReaderGateInput<'_>) -> ButtonGate {
    if input.prose.is_empty() {
        return ButtonGate::default();
    }
    let visible = input.needs.iter().any(|need| *need);
    let pending = visible
        && input.show_translation
        && !input.blocked
        && input.prose.iter().enumerate().any(|(index, source)| {
            input.needs.get(index).copied().unwrap_or(false)
                && !prose_resolved(source, true, input.rejection, input.cached, input.failed)
        });
    ButtonGate { visible, pending }
}

#[derive(Clone, Debug)]
pub struct ScheduleInputs<'a> {
    pub sources: &'a [String],
    pub needs: Option<&'a [bool]>,
    pub blocked: bool,
    pub rejection: bool,
    pub cached: &'a BTreeSet<String>,
    pub failed: &'a BTreeSet<String>,
    pub inflight: &'a BTreeSet<String>,
}

/// `scheduleProse` 的第一段：挡门 + 去重 + 截到 FILL_BATCH_CAP（调用方把返回
/// 的段加进 inflight）。`needs` 缺省时逐段问 `needs_translation`。
pub fn schedule_prose_batch(
    inputs: &ScheduleInputs<'_>,
    needs_translation: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    if inputs.blocked || inputs.rejection {
        return Vec::new();
    }
    let mut batch: Vec<String> = Vec::new();
    for (index, source) in inputs.sources.iter().enumerate() {
        let trimmed = source.trim();
        if trimmed.is_empty() {
            continue;
        }
        let needs_it = match inputs.needs {
            Some(needs) => needs.get(index).copied().unwrap_or(false),
            None => needs_translation(trimmed),
        };
        if !needs_it {
            continue;
        }
        if inputs.cached.contains(trimmed)
            || inputs.failed.contains(trimmed)
            || inputs.inflight.contains(trimmed)
            || batch.iter().any(|item| item == trimmed)
        {
            continue;
        }
        batch.push(trimmed.to_string());
        if batch.len() == FILL_BATCH_CAP {
            break;
        }
    }
    batch
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranslationLineState {
    pub trimmed: String,
    pub translated: String,
    pub has_translation: bool,
    pub broken: bool,
    pub pending: bool,
}

/// `TranslationLine` 的 `lookupState` / `pending`。
pub fn translation_line_state(
    source: &str,
    lookup: Option<&str>,
    failed: &BTreeSet<String>,
    inflight: &BTreeSet<String>,
) -> TranslationLineState {
    let trimmed = source.trim().to_string();
    let translated = lookup.unwrap_or(source).to_string();
    let has_translation = translated != source;
    let broken = !trimmed.is_empty() && failed.contains(&trimmed) && !has_translation;
    let pending = inflight.contains(&trimmed) && lookup.is_none();
    TranslationLineState {
        trimmed,
        translated,
        has_translation,
        broken,
        pending,
    }
}

/// `translateTip`：blocked → 配置提示；开着译文且不在途 → 看原文；否则翻译。
pub fn translate_tip_key(
    blocked: bool,
    show_translation: bool,
    gate_pending: bool,
) -> &'static str {
    if blocked {
        "detailPanel.translationNeedsConfig"
    } else if show_translation && !gate_pending {
        "detailPanel.showOriginal"
    } else {
        "detailPanel.translate"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TranslationToggle {
    Blocked,
    Set(bool),
}

/// `toggleTranslation` 的翻面决定（blocked 时只升 configError，不翻面）。
pub fn toggle_translation_plan(blocked: bool, show_translation: bool) -> TranslationToggle {
    if blocked {
        TranslationToggle::Blocked
    } else {
        TranslationToggle::Set(!show_translation)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceToggle {
    Blocked,
    Apply {
        show_translation: bool,
        display_mode: ReaderDisplayMode,
        trigger_translate: bool,
    },
}

/// 替代原文按钮的翻面决定：禁译只报配置错；看原文时直接进入替代原文并触发翻译；
/// 已在译文态时在双语与替代原文之间切换。
pub fn toggle_replace_plan(
    blocked: bool,
    show_translation: bool,
    current: ReaderDisplayMode,
) -> ReplaceToggle {
    if blocked {
        return ReplaceToggle::Blocked;
    }
    if !show_translation {
        return ReplaceToggle::Apply {
            show_translation: true,
            display_mode: ReaderDisplayMode::Replace,
            trigger_translate: true,
        };
    }
    let next = match current {
        ReaderDisplayMode::Bilingual => ReaderDisplayMode::Replace,
        ReaderDisplayMode::Replace => ReaderDisplayMode::Bilingual,
    };
    ReplaceToggle::Apply {
        show_translation: true,
        display_mode: next,
        trigger_translate: false,
    }
}

/// 替代原文按钮的悬停提示键。
pub fn replace_tip_key(
    blocked: bool,
    show_translation: bool,
    mode: ReaderDisplayMode,
) -> &'static str {
    if blocked {
        "detailPanel.translationNeedsConfig"
    } else if show_translation && mode == ReaderDisplayMode::Replace {
        "detailPanel.bilingual"
    } else {
        "detailPanel.replaceOriginal"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_clamps_like_the_ts() {
        assert_eq!(reader_shell_height(1000.0), 840.0);
        assert_eq!(reader_shell_height(500.0), 400.0);
        assert_eq!(reader_shell_height(600.0), 486.0);
        assert_eq!(card_width(1200.0), 1040.0);
        assert_eq!(card_width(500.0), 720.0);
        assert_eq!(card_width(900.0), 820.0);
    }

    #[test]
    fn body_state_follows_phase_and_revealed() {
        let loading = reader_body_state(&ReaderPhase::Loading, true);
        assert!(!loading.ready && !loading.body_ready);
        let ready = ReaderPhase::Ready {
            markdown: " hi ".into(),
        };
        let state = reader_body_state(&ready, true);
        assert!(state.ready && state.body_ready && state.ready_content && !state.ready_empty);
        assert!(!reader_body_state(&ready, false).body_ready);
        let empty = reader_body_state(
            &ReaderPhase::Ready {
                markdown: "  ".into(),
            },
            true,
        );
        assert!(empty.ready_empty && !empty.ready_content);
        let failed = reader_body_state(
            &ReaderPhase::Failed {
                error: "boom".into(),
            },
            true,
        );
        assert_eq!(failed.failed_error, "boom");
    }

    #[test]
    fn prose_sources_and_gate_and_resolved() {
        let blocks = vec![
            MdBlock::Prose("one".into()),
            MdBlock::Code("x".into()),
            MdBlock::Prose("two".into()),
        ];
        let prose = prose_sources(&blocks);
        assert_eq!(prose, vec!["one".to_string(), "two".to_string()]);
        let needs = [true, true];
        let cached = BTreeSet::from(["one".to_string()]);
        let failed = BTreeSet::new();
        assert!(prose_resolved("one", true, false, &cached, &failed));
        assert!(prose_resolved("two", false, false, &cached, &failed));
        assert!(!prose_resolved("two", true, false, &cached, &failed));
        let input = ReaderGateInput {
            prose: &prose,
            needs: &needs,
            show_translation: true,
            blocked: false,
            rejection: false,
            cached: &cached,
            failed: &failed,
        };
        let gate = translate_gate(&input);
        assert!(gate.visible && gate.pending);
    }

    #[test]
    fn schedule_batch_skips_cached_failed_inflight_and_caps() {
        let sources: Vec<String> = (0..30).map(|i| format!("p{i}")).collect();
        let needs: Vec<bool> = vec![true; 30];
        let cached = BTreeSet::from(["p0".to_string()]);
        let failed = BTreeSet::from(["p1".to_string()]);
        let inflight = BTreeSet::from(["p2".to_string()]);
        let inputs = ScheduleInputs {
            sources: &sources,
            needs: Some(&needs),
            blocked: false,
            rejection: false,
            cached: &cached,
            failed: &failed,
            inflight: &inflight,
        };
        let batch = schedule_prose_batch(&inputs, &|_| true);
        assert_eq!(batch.len(), FILL_BATCH_CAP);
        assert_eq!(batch[0], "p3");
        let blocked = ScheduleInputs {
            blocked: true,
            ..inputs
        };
        assert!(schedule_prose_batch(&blocked, &|_| true).is_empty());
    }

    #[test]
    fn translation_line_and_tip_toggle() {
        let failed = BTreeSet::from(["bad".to_string()]);
        let inflight = BTreeSet::from(["run".to_string()]);
        let hit = translation_line_state("src", Some("dst"), &failed, &inflight);
        assert!(hit.has_translation && !hit.broken);
        let broken = translation_line_state("bad", None, &failed, &inflight);
        assert!(broken.broken && !broken.has_translation);
        let pending = translation_line_state("run", None, &failed, &inflight);
        assert!(pending.pending);
        assert_eq!(
            translate_tip_key(true, true, false),
            "detailPanel.translationNeedsConfig"
        );
        assert_eq!(
            translate_tip_key(false, true, false),
            "detailPanel.showOriginal"
        );
        assert_eq!(
            translate_tip_key(false, false, false),
            "detailPanel.translate"
        );
        assert_eq!(
            toggle_translation_plan(true, false),
            TranslationToggle::Blocked
        );
        assert_eq!(
            toggle_translation_plan(false, false),
            TranslationToggle::Set(true)
        );
        assert_eq!(
            toggle_replace_plan(true, false, ReaderDisplayMode::Bilingual),
            ReplaceToggle::Blocked
        );
        assert_eq!(
            toggle_replace_plan(false, false, ReaderDisplayMode::Bilingual),
            ReplaceToggle::Apply {
                show_translation: true,
                display_mode: ReaderDisplayMode::Replace,
                trigger_translate: true,
            }
        );
        assert_eq!(
            toggle_replace_plan(false, true, ReaderDisplayMode::Bilingual),
            ReplaceToggle::Apply {
                show_translation: true,
                display_mode: ReaderDisplayMode::Replace,
                trigger_translate: false,
            }
        );
        assert_eq!(
            toggle_replace_plan(false, true, ReaderDisplayMode::Replace),
            ReplaceToggle::Apply {
                show_translation: true,
                display_mode: ReaderDisplayMode::Bilingual,
                trigger_translate: false,
            }
        );
        assert_eq!(
            replace_tip_key(true, true, ReaderDisplayMode::Replace),
            "detailPanel.translationNeedsConfig"
        );
        assert_eq!(
            replace_tip_key(false, true, ReaderDisplayMode::Replace),
            "detailPanel.bilingual"
        );
        assert_eq!(
            replace_tip_key(false, true, ReaderDisplayMode::Bilingual),
            "detailPanel.replaceOriginal"
        );
        assert_eq!(
            replace_tip_key(false, false, ReaderDisplayMode::Replace),
            "detailPanel.replaceOriginal"
        );
    }
}
