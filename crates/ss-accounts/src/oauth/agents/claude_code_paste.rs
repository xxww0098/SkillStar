//! What Claude Code's login link and the user's paste are read as.
//!
//! The login itself is [`super::claude_code_login`]. The CLI hands its browser
//! a link that comes straight back to its own listener, and prints another one
//! for signing in by hand. A paste is either the code that page shows
//! (`<code>#<state>`), or the loopback address the browser ended on. Both are
//! checked against the one link this login was given before the CLI sees them:
//! the CLI throws away a whole login over a state that does not match.

use url::Url;

use crate::oauth::error::{OAuthError, OAuthResult};
use crate::oauth::loopback::is_loopback_host;

const NOT_A_CODE: &str = "请粘贴授权页最后显示的那串代码（中间带 #）；浏览器打不开本机回调时，也可以粘贴地址栏里 http://localhost:…/callback?code=… 的完整地址";

const NOT_THIS_LOGIN: &str =
    "这不是本次登录的回调或授权码：请回到本次打开的授权页，复制它最后显示的那串代码（中间带 #）";

const NO_LISTENER: &str = "这次登录没有本机回调监听：请粘贴授权页最后显示的那串代码（中间带 #）";

/// The link the CLI opens for this login.
#[derive(Debug, Clone)]
pub(super) struct Link {
    /// What the browser is sent to.
    pub(super) url: String,
    /// The port on this machine the page sends the browser back to: the CLI's
    /// own listener. `None` for a page that shows a code to paste instead.
    pub(super) port: Option<u16>,
    pub(super) state: String,
}

/// What one link is, read off its query. Any `https://` line the CLI printed
/// that is not such a link is refused here rather than opened later.
pub(super) fn link_of(text: &str) -> OAuthResult<Link> {
    let url = text.trim().trim_matches('"').to_string();
    let parsed = Url::parse(&url)
        .map_err(|_| OAuthError::Other("claude auth login 给出的授权链接无法解析".to_string()))?;
    let query = |name: &str| {
        parsed
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    let port = query("redirect_uri").as_deref().and_then(loopback_port);
    Ok(Link {
        url,
        port,
        state: query("state").unwrap_or_default(),
    })
}

/// The port a link sends the browser back to on this machine, when it does.
fn loopback_port(redirect: &str) -> Option<u16> {
    let redirect = Url::parse(redirect).ok()?;
    if redirect.scheme() != "http" || !is_loopback_host(redirect.host_str()) {
        return None;
    }
    redirect.port_or_known_default()
}

/// What a paste can be handed to the CLI as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Paste {
    /// The code the sign-in page shows, `<code>#<state>`, typed into the CLI.
    Code(String),
    /// The loopback address a browser that could not reach this machine ended
    /// on, sent to the CLI's listener for it.
    Callback { port: u16, target: String },
}

/// Read a paste the way the CLI would: either the loopback address of this
/// login, or the code its sign-in page shows.
pub(super) fn parse_paste(text: &str, link: &Link) -> OAuthResult<Paste> {
    let text = unwrapped(text);
    if text.is_empty() {
        return Err(OAuthError::Rejected("粘贴的内容为空".to_string()));
    }
    if !text.starts_with("http://") && !text.starts_with("https://") {
        return pasted_code(text, link);
    }
    let url =
        Url::parse(text).map_err(|error| OAuthError::Rejected(format!("回调链接无效: {error}")))?;
    if !is_loopback_host(url.host_str()) {
        // A web address: the code rides in the address the sign-in page left
        // the browser on.
        return code_from_address(&url, link);
    }
    let port = link
        .port
        .ok_or_else(|| OAuthError::Rejected(NO_LISTENER.to_string()))?;
    if url.port() != Some(port) {
        return Err(OAuthError::Rejected(NOT_THIS_LOGIN.to_string()));
    }
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let has = |name: &str| {
        pairs
            .iter()
            .any(|(key, value)| key == name && !value.is_empty())
    };
    if !has("code") && !has("error") {
        return Err(OAuthError::Rejected("回调地址里没有授权码".to_string()));
    }
    if let Some(state) = pairs
        .iter()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value)
    {
        check_state(state, link)?;
    }
    Ok(Paste::Callback {
        port,
        target: format!("{}?{}", url.path(), url.query().unwrap_or_default()),
    })
}

/// The code out of a web address: after its `#`, or in its query.
fn code_from_address(url: &Url, link: &Link) -> OAuthResult<Paste> {
    if let Some(fragment) = url.fragment().filter(|fragment| fragment.contains('#')) {
        return pasted_code(fragment, link);
    }
    let field = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    match (field("code"), field("state")) {
        (Some(code), Some(state)) => pasted_code(&format!("{code}#{state}"), link),
        _ => Err(OAuthError::Rejected(NOT_A_CODE.to_string())),
    }
}

/// `<code>#<state>`, as the sign-in page shows it. The CLI splits on the first
/// `#` only, so the state may hold more of them.
fn pasted_code(text: &str, link: &Link) -> OAuthResult<Paste> {
    let Some((code, state)) = text.trim().split_once('#') else {
        return Err(OAuthError::Rejected(NOT_A_CODE.to_string()));
    };
    if code.is_empty() || state.is_empty() {
        return Err(OAuthError::Rejected(NOT_A_CODE.to_string()));
    }
    check_state(state, link)?;
    Ok(Paste::Code(format!("{code}#{state}")))
}

/// A paste that names another login's state is not this login's to finish.
fn check_state(pasted: &str, link: &Link) -> OAuthResult<()> {
    if !link.state.is_empty() && pasted != link.state {
        return Err(OAuthError::Rejected(NOT_THIS_LOGIN.to_string()));
    }
    Ok(())
}

/// A paste without the quotes, backticks or angle brackets an editor adds.
fn unwrapped(text: &str) -> &str {
    text.trim()
        .trim_matches(|character: char| matches!(character, '"' | '\'' | '`' | '<' | '>'))
        .trim()
}
