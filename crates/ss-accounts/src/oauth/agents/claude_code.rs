//! Claude Code: a browser login that is the CLI's own, and refresh.
//!
//! The browser login is not spoken here. The CLI's authorize link, PKCE pair,
//! loopback listener and token exchange all move between releases, so SkillStar
//! runs `claude auth login --claudeai` itself, in a config directory made for
//! the one login, and reads the sign-in back ([super::claude_code_login]).
//! Refresh stays SkillStar's own request.

use serde_json::Value;

use crate::oauth::TokenSet;
use crate::oauth::error::OAuthResult;
use crate::oauth::token::{self, TokenFlavor};

pub(crate) use super::claude_code_login::start;

pub(crate) const AGENT_ID: &str = "claude-code";

const TOKEN_ENDPOINT: &str = "https://console.anthropic.com/v1/oauth/token";
/// The Claude Code CLI's public OAuth client id.
const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";

/// The refresh request body, pure for testing.
pub(crate) fn refresh_body(refresh_token: &str) -> Value {
    serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh_token,
        "client_id": CLIENT_ID,
    })
}

/// Refresh a Claude Code credential.
pub(crate) fn refresh(tokens: &TokenSet) -> OAuthResult<TokenSet> {
    let refresh_token = crate::oauth::agents::refresh_token_of(AGENT_ID, tokens)?;
    let body = refresh_body(&refresh_token);
    let refreshed = token::post_json_tokens(TOKEN_ENDPOINT, &body, TokenFlavor::Snake)?;
    Ok(token::carry_over(tokens, refreshed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::error::OAuthError;
    use crate::oauth::token::classify_status;
    use serde_json::json;

    #[test]
    fn refresh_request_body_shape() {
        assert_eq!(
            refresh_body("refresh-1"),
            json!({
                "grant_type": "refresh_token",
                "refresh_token": "refresh-1",
                "client_id": "9d1c250a-e61b-44d9-88ed-5944d1962f5e",
            })
        );
        assert_eq!(
            TOKEN_ENDPOINT,
            "https://console.anthropic.com/v1/oauth/token"
        );
    }

    #[test]
    fn refresh_without_a_refresh_token_requires_a_login() {
        let error = refresh(&TokenSet::default()).expect_err("no refresh token");
        assert!(
            matches!(error, OAuthError::AuthRequired(_)),
            "got {error:?}"
        );
    }

    #[test]
    fn failure_classification_keeps_5xx_retryable() {
        assert!(matches!(
            classify_status(401, "{}"),
            OAuthError::AuthRequired(_)
        ));
        assert!(matches!(
            classify_status(400, "{\"error\":\"invalid_grant\"}"),
            OAuthError::AuthRequired(_)
        ));
        for status in [429, 500, 503] {
            assert!(
                matches!(classify_status(status, ""), OAuthError::Transient(_)),
                "{status} must stay retryable"
            );
        }
        assert!(matches!(classify_status(403, ""), OAuthError::Rejected(_)));
    }
}
