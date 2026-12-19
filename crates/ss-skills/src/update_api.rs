//! GitHub API fast path for update detection.
//!
//! For `github.com` sources a temp clone per repository can be replaced by a
//! few small REST calls: `GET /repos/{owner}/{repo}/git/trees/{ref}` lists the
//! commit SHA at the ref plus the tree SHA of every top-level directory; a
//! nested `skillPath` is resolved by requesting each subtree by its SHA, and a
//! root Skill by `git/commits/{sha}` → `tree.sha`. Those values equal what
//! `git rev-parse <ref>:<folder>` / `<ref>^{tree}` produce locally, which is
//! what the install lock records. The orchestration lives in
//! `crate::update_check`.
//!
//! Credentials never enter the git session (D-014). When the user already has
//! a SkillStar GitHub App session, that token is sent as an HTTP Bearer so
//! the request uses the authenticated 5 000/hour budget instead of the
//! anonymous 60/hour IP budget. Otherwise the call stays anonymous, and that
//! budget is shared with the release check: it counts every request, a
//! `304 Not Modified` included, so the ETag cache below saves bandwidth and
//! no quota. Once only a few requests are left in the hour the fast path
//! yields them ([`FastPathFailureKind::Yielded`]) and the check goes to git.
//! Private repositories, rate limits, network failures, and truncated trees
//! all fall back to the authenticated git fetch; a broken or unavailable API
//! therefore never degrades update correctness — only speed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use reqwest::StatusCode;
use reqwest::header::{ETAG, HeaderMap};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Per-call HTTP timeout.
pub const API_TIMEOUT: Duration = Duration::from_secs(10);

/// Remote subtree hashes for one repository, obtained from the Trees API.
///
/// `folders[""]` holds the Trees API top-level `sha`. When the API is
/// queried with a branch, `HEAD` or commit (the production path), GitHub puts
/// that **commit SHA** in `sha`, not the root tree SHA; queried with a tree
/// SHA it is that tree. Every other key is a direct child directory name and a
/// real git tree SHA — the same value `git rev-parse <ref>:<folder>` produces
/// locally. Deeper folders are not listed (the fetch is non-recursive);
/// consumers request each subtree by its SHA.
#[derive(Debug, Clone, Default)]
pub struct ApiRemoteTree {
    pub folders: HashMap<String, String>,
}

/// Why one Trees API call could not replace `git fetch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FastPathFailure {
    pub owner: String,
    pub repo: String,
    pub git_ref: String,
    pub kind: FastPathFailureKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FastPathFailureKind {
    /// GitHub `X-RateLimit-Remaining: 0` (or HTTP 429). The fast path should
    /// stay off until `reset_unix`.
    RateLimited {
        reset_unix: u64,
    },
    /// The anonymous budget is down to its last requests and the rest of the
    /// hour is left to the release check, which needs one. Same fallback as a
    /// rate limit; no cooldown, because the budget is not spent.
    Yielded,
    /// HTTP failure that is a designed fallback (private repo, missing ref).
    Http {
        status: u16,
    },
    Transport(String),
    Response(String),
}

impl FastPathFailure {
    fn transport(owner: &str, repo: &str, git_ref: &str, message: String) -> Self {
        Self {
            owner: owner.to_string(),
            repo: repo.to_string(),
            git_ref: git_ref.to_string(),
            kind: FastPathFailureKind::Transport(message),
        }
    }

    fn yielded(owner: &str, repo: &str, git_ref: &str) -> Self {
        Self {
            owner: owner.to_string(),
            repo: repo.to_string(),
            git_ref: git_ref.to_string(),
            kind: FastPathFailureKind::Yielded,
        }
    }

    fn response(owner: &str, repo: &str, git_ref: &str, message: String) -> Self {
        Self {
            owner: owner.to_string(),
            repo: repo.to_string(),
            git_ref: git_ref.to_string(),
            kind: FastPathFailureKind::Response(message),
        }
    }

    /// Private repos, missing refs, a yielded budget, and rate limits are the
    /// documented fallback — they are not operational faults.
    pub fn is_expected(&self) -> bool {
        match self.kind {
            FastPathFailureKind::RateLimited { .. } | FastPathFailureKind::Yielded => true,
            FastPathFailureKind::Http { status } => matches!(status, 401 | 403 | 404),
            FastPathFailureKind::Transport(_) | FastPathFailureKind::Response(_) => false,
        }
    }

    pub fn is_rate_limited(&self) -> bool {
        matches!(self.kind, FastPathFailureKind::RateLimited { .. })
    }
}

impl std::fmt::Display for FastPathFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            FastPathFailureKind::RateLimited { .. } => write!(
                formatter,
                "GitHub Trees API rate limited for {}/{}@{}",
                self.owner, self.repo, self.git_ref
            ),
            FastPathFailureKind::Yielded => write!(
                formatter,
                "GitHub Trees API yielded the remaining anonymous budget to the release check for {}/{}@{}",
                self.owner, self.repo, self.git_ref
            ),
            FastPathFailureKind::Http { status } => write!(
                formatter,
                "GitHub Trees API returned {status} for {}/{}@{}",
                self.owner, self.repo, self.git_ref
            ),
            FastPathFailureKind::Transport(message) | FastPathFailureKind::Response(message) => {
                write!(
                    formatter,
                    "{message} ({}/{}@{})",
                    self.owner, self.repo, self.git_ref
                )
            }
        }
    }
}

impl std::error::Error for FastPathFailure {}

/// Load the SkillStar GitHub App access token when a non-expired session
/// already exists. Missing, unreadable, or expired credentials yield `None`
/// and the caller stays anonymous — this path never starts a login.
pub(crate) fn optional_github_api_token() -> Option<String> {
    use crate::github_auth::{CredentialStore, FileCredentialStore};

    let credential = FileCredentialStore::default().load().ok().flatten()?;
    if credential
        .access_expires_at()
        .is_some_and(|expires_at| chrono::Utc::now() >= expires_at)
    {
        return None;
    }
    let token = credential.access_token();
    (!token.is_empty()).then(|| token.to_string())
}

/// Extract `(owner, repo)` from a GitHub clone URL.
///
/// Accepts `https://github.com/owner/repo(.git)`,
/// `git@github.com:owner/repo.git`, and `ssh://git@github.com/owner/repo.git`.
/// Returns `None` for every other host so the API fast path never sends
/// non-GitHub URLs to the GitHub API.
pub fn owner_repo_from_git_url(url: &str) -> Option<(String, String)> {
    let trimmed = url.trim().trim_end_matches('/');
    let (authority, path) = if let Some(rest) = trimmed.strip_prefix("https://") {
        let (authority, path) = rest.split_once('/')?;
        (authority.to_ascii_lowercase(), path)
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        let (authority, path) = rest.split_once('/')?;
        (authority.to_ascii_lowercase(), path)
    } else if let Some(rest) = trimmed.strip_prefix("git@") {
        let (authority, path) = rest.split_once(':')?;
        (authority.to_ascii_lowercase(), path)
    } else {
        let rest = trimmed.strip_prefix("ssh://")?;
        let rest = rest.trim_start_matches("git@");
        let (authority, path) = rest.split_once('/')?;
        (authority.to_ascii_lowercase(), path)
    };

    if authority != "github.com" {
        return None;
    }
    let mut parts = path.trim_end_matches(".git").split('/');
    let owner = parts.next()?.to_string();
    let repo = parts.next()?.to_string();
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some((owner, repo))
}

/// Parse the recursive Trees API response body into subtree hashes.
pub fn parse_tree_response(body: &str) -> Result<ApiRemoteTree> {
    let value: serde_json::Value =
        serde_json::from_str(body).with_context(|| "Failed to parse GitHub Trees API response")?;
    if value["truncated"].as_bool().unwrap_or(false) {
        return Err(anyhow!(
            "GitHub Trees API response was truncated (repository too large for the fast path)"
        ));
    }
    let mut folders = HashMap::new();
    if let Some(root_sha) = value["sha"].as_str() {
        folders.insert(String::new(), root_sha.to_string());
    }
    if let Some(entries) = value["tree"].as_array() {
        for entry in entries {
            if entry["type"].as_str() == Some("tree")
                && let (Some(path), Some(sha)) = (entry["path"].as_str(), entry["sha"].as_str())
            {
                folders.insert(path.to_string(), sha.to_string());
            }
        }
    }
    if folders.is_empty() {
        return Err(anyhow!(
            "GitHub Trees API response contained no tree entries"
        ));
    }
    Ok(ApiRemoteTree { folders })
}

/// Fetch the tree of one GitHub repository at `git_ref`.
///
/// `token` is the SkillStar GitHub App access token when the user is signed
/// in, or `None` for the anonymous budget. Every failure (private repo, rate
/// limit, network, truncation) returns an error so the caller can fall back
/// to the git fetch path.
pub async fn fetch_remote_subtree_hashes(
    owner: &str,
    repo: &str,
    git_ref: &str,
    token: Option<&str>,
) -> Result<ApiRemoteTree, FastPathFailure> {
    // Non-recursive on purpose: `?recursive=1` returns the whole repo tree
    // (multi-MB for large repos — stably/orca is ~5 MB), which blows the
    // per-call timeout on slow or proxied networks. The shallow listing is a
    // few KB and still carries the commit SHA plus every top-level dir; the
    // consumer walks deeper folders one subtree request at a time.
    let url = format!(
        "https://api.github.com/repos/{owner}/{repo}/git/trees/{}",
        urlencode_ref(git_ref)
    );
    let body = api_get(owner, repo, git_ref, &url, token).await?;
    parse_tree_response(&body)
        .map_err(|error| FastPathFailure::response(owner, repo, git_ref, error.to_string()))
}

/// Root tree SHA of one commit (`GET /repos/{o}/{r}/git/commits/{sha}`).
///
/// A Trees API call by branch puts the **commit** SHA in its top-level `sha`,
/// while the lock records `HEAD^{tree}` for a root Skill; this resolves the
/// former into the latter.
pub async fn fetch_commit_tree_sha(
    owner: &str,
    repo: &str,
    commit_sha: &str,
    token: Option<&str>,
) -> Result<String, FastPathFailure> {
    let url = format!(
        "https://api.github.com/repos/{owner}/{repo}/git/commits/{}",
        urlencode_ref(commit_sha)
    );
    let body = api_get(owner, repo, commit_sha, &url, token).await?;
    parse_commit_tree_response(&body)
        .map_err(|error| FastPathFailure::response(owner, repo, commit_sha, error.to_string()))
}

/// Parse a Git Commits API body into the commit's root tree SHA.
pub fn parse_commit_tree_response(body: &str) -> Result<String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .with_context(|| "Failed to parse GitHub Commits API response")?;
    value["tree"]["sha"]
        .as_str()
        .filter(|sha| !sha.is_empty())
        .map(str::to_string)
        .ok_or_else(|| anyhow!("GitHub Commits API response carried no tree SHA"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CachedApiResponse {
    etag: String,
    body: String,
}

fn url_cache_key(url: &str) -> String {
    Sha256::digest(url.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn cache_path_for_url(url: &str) -> PathBuf {
    ss_core::infra::paths::github_trees_cache_dir().join(format!("{}.json", url_cache_key(url)))
}

fn load_cached_response(url: &str) -> Option<CachedApiResponse> {
    let raw = std::fs::read_to_string(cache_path_for_url(url)).ok()?;
    let cached: CachedApiResponse = serde_json::from_str(&raw).ok()?;
    (!cached.etag.trim().is_empty() && !cached.body.is_empty()).then_some(cached)
}

fn store_cached_response(url: &str, etag: &str, body: &str) {
    let clean_etag = etag.trim();
    if clean_etag.is_empty() || body.is_empty() {
        return;
    }
    let payload = CachedApiResponse {
        etag: clean_etag.to_string(),
        body: body.to_string(),
    };
    let Ok(bytes) = serde_json::to_vec(&payload) else {
        return;
    };
    let path = cache_path_for_url(url);
    if let Err(error) = ss_core::infra::fs_ops::atomic_write(&path, &bytes) {
        tracing::debug!(target: "skills", "a cached API response could not be written: {error}");
    }
}

async fn api_get(
    owner: &str,
    repo: &str,
    git_ref: &str,
    url: &str,
    token: Option<&str>,
) -> Result<String, FastPathFailure> {
    let url = url.to_string();
    let cached = load_cached_response(&url);
    let mut headers = vec![
        (
            "User-Agent",
            concat!("SkillStar/", env!("CARGO_PKG_VERSION")),
        ),
        ("Accept", "application/vnd.github+json"),
        ("X-GitHub-Api-Version", "2022-11-28"),
    ];
    if let Some(entry) = &cached {
        headers.push(("If-None-Match", entry.etag.as_str()));
    }
    let response = if token.is_some() {
        // Authenticated REST never transits a public accelerator.
        let client = ss_core::infra::http_client::probe_http_client(API_TIMEOUT)
            .map_err(|error| FastPathFailure::transport(owner, repo, git_ref, error.to_string()))?;
        let mut request = client.get(&url);
        for (name, value) in &headers {
            request = request.header(*name, *value);
        }
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        request.send().await.map_err(|error| {
            FastPathFailure::transport(
                owner,
                repo,
                git_ref,
                format!("Failed to call GitHub Trees API: {error}"),
            )
        })?
    } else {
        // The anonymous budget is this machine's and the release check needs
        // one request of it: with only the reserve left, go to git now.
        if ss_core::infra::github_api_cooldown::reserved(ss_core::infra::github_api_cooldown::now_unix())
        {
            return Err(FastPathFailure::yielded(owner, repo, git_ref));
        }
        ss_core::infra::github_http::get_anonymous_with_headers(&url, API_TIMEOUT, &headers)
            .await
            .map_err(|error| failure_from_chain(&error, owner, repo, git_ref))?
    };
    let status = response.status();
    if status == StatusCode::NOT_MODIFIED
        && let Some(entry) = cached
    {
        return Ok(entry.body);
    }
    if !status.is_success() {
        let failure = classify_http_failure(
            status.as_u16(),
            header_u64(response.headers(), "x-ratelimit-remaining"),
            header_u64(response.headers(), "x-ratelimit-reset"),
            owner,
            repo,
            git_ref,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        );
        return Err(failure);
    }
    let response_etag = response
        .headers()
        .get(ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let body = response.text().await.map_err(|error| {
        FastPathFailure::transport(
            owner,
            repo,
            git_ref,
            format!("Failed to read GitHub Trees API response: {error}"),
        )
    })?;
    if let Some(etag) = response_etag {
        store_cached_response(&url, &etag, &body);
    }
    Ok(body)
}

/// What the anonymous chain's failure means for the fast path. The chain has
/// already read the answer and started the cooldown when the budget was
/// spent; the rest is a transport failure.
fn failure_from_chain(
    error: &anyhow::Error,
    owner: &str,
    repo: &str,
    git_ref: &str,
) -> FastPathFailure {
    match error.downcast_ref::<ss_core::infra::github_http::AnonymousError>() {
        Some(rejection) if let Some(reset_unix) = rejection.rate_limited_until => FastPathFailure {
            owner: owner.to_string(),
            repo: repo.to_string(),
            git_ref: git_ref.to_string(),
            kind: FastPathFailureKind::RateLimited { reset_unix },
        },
        _ => FastPathFailure::transport(
            owner,
            repo,
            git_ref,
            format!("Failed to call GitHub Trees API: {error:#}"),
        ),
    }
}

pub(crate) fn classify_http_failure(
    status: u16,
    rate_limit_remaining: Option<u64>,
    rate_limit_reset: Option<u64>,
    owner: &str,
    repo: &str,
    git_ref: &str,
    now_unix: u64,
) -> FastPathFailure {
    let rate_limited = status == 429 || rate_limit_remaining == Some(0);
    let kind = if rate_limited {
        FastPathFailureKind::RateLimited {
            reset_unix: rate_limit_reset.unwrap_or(now_unix.saturating_add(3600)),
        }
    } else {
        FastPathFailureKind::Http { status }
    };
    FastPathFailure {
        owner: owner.to_string(),
        repo: repo.to_string(),
        git_ref: git_ref.to_string(),
        kind,
    }
}

fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

/// Percent-encode a ref for the URL path. GitHub refs are usually safe
/// (`main`, `v1.2.3`) but tags can contain slashes; keep it minimal and
/// correct for the common cases.
fn urlencode_ref(git_ref: &str) -> String {
    let mut encoded = String::with_capacity(git_ref.len());
    for byte in git_ref.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etag_cache_roundtrips_under_github_trees_cache_dir() {
        let _sandbox = crate::test_sandbox::Sandbox::new();
        let url = "https://api.github.com/repos/acme/tools/git/trees/HEAD";
        assert!(load_cached_response(url).is_none());
        store_cached_response(url, "W/\"abc123\"", r#"{"sha":"deadbeef","tree":[]}"#);
        let cached = load_cached_response(url).expect("cached response");
        assert_eq!(cached.etag, "W/\"abc123\"");
        assert!(cached.body.contains("deadbeef"));
        assert!(
            cache_path_for_url(url).starts_with(ss_core::infra::paths::github_trees_cache_dir())
        );
    }

    #[test]
    fn owner_repo_parsing() {
        for (url, expected) in [
            ("https://github.com/owner/repo", Some(("owner", "repo"))),
            ("https://github.com/owner/repo.git", Some(("owner", "repo"))),
            ("https://github.com/owner/repo/", Some(("owner", "repo"))),
            ("git@github.com:owner/repo.git", Some(("owner", "repo"))),
            (
                "ssh://git@github.com/owner/repo.git",
                Some(("owner", "repo")),
            ),
            ("https://gitlab.com/owner/repo", None),
            ("https://github.com/owner", None),
            ("https://github.com/", None),
            ("", None),
            (
                "https://github.com/owner/repo/tree/main/skills",
                Some(("owner", "repo")),
            ),
        ] {
            let got = owner_repo_from_git_url(url);
            let expected = expected.map(|(o, r)| (o.to_string(), r.to_string()));
            assert_eq!(got, expected, "url {url:?}");
        }
    }

    #[test]
    fn tree_response_parses_subtree_hashes() {
        let body = r#"{
            "sha": "root-tree-sha",
            "truncated": false,
            "tree": [
                {"path": "skills", "mode": "040000", "type": "tree", "sha": "skills-tree"},
                {"path": "skills/demo", "mode": "040000", "type": "tree", "sha": "demo-tree"},
                {"path": "skills/demo/SKILL.md", "mode": "100644", "type": "blob", "sha": "blob-sha"},
                {"path": "README.md", "mode": "100644", "type": "blob", "sha": "readme-sha"}
            ]
        }"#;

        let tree = parse_tree_response(body).expect("valid response parses");
        // Production queries use a branch/commit, and GitHub then puts that
        // commit SHA in `sha`. The parser still stores whatever the API
        // returned at the root; the checker accepts either object type.
        assert_eq!(
            tree.folders.get("").map(String::as_str),
            Some("root-tree-sha")
        );
        assert_eq!(
            tree.folders.get("skills").map(String::as_str),
            Some("skills-tree")
        );
        assert_eq!(
            tree.folders.get("skills/demo").map(String::as_str),
            Some("demo-tree")
        );
        // Blobs are not subtrees.
        assert_eq!(
            tree.folders.get("skills/demo/SKILL.md").map(String::as_str),
            None
        );
        // Missing folder → unknown (caller preserves the badge).
        assert_eq!(tree.folders.get("gone").map(String::as_str), None);
    }

    /// Shape of `GET /repos/{o}/{r}/git/commits/{sha}`: the root tree a lock
    /// stores is `tree.sha`, not the top-level commit `sha`.
    #[test]
    fn commit_response_yields_the_root_tree_sha() {
        let body = r#"{
            "sha": "7638417db6d59f3c431d3e1f261cc637155684cd",
            "node_id": "C_kwDOAAAAAA",
            "url": "https://api.github.com/repos/o/r/git/commits/7638417db6d59f3c431d3e1f261cc637155684cd",
            "author": {"name": "A", "email": "a@example.com", "date": "2026-10-01T00:00:00Z"},
            "committer": {"name": "A", "email": "a@example.com", "date": "2026-10-01T00:00:00Z"},
            "message": "update",
            "tree": {
                "url": "https://api.github.com/repos/o/r/git/trees/691272480426f78a0138979dd3ce63b77f706feb",
                "sha": "691272480426f78a0138979dd3ce63b77f706feb"
            },
            "parents": [],
            "verification": {"verified": false, "reason": "unsigned", "signature": null, "payload": null}
        }"#;
        assert_eq!(
            parse_commit_tree_response(body).unwrap(),
            "691272480426f78a0138979dd3ce63b77f706feb"
        );
        assert!(parse_commit_tree_response(r#"{"sha":"x"}"#).is_err());
    }

    #[test]
    fn truncated_response_is_rejected() {
        let body = r#"{"sha":"x","truncated":true,"tree":[]}"#;
        assert!(parse_tree_response(body).is_err());
    }

    #[test]
    fn url_encoding_keeps_safe_refs() {
        assert_eq!(urlencode_ref("main"), "main");
        assert_eq!(urlencode_ref("release/v1.2.3"), "release/v1.2.3");
        assert_eq!(urlencode_ref("a b"), "a%20b");
    }

    #[test]
    fn exhausted_rate_limit_is_expected_and_names_the_reset() {
        let failure = classify_http_failure(403, Some(0), Some(1_700_000_000), "o", "r", "main", 1);
        assert!(failure.is_expected());
        assert!(failure.is_rate_limited());
        assert_eq!(
            failure.kind,
            FastPathFailureKind::RateLimited {
                reset_unix: 1_700_000_000
            }
        );
        assert_eq!(
            failure.to_string(),
            "GitHub Trees API rate limited for o/r@main"
        );
    }

    #[test]
    fn rate_limit_without_reset_header_cools_down_for_an_hour() {
        let failure = classify_http_failure(429, None, None, "o", "r", "main", 100);
        assert_eq!(
            failure.kind,
            FastPathFailureKind::RateLimited { reset_unix: 3700 }
        );
    }

    #[test]
    fn private_or_missing_repos_are_expected_fallbacks() {
        for status in [401_u16, 403, 404] {
            let failure = classify_http_failure(status, Some(12), None, "o", "r", "main", 1);
            assert!(failure.is_expected(), "status {status}");
            assert!(!failure.is_rate_limited(), "status {status}");
            assert_eq!(failure.kind, FastPathFailureKind::Http { status });
        }
    }

    #[test]
    fn unexpected_http_failures_stay_loud() {
        let failure = classify_http_failure(500, Some(12), None, "o", "r", "main", 1);
        assert!(!failure.is_expected());
        assert!(!failure.is_rate_limited());
    }

    #[test]
    fn a_yield_is_an_expected_fallback_and_not_a_rate_limit() {
        let failure = FastPathFailure::yielded("o", "r", "main");
        assert!(failure.is_expected());
        assert!(!failure.is_rate_limited());
        assert_eq!(failure.kind, FastPathFailureKind::Yielded);
        assert_eq!(
            failure.to_string(),
            "GitHub Trees API yielded the remaining anonymous budget to the release check for o/r@main"
        );
    }

    /// An anonymous 403 that says the budget is spent is a rate limit with the
    /// reset GitHub named — not a transport failure that every group retries.
    #[test]
    fn a_spent_budget_from_the_chain_is_a_rate_limit() {
        let rejection = ss_core::infra::github_http::AnonymousError::answered(
            "https://api.github.com/repos/o/r/git/trees/main",
            403,
            Some("API rate limit exceeded for 203.0.113.7."),
            Some(1_700_000_000),
        );
        let failure = failure_from_chain(
            &anyhow::Error::new(rejection),
            "o",
            "r",
            "main",
        );
        assert!(failure.is_rate_limited());
        assert_eq!(
            failure.kind,
            FastPathFailureKind::RateLimited {
                reset_unix: 1_700_000_000
            }
        );

        let refused = ss_core::infra::github_http::AnonymousError::answered(
            "https://api.github.com/repos/o/r/git/trees/main",
            403,
            Some("Resource not accessible by integration"),
            None,
        );
        let failure = failure_from_chain(&anyhow::Error::new(refused), "o", "r", "main");
        assert!(!failure.is_rate_limited());
        assert_eq!(
            failure.kind,
            FastPathFailureKind::Transport(
                "Failed to call GitHub Trees API: https://api.github.com/repos/o/r/git/trees/main returned HTTP 403".to_string()
            )
        );

        let offline = anyhow::anyhow!("boom");
        let failure = failure_from_chain(&offline, "o", "r", "main");
        assert_eq!(
            failure.kind,
            FastPathFailureKind::Transport("Failed to call GitHub Trees API: boom".to_string())
        );
    }
}
