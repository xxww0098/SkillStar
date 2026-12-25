//! CheckInFace 与那一行读数。

use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::types::{CheckInOutcome, CheckInState};

#[derive(Clone, Debug, PartialEq)]
pub enum CheckInFace {
    Done {
        credit: Option<f64>,
        streak: Option<u32>,
    },
    Pending,
    Failed {
        message: Option<String>,
    },
    None,
}

/// 答案到此刻还作不作数：没问过、或过了 askAgainAt，读回「未签」（pending）。
pub fn check_in_face(state: Option<&CheckInState>, now: i64) -> CheckInFace {
    let Some(state) = state else {
        return CheckInFace::Pending;
    };
    if now >= state.ask_again_at {
        return CheckInFace::Pending;
    }
    match state.outcome {
        CheckInOutcome::Claimed | CheckInOutcome::Done => CheckInFace::Done {
            credit: state.credit,
            streak: state.streak.filter(|n| *n > 0),
        },
        CheckInOutcome::Failed => CheckInFace::Failed {
            message: state.message.clone(),
        },
        CheckInOutcome::Unavailable => CheckInFace::None,
        CheckInOutcome::NotYet => CheckInFace::Pending,
    }
}

fn credit_suffix(credit: Option<f64>) -> String {
    let Some(credit) = credit else {
        return String::new();
    };
    if !credit.is_finite() || credit <= 0.0 {
        return String::new();
    }
    let text = if credit.fract() == 0.0 {
        format!("{}", credit as i64)
    } else {
        let fixed = format!("{credit:.2}");
        let trimmed = fixed
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string();
        if trimmed.is_empty() {
            "0".to_string()
        } else {
            trimmed
        }
    };
    format!(" +{text}")
}

fn streak_suffix(locale: Locale, streak: Option<u32>) -> String {
    match streak {
        None => String::new(),
        Some(n) => format!(
            " · {}",
            tf(
                locale,
                "accountsPage.checkInStreak",
                &[("n", &n.to_string())]
            )
        ),
    }
}

/// 那一行的读数：今日已签到 +100 · 连续 52 天 / 今日未签到 / 签到失败 / 暂无签到活动。
pub fn check_in_line(locale: Locale, face: &CheckInFace) -> String {
    match face {
        CheckInFace::Done { credit, streak } => format!(
            "{}{}{}",
            t(locale, "accountsPage.checkInDone"),
            credit_suffix(*credit),
            streak_suffix(locale, *streak)
        ),
        CheckInFace::Failed { .. } => t(locale, "accountsPage.checkInFailed").to_string(),
        CheckInFace::None => t(locale, "accountsPage.checkInNone").to_string(),
        CheckInFace::Pending => t(locale, "accountsPage.checkInPending").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(outcome: CheckInOutcome, ask_again_at: i64) -> CheckInState {
        CheckInState {
            outcome,
            ask_again_at,
            ..Default::default()
        }
    }

    #[test]
    fn check_in_face_respects_expiry_and_outcomes() {
        assert_eq!(check_in_face(None, 100), CheckInFace::Pending);
        let s = state(CheckInOutcome::Claimed, 200);
        assert_eq!(
            check_in_face(Some(&s), 100),
            CheckInFace::Done {
                credit: None,
                streak: None
            }
        );
        assert_eq!(check_in_face(Some(&s), 200), CheckInFace::Pending);
        assert_eq!(
            check_in_face(Some(&state(CheckInOutcome::Unavailable, 200)), 100),
            CheckInFace::None
        );
        let failed = CheckInState {
            message: Some("boom".into()),
            ..state(CheckInOutcome::Failed, 200)
        };
        assert_eq!(
            check_in_face(Some(&failed), 100),
            CheckInFace::Failed {
                message: Some("boom".into())
            }
        );
    }

    #[test]
    fn check_in_line_formats_credit_and_streak() {
        let face = CheckInFace::Done {
            credit: Some(100.0),
            streak: Some(52),
        };
        let line = check_in_line(Locale::En, &face);
        assert!(line.contains("+100"), "got {line}");
        assert!(line.contains("52-day"), "got {line}");
        assert_eq!(
            check_in_line(Locale::En, &CheckInFace::Pending),
            t(Locale::En, "accountsPage.checkInPending")
        );
        assert_eq!(
            check_in_line(Locale::En, &CheckInFace::None),
            t(Locale::En, "accountsPage.checkInNone")
        );
        assert!(
            check_in_line(
                Locale::En,
                &CheckInFace::Done {
                    credit: Some(12.5),
                    streak: None
                }
            )
            .contains("+12.5")
        );
    }
}
