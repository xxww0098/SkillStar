//! Quota-read failures, classified the same three ways the login layer does:
//! the credential is gone, the provider is busy, or the provider answered
//! something we cannot read. Two more carry what those cannot: `ActionRequired`
//! is an answer the provider refused until the user settles something it
//! named, and `Learned` is any of these failures wrapped around the provider
//! state the read picked up before it failed.

use thiserror::Error;

use crate::usage::UsageAction;

#[derive(Debug, Error)]
pub enum UsageError {
    /// The credential no longer works (401 / revoked). The account layer marks
    /// the account `requires_reauth` and keeps the record.
    #[error("credential rejected: {0}")]
    AuthRequired(String),

    /// 429 / 5xx / transport: keep the last good snapshot and retry later.
    #[error("provider temporarily unavailable: {0}")]
    Transient(String),

    /// The endpoint answered something this crate cannot read (4xx, missing
    /// fields, a JSON shape change).
    #[error("usage unavailable: {0}")]
    Unreadable(String),

    /// The provider refused until the user settles something first, and said
    /// what: the reason in its own words, and the step it linked to when it
    /// gave a link. Durable like `Unreadable`; the credential is fine.
    #[error("usage unavailable: {message}")]
    ActionRequired {
        message: String,
        action: Option<UsageAction>,
    },

    /// The read failed after trying something the next read must not repeat
    /// (creating the provider's project). The provider state learned on the way
    /// travels with the failure, so the record remembers the attempt.
    #[error("{error}")]
    Learned {
        error: Box<UsageError>,
        provider_state: serde_json::Value,
    },

    /// No quota fetcher exists for this agent id.
    #[error("unsupported agent: {0}")]
    UnsupportedAgent(String),
}

impl UsageError {
    /// The failure itself: what a `Learned` wrapper carries, or this one.
    /// Everything that decides what a failure means (the step it offers,
    /// whether its reason goes on the row) goes through here, so what a failed
    /// read learned never changes how the failure is handled.
    pub fn cause(&self) -> &UsageError {
        match self {
            Self::Learned { error, .. } => error.cause(),
            other => other,
        }
    }

    /// The step the user has to take before this account can be read, when the
    /// provider named one and linked to it.
    pub fn action(&self) -> Option<&UsageAction> {
        match self.cause() {
            Self::ActionRequired { action, .. } => action.as_ref(),
            _ => None,
        }
    }

    /// The provider state a failed read learned before it failed, when it
    /// carried any back.
    pub fn learned_state(&self) -> Option<&serde_json::Value> {
        match self {
            Self::Learned { provider_state, .. } => Some(provider_state),
            _ => None,
        }
    }
}

#[cfg(test)]
impl UsageError {
    /// True when the failure is expected to clear on its own.
    pub fn is_transient(&self) -> bool {
        matches!(self.cause(), Self::Transient(_))
    }
}

pub type UsageResult<T> = std::result::Result<T, UsageError>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AccountError;
    use serde_json::json;

    #[test]
    fn a_refusal_with_a_step_reads_like_any_other_unreadable_answer() {
        let error = UsageError::ActionRequired {
            message: "antigravity: VALIDATION_REQUIRED: Verify your account".to_string(),
            action: Some(UsageAction {
                label: "Verify your account".to_string(),
                url: "https://accounts.example/verify".to_string(),
            }),
        };
        assert_eq!(
            error.to_string(),
            "usage unavailable: antigravity: VALIDATION_REQUIRED: Verify your account"
        );
        assert_eq!(error.action().map(|action| action.url.as_str()), Some("https://accounts.example/verify"));
        assert_eq!(error.learned_state(), None);
        assert!(!error.is_transient());
        assert!(
            matches!(AccountError::from(error), AccountError::Domain(message) if message.contains("VALIDATION_REQUIRED"))
        );
        assert!(
            UsageError::Unreadable("plain".to_string()).action().is_none(),
            "a failure the provider gave no link for offers no step"
        );
    }

    #[test]
    fn a_failure_that_learned_state_keeps_the_reason_it_wraps() {
        let state = json!({ "onboard_attempted": true });
        let unreadable = UsageError::Learned {
            error: Box::new(UsageError::Unreadable(
                "antigravity retrieveUserQuotaSummary: HTTP 403".to_string(),
            )),
            provider_state: state.clone(),
        };
        assert_eq!(
            unreadable.to_string(),
            "usage unavailable: antigravity retrieveUserQuotaSummary: HTTP 403",
            "the card reads the reason, not the wrapper"
        );
        assert_eq!(unreadable.learned_state(), Some(&state));
        assert_eq!(unreadable.action(), None);
        assert!(matches!(AccountError::from(unreadable), AccountError::Domain(_)));

        // A rejected credential stays a rejected credential through the wrapper:
        // the account layer must still mark it for a new login.
        let rejected = UsageError::Learned {
            error: Box::new(UsageError::AuthRequired("gone".to_string())),
            provider_state: state,
        };
        assert_eq!(rejected.to_string(), "credential rejected: gone");
        assert!(
            matches!(AccountError::from(rejected), AccountError::AuthRequired(message) if message == "gone")
        );
    }

    #[test]
    fn a_step_survives_the_wrapper() {
        let error = UsageError::Learned {
            error: Box::new(UsageError::ActionRequired {
                message: "antigravity: VALIDATION_REQUIRED: Verify your account".to_string(),
                action: Some(UsageAction {
                    label: "Verify your account".to_string(),
                    url: "https://accounts.example/verify".to_string(),
                }),
            }),
            provider_state: json!({ "onboard_attempted": true }),
        };
        assert_eq!(
            error.action().map(|action| action.url.as_str()),
            Some("https://accounts.example/verify"),
            "the wrapper must not cost the account its step"
        );
    }
}
