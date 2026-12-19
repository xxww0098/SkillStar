//! Anonymous GitHub-family HTTP through the health-ranked mirror chain.
//!
//! Authenticated requests (anything with `Authorization`) always go direct:
//! public accelerators must never see a GitHub App token (D-014 / D-050).
//!
//! A direct `api.github.com` answer is also where this machine's anonymous
//! budget is read. What it says about the requests left is copied to
//! [`github_api_cooldown`], and an answer that says the budget is spent
//! starts the cooldown right here, so every consumer sees the same one and
//! for exactly as long as GitHub named. An accelerator's answer describes the
//! accelerator's own budget and is not read.

use anyhow::{Context, Result};
use reqwest::header::HeaderMap;
use std::time::{Duration, Instant};

use crate::config::{github_health, github_mirror, github_rewrite};
use crate::infra::github_api_cooldown::{self, UNSAID_WINDOW_SECS};
use crate::infra::http_client::probe_http_client;

/// How long a 429 makes callers wait when it names no time: GitHub's
/// secondary limit asks for a minute.
const SECONDARY_LIMIT_SECS: u64 = 60;

/// How much of GitHub's own `message` is kept for display.
const DETAIL_MAX_CHARS: usize = 200;

/// Why the anonymous chain returned no response. `{error:#}` prints
/// `message`, which is what callers match on; the fields say what the last
/// candidate answered.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct AnonymousError {
    message: String,
    /// The status the last candidate answered with; `None` when it failed on
    /// the wire.
    pub status: Option<u16>,
    /// GitHub's own `message` for a rejected direct request, when it sent one.
    pub detail: Option<String>,
    /// When the direct answer says this machine's anonymous budget is spent:
    /// until when.
    pub rate_limited_until: Option<u64>,
}

impl AnonymousError {
    /// A failure the last candidate answered with, as
    /// [`get_anonymous_with_headers`] reports one.
    pub fn answered(
        url: &str,
        status: u16,
        detail: Option<&str>,
        rate_limited_until: Option<u64>,
    ) -> Self {
        Self {
            message: format!("{url} returned HTTP {status}"),
            status: Some(status),
            detail: detail.map(str::to_string),
            rate_limited_until,
        }
    }
}

/// GET `url` without credentials. GitHub-family hosts are tried through each
/// healthy accelerator first, then the original URL. Non-GitHub URLs go
/// direct. Failures of a wrap are recorded on the circuit breaker.
pub async fn get_anonymous(url: &str, timeout: Duration) -> Result<reqwest::Response> {
    get_anonymous_with_headers(url, timeout, &[]).await
}

pub async fn get_anonymous_with_headers(
    url: &str,
    timeout: Duration,
    headers: &[(&str, &str)],
) -> Result<reqwest::Response> {
    if headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("authorization"))
    {
        anyhow::bail!(
            "refusing to send an Authorization header through get_anonymous; use probe_http_client directly"
        );
    }

    let client = probe_http_client(timeout).context("Failed to build HTTP client")?;
    let now = github_api_cooldown::now_unix();
    let mut last_error: Option<anyhow::Error> = None;

    for candidate in anonymous_candidates(url) {
        let mut request = client.get(&candidate.url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let start = Instant::now();
        match request.send().await {
            Ok(response)
                if response.status().is_success() || response.status().is_redirection() =>
            {
                if let Some(mirror) = &candidate.mirror {
                    github_health::record_success(mirror, Some(start.elapsed().as_millis() as u64));
                } else {
                    github_api_cooldown::observe(response.headers(), now);
                }
                return Ok(response);
            }
            Ok(response) => {
                if let Some(mirror) = &candidate.mirror {
                    github_health::record_failure(mirror);
                }
                last_error = Some(anyhow::Error::new(
                    rejected(&candidate, response, now).await,
                ));
            }
            Err(err) => {
                if let Some(mirror) = &candidate.mirror {
                    github_health::record_failure(mirror);
                }
                let err = anyhow::Error::new(err);
                last_error = Some(anyhow::Error::new(AnonymousError {
                    message: format!("{} request failed: {err:#}", candidate.url),
                    status: None,
                    detail: None,
                    rate_limited_until: None,
                }));
            }
        }
    }

    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("No candidates to fetch {url}")))
}

/// The last word of a candidate that answered with a failure. Only the direct
/// answer is read: an accelerator's status and limits are its own.
async fn rejected(candidate: &Candidate, mut response: reqwest::Response, now: u64) -> AnonymousError {
    let status = response.status().as_u16();
    let message = format!("{} returned HTTP {status}", candidate.url);
    if candidate.mirror.is_some() {
        return AnonymousError {
            message,
            status: Some(status),
            detail: None,
            rate_limited_until: None,
        };
    }
    let headers = std::mem::take(response.headers_mut());
    github_api_cooldown::observe(&headers, now);
    // The body only carries GitHub's own message; one that cannot be read
    // still leaves the status to go on.
    let body = response.text().await.unwrap_or_default();
    let detail = github_message(&body);
    let rate_limited_until = rate_limit_deadline(status, &headers, detail.as_deref(), now);
    if let Some(reset_unix) = rate_limited_until {
        github_api_cooldown::record(reset_unix);
    }
    AnonymousError {
        message,
        status: Some(status),
        detail,
        rate_limited_until,
    }
}

/// How long a failed direct answer makes callers wait, when it says this
/// machine's anonymous budget is spent: a 429, a 403 with nothing left, or a
/// 403 that asks to wait or calls itself a rate limit (GitHub's secondary
/// limit). A 403 for any other reason is not a rate limit.
fn rate_limit_deadline(
    status: u16,
    headers: &HeaderMap,
    detail: Option<&str>,
    now: u64,
) -> Option<u64> {
    let reset = header_u64(headers, "x-ratelimit-reset").filter(|reset| *reset > now);
    let retry_after =
        header_u64(headers, "retry-after").map(|seconds| now.saturating_add(seconds));
    let says_rate_limit = detail.is_some_and(|message| message.contains("rate limit"));
    match status {
        429 => Some(retry_after.or(reset).unwrap_or(now + SECONDARY_LIMIT_SECS)),
        403 if header_u64(headers, "x-ratelimit-remaining") == Some(0) => {
            Some(reset.or(retry_after).unwrap_or(now + UNSAID_WINDOW_SECS))
        }
        403 if retry_after.is_some() => retry_after,
        403 if says_rate_limit => Some(reset.or(retry_after).unwrap_or(now + UNSAID_WINDOW_SECS)),
        _ => None,
    }
}

/// `message` of a JSON answer GitHub sends with a failure, capped for display.
fn github_message(body: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(body).ok()?;
    let message = value.get("message")?.as_str()?.trim();
    (!message.is_empty()).then(|| message.chars().take(DETAIL_MAX_CHARS).collect())
}

fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

struct Candidate {
    url: String,
    /// `Some` when this URL was produced by wrapping through an accelerator.
    mirror: Option<String>,
}

fn anonymous_candidates(url: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    if github_rewrite::is_anonymous_rewritable(url) {
        for mirror in github_mirror::candidate_mirror_urls() {
            if let Some(wrapped) = github_rewrite::wrap_with_mirror(url, &mirror)
                && wrapped != url
            {
                out.push(Candidate {
                    url: wrapped,
                    mirror: Some(mirror),
                });
            }
        }
    }
    out.push(Candidate {
        url: url.to_string(),
        mirror: None,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderMap, HeaderValue};

    #[test]
    fn non_github_urls_have_a_single_direct_candidate() {
        let candidates = anonymous_candidates("https://skills.sh/hot");
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].mirror.is_none());
        assert_eq!(candidates[0].url, "https://skills.sh/hot");
    }

    #[test]
    fn github_family_urls_try_wraps_before_direct_when_mirrors_enabled() {
        let _guard = crate::config::test_env_lock()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::TempDir::new().unwrap();
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", temp.path());
        }
        crate::config::github_mirror::save_config(
            &crate::config::github_mirror::GitHubMirrorConfig {
                enabled: true,
                preset_id: Some("ghproxy_vip".into()),
                custom_url: None,
                order: None,
            },
        )
        .unwrap();

        let candidates = anonymous_candidates(
            "https://raw.githubusercontent.com/octocat/Hello-World/master/README",
        );
        assert!(
            candidates.len() > 1,
            "enabled mirrors must produce wrap candidates plus the original"
        );
        assert!(
            candidates
                .first()
                .and_then(|c| c.mirror.as_deref())
                .is_some(),
            "first candidate should be a wrap"
        );
        assert!(
            candidates.last().unwrap().mirror.is_none(),
            "direct GitHub is the final authority"
        );
        assert!(
            candidates.iter().all(|c| !c.url.contains('@')),
            "candidates must stay credential-free"
        );

        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::remove_var("SKILLSTAR_DATA_DIR");
        }
    }

    fn deadline(status: u16, headers: &[(&'static str, &str)], detail: Option<&str>) -> Option<u64> {
        let mut map = HeaderMap::new();
        for (name, value) in headers {
            map.insert(*name, HeaderValue::from_str(value).unwrap());
        }
        rate_limit_deadline(status, &map, detail, 10_000)
    }

    /// The primary limit: nothing left, and the window GitHub named. That
    /// window is often minutes away — a fixed hour would hold the check far
    /// longer than GitHub does.
    #[test]
    fn a_spent_budget_waits_until_the_reset_github_named() {
        assert_eq!(
            deadline(
                403,
                &[
                    ("x-ratelimit-remaining", "0"),
                    ("x-ratelimit-reset", "10120")
                ],
                Some("API rate limit exceeded for 203.0.113.7.")
            ),
            Some(10_120)
        );
        // A reset already passed is no wait at all.
        assert_eq!(
            deadline(
                403,
                &[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "9000")],
                None
            ),
            Some(10_000 + UNSAID_WINDOW_SECS)
        );
    }

    /// Without numbers the answer still counts, for the conservative hour.
    #[test]
    fn a_spent_budget_without_numbers_waits_an_hour() {
        assert_eq!(
            deadline(403, &[("x-ratelimit-remaining", "0")], None),
            Some(10_000 + UNSAID_WINDOW_SECS)
        );
        assert_eq!(
            deadline(403, &[], Some("API rate limit exceeded for 203.0.113.7.")),
            Some(10_000 + UNSAID_WINDOW_SECS)
        );
    }

    /// GitHub's secondary limit asks for a minute, in `Retry-After`.
    #[test]
    fn a_secondary_limit_waits_only_as_long_as_asked() {
        assert_eq!(
            deadline(429, &[("retry-after", "60")], Some("You have exceeded a secondary rate limit.")),
            Some(10_060)
        );
        assert_eq!(deadline(429, &[], None), Some(10_000 + SECONDARY_LIMIT_SECS));
        assert_eq!(
            deadline(
                403,
                &[
                    ("x-ratelimit-remaining", "12"),
                    ("retry-after", "30")
                ],
                Some("You have exceeded a secondary rate limit.")
            ),
            Some(10_030)
        );
    }

    /// A 403 that is not about the budget must not silence every consumer
    /// for an hour.
    #[test]
    fn any_other_refusal_is_not_a_rate_limit() {
        assert_eq!(
            deadline(
                403,
                &[("x-ratelimit-remaining", "59"), ("x-ratelimit-reset", "13600")],
                Some("Resource not accessible by integration")
            ),
            None
        );
        assert_eq!(deadline(403, &[], Some("Forbidden")), None);
        assert_eq!(deadline(500, &[("x-ratelimit-remaining", "0")], None), None);
    }

    #[test]
    fn github_message_is_taken_from_json_and_capped() {
        assert_eq!(
            github_message(r#"{"message":"API rate limit exceeded","documentation_url":"x"}"#).as_deref(),
            Some("API rate limit exceeded")
        );
        assert_eq!(github_message("<html>502 Bad Gateway</html>"), None);
        assert_eq!(github_message(r#"{"message":"   "}"#), None);
        let long = format!(r#"{{"message":"{}"}}"#, "x".repeat(DETAIL_MAX_CHARS + 40));
        assert_eq!(
            github_message(&long).map(|message| message.chars().count()),
            Some(DETAIL_MAX_CHARS)
        );
    }

    /// The text callers print is the text they printed before the fields
    /// were added.
    #[test]
    fn the_error_prints_what_callers_match_on() {
        let wrapped = anyhow::Error::new(AnonymousError::answered(
            "https://api.github.com/x",
            404,
            Some("Not Found"),
            None,
        ));
        assert_eq!(
            format!("{wrapped:#}"),
            "https://api.github.com/x returned HTTP 404"
        );
        assert!(wrapped.downcast_ref::<AnonymousError>().is_some());
    }
}
