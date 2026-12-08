//! Loopback callback listener for the `LocalCallback` login flow (RFC 8252).
//!
//! The server binds `127.0.0.1` only, refuses anything it did not have to read
//! (it only looks at a request's path and query string, never a body), and
//! hands the callback to whoever is waiting. The same [`LoopbackCallback`]
//! shape is what a pasted callback URL or bare authorization code parses into,
//! so the manual path and the listener path converge before any token exchange
//! happens.
//!
//! This is the one place in the crate that talks plain TCP: the listener is
//! local, so it deliberately bypasses `probe_http_client` and its proxy
//! configuration.

use std::collections::BTreeMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tiny_http::{Header, Response, Server};
use url::Url;

use crate::oauth::error::{OAuthError, OAuthResult};

/// Path providers redirect back to by default.
pub const CALLBACK_PATH: &str = "/auth/callback";

/// One callback's query parameters, exactly as the provider sent them.
pub type QueryMap = BTreeMap<String, String>;

/// One callback: the path the browser was sent to, and the query that came
/// with it.
///
/// The path is empty when nothing named one (a pasted query string or a bare
/// code). Most providers only need the query; a token endpoint that compares
/// the redirect URI against the address the browser actually landed on
/// (Kiro's portal appends `login_option` to it) needs both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoopbackCallback {
    pub path: String,
    pub query: QueryMap,
}

/// How long a login may wait for its callback before the flow gives up.
pub const CALLBACK_TIMEOUT: Duration = Duration::from_secs(600);

/// How long one listener wakeup waits before re-checking the other door.
const WAIT_SLICE: Duration = Duration::from_millis(200);

const SUCCESS_PAGE: &str = r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><title>登录完成</title>
<style>body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;
background:#0f1115;color:#e8eaf0;font:15px/1.6 -apple-system,"PingFang SC",sans-serif}
main{text-align:center}h1{margin:0 0 8px;font-size:20px}p{margin:0;color:#98a2b3}</style></head>
<body><main><h1>登录成功</h1><p>可以关闭此页面，回到 SkillStar。</p></main></body></html>"#;

const INVALID_PAGE: &str = r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><title>回调无效</title>
<style>body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;
background:#0f1115;color:#e8eaf0;font:15px/1.6 -apple-system,"PingFang SC",sans-serif}
main{text-align:center}h1{margin:0 0 8px;font-size:20px}p{margin:0;color:#98a2b3}</style></head>
<body><main><h1>回调无效</h1><p>这个地址没有携带授权参数，请重新从 SkillStar 发起登录。</p></main></body></html>"#;

/// A listener on `127.0.0.1` that hands over the first callback.
pub struct LoopbackServer {
    server: Server,
    port: u16,
    /// The path the provider redirects to. A registered desktop client pins it
    /// (Google's wants `/oauth-callback`), so it travels with the listener
    /// instead of being assumed at the response site.
    path: &'static str,
}

impl std::fmt::Debug for LoopbackServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoopbackServer")
            .field("port", &self.port)
            .field("path", &self.path)
            .finish()
    }
}

impl LoopbackServer {
    /// Bind the first free port from `preferred`, else an OS-assigned one, with
    /// the default callback path.
    ///
    /// A provider that pinned a redirect URI needs its port to win, so the
    /// caller passes its candidates in priority order and a busy port simply
    /// means "try the next one".
    pub fn bind(preferred: &[u16]) -> OAuthResult<Self> {
        Self::bind_with(preferred, CALLBACK_PATH)
    }

    /// Bind with an explicit callback path, for a client whose registered
    /// redirect URI is not ours to choose.
    ///
    /// When every candidate is busy the listener falls back to an OS-assigned
    /// port: fine for a provider that redirects wherever it is told.
    pub fn bind_with(preferred: &[u16], path: &'static str) -> OAuthResult<Self> {
        match Self::bind_fixed(preferred, path) {
            Ok(server) => Ok(server),
            Err(error) => {
                tracing::debug!(%error, "loopback callback ports are busy, asking the OS for one");
                bind_port(0, path).ok_or_else(|| {
                    OAuthError::Other("无法在 127.0.0.1 上启动本机回调服务器".to_string())
                })
            }
        }
    }

    /// Bind the first free port from `fixed` and nothing else.
    ///
    /// For a provider that only redirects back to ports it knows about: an
    /// OS-assigned port would never be reached, so the login would sit until
    /// it timed out. Refusing here names the ports while the user can still
    /// free one.
    pub fn bind_fixed(fixed: &[u16], path: &'static str) -> OAuthResult<Self> {
        fixed
            .iter()
            .find_map(|port| {
                let server = bind_port(*port, path);
                if server.is_none() {
                    tracing::debug!(port, "loopback callback port is busy, trying the next one");
                }
                server
            })
            .ok_or_else(|| {
                OAuthError::Other(format!(
                    "本机回调端口均被占用（{}）",
                    fixed
                        .iter()
                        .map(u16::to_string)
                        .collect::<Vec<_>>()
                        .join("、")
                ))
            })
    }

    /// The port actually bound.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The scheme and authority of the redirect URI, with no path.
    pub fn origin(&self) -> String {
        format!("http://localhost:{}", self.port())
    }

    /// The redirect URI handed to the provider.
    pub fn redirect_uri(&self) -> String {
        format!("{}{}", self.origin(), self.path)
    }

    /// Wait for the callback through either door: the browser reaching the
    /// listener, or a callback URL / code the user pasted (which
    /// submit_callback parks on `pasted`). Gives up after `timeout`, and
    /// immediately when `stop` turns true (a cancelled login).
    pub fn wait_for_callback(
        &self,
        pasted: &mpsc::Receiver<LoopbackCallback>,
        timeout: Duration,
        stop: impl Fn() -> bool,
    ) -> OAuthResult<LoopbackCallback> {
        let deadline = Instant::now() + timeout;
        loop {
            if stop() {
                return Err(OAuthError::Rejected("登录已取消".to_string()));
            }
            if let Ok(callback) = pasted.try_recv() {
                return Ok(callback);
            }
            if Instant::now() >= deadline {
                return Err(OAuthError::Rejected(
                    "等待本机回调超时，请重新发起登录".to_string(),
                ));
            }
            if let Some(callback) = self.recv_callback(WAIT_SLICE)? {
                return Ok(callback);
            }
        }
    }

    /// [`Self::wait_for_callback`] for a flow that only reads the query.
    pub fn wait_for_query(
        &self,
        pasted: &mpsc::Receiver<LoopbackCallback>,
        timeout: Duration,
        stop: impl Fn() -> bool,
    ) -> OAuthResult<QueryMap> {
        self.wait_for_callback(pasted, timeout, stop)
            .map(|callback| callback.query)
    }

    /// Wait up to `wait` for one callback that carries a query string.
    ///
    /// Returns `Ok(None)` when the wait elapsed, or when the request had no
    /// query (a favicon probe, say); the caller loops until its own deadline.
    ///
    /// Only a callback that carries a code gets the success page. One without
    /// (a login the user denied, or left unfinished) is still handed over —
    /// the flow names the reason — but the browser must not be told the login
    /// succeeded.
    pub fn recv_callback(&self, wait: Duration) -> OAuthResult<Option<LoopbackCallback>> {
        match self.server.recv_timeout(wait) {
            Ok(None) => Ok(None),
            Ok(Some(request)) => {
                let callback = callback_of(request.url());
                let code_arrived = callback
                    .as_ref()
                    .is_some_and(|callback| has_code(&callback.query));
                respond(
                    request,
                    if code_arrived { 200 } else { 400 },
                    if code_arrived {
                        SUCCESS_PAGE
                    } else {
                        INVALID_PAGE
                    },
                );
                Ok(callback)
            }
            Err(error) => Err(OAuthError::Other(format!(
                "本机回调服务器读取失败: {error}"
            ))),
        }
    }
}

/// Whether a callback carries an authorization code. Every loopback flow in
/// this crate reads one, so its absence never adds up to a finished login.
fn has_code(query: &QueryMap) -> bool {
    query.get("code").is_some_and(|code| !code.is_empty())
}

fn bind_port(port: u16, path: &'static str) -> Option<LoopbackServer> {
    let server = Server::http(("127.0.0.1", port)).ok()?;
    let port = server.server_addr().to_ip()?.port();
    Some(LoopbackServer { server, port, path })
}

fn callback_of(url: &str) -> Option<LoopbackCallback> {
    let (path, query) = url.split_once('?')?;
    let map: QueryMap = url::form_urlencoded::parse(query.as_bytes())
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    (!map.is_empty()).then(|| LoopbackCallback {
        path: path.to_string(),
        query: map,
    })
}

fn respond(request: tiny_http::Request, status: u16, body: &str) {
    let mut response = Response::from_string(body).with_status_code(status);
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]) {
        response = response.with_header(header);
    }
    if let Ok(header) = Header::from_bytes(&b"Connection"[..], &b"close"[..]) {
        response = response.with_header(header);
    }
    // The callback's code is already taken by the time this answers; a browser
    // that cannot be answered is left with its own connection error.
    if let Err(error) = request.respond(response) {
        tracing::debug!(target: "accounts", error = %error, "the browser's callback page could not be delivered");
    }
}

/// Parse what the user pasted into the same callback the listener produces.
///
/// Accepts a callback URL, a `code=...` query string, or a bare authorization
/// code. Only a URL names a path; the other two carry none. A URL must point
/// at this machine: a callback link for someone else's host is a phishing
/// attempt, not a login.
pub fn parse_callback(text: &str) -> OAuthResult<LoopbackCallback> {
    let trimmed = trim_pasted(text);
    if trimmed.is_empty() {
        return Err(OAuthError::Rejected("粘贴的回调内容为空".to_string()));
    }
    if trimmed.contains("://") {
        let url = Url::parse(trimmed)
            .map_err(|error| OAuthError::Rejected(format!("回调链接无效: {error}")))?;
        if !is_loopback_host(url.host_str()) {
            return Err(OAuthError::Rejected(format!(
                "只接受 127.0.0.1/localhost 的回调链接，收到: {}",
                url.host_str().unwrap_or("(缺少主机)")
            )));
        }
        let map: QueryMap = url
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        if map.is_empty() {
            return Err(OAuthError::Rejected(
                "回调链接里没有查询参数".to_string(),
            ));
        }
        return Ok(LoopbackCallback {
            path: url.path().to_string(),
            query: map,
        });
    }
    let query = if trimmed.starts_with("code=") {
        let map: QueryMap = url::form_urlencoded::parse(trimmed.as_bytes())
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        if map.get("code").is_some_and(|code| !code.is_empty()) {
            map
        } else {
            return Err(OAuthError::Rejected("粘贴的查询串里没有 code".to_string()));
        }
    } else {
        if trimmed.chars().any(char::is_whitespace) {
            return Err(OAuthError::Rejected(
                "粘贴的授权码不能包含空白字符".to_string(),
            ));
        }
        QueryMap::from([("code".to_string(), trimmed.to_string())])
    };
    Ok(LoopbackCallback {
        path: String::new(),
        query,
    })
}

fn trim_pasted(text: &str) -> &str {
    text.trim()
        .trim_matches(|character: char| {
            matches!(character, '"' | '\'' | '`' | '<' | '>')
        })
        .trim()
}

/// Whether a URL's host is this machine, as the providers name it in their
/// loopback redirects.
pub(crate) fn is_loopback_host(host: Option<&str>) -> bool {
    matches!(
        host,
        Some("127.0.0.1") | Some("localhost") | Some("::1") | Some("[::1]")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    #[test]
    fn pasted_url_becomes_a_callback_with_its_path_and_query() {
        let callback =
            parse_callback("http://localhost:1455/auth/callback?code=abc&state=s1").expect("parse");
        assert_eq!(callback.path, "/auth/callback");
        assert_eq!(callback.query.get("code").map(String::as_str), Some("abc"));
        assert_eq!(callback.query.get("state").map(String::as_str), Some("s1"));
    }

    #[test]
    fn pasted_ipv4_and_ipv6_loopback_urls_are_accepted() {
        assert!(parse_callback("http://127.0.0.1:1455/auth/callback?code=a").is_ok());
        assert!(parse_callback("http://[::1]:1455/auth/callback?code=a").is_ok());
    }

    #[test]
    fn pasted_foreign_host_is_refused() {
        let error = parse_callback("https://evil.example/auth/callback?code=abc")
            .expect_err("foreign host must be refused");
        assert!(matches!(error, OAuthError::Rejected(_)), "got {error:?}");
        assert!(error.to_string().contains("127.0.0.1"));
    }

    #[test]
    fn a_bare_code_carries_a_query_and_no_path() {
        let callback = parse_callback("  abc123-_.~  ").expect("parse");
        assert_eq!(callback.query.len(), 1);
        assert_eq!(callback.query.get("code").map(String::as_str), Some("abc123-_.~"));
        assert_eq!(callback.path, "");
    }

    #[test]
    fn wrapped_code_and_query_string_are_accepted() {
        let quoted = parse_callback("\"abc123\"").expect("quoted");
        assert_eq!(quoted.query.get("code").map(String::as_str), Some("abc123"));

        let query = parse_callback("code=abc&state=s1").expect("query string");
        assert_eq!(query.query.get("code").map(String::as_str), Some("abc"));
        assert_eq!(query.query.get("state").map(String::as_str), Some("s1"));
        assert_eq!(query.path, "", "a pasted query string names no path");
    }

    #[test]
    fn blank_paste_is_rejected() {
        assert!(matches!(
            parse_callback("   "),
            Err(OAuthError::Rejected(_))
        ));
        assert!(matches!(
            parse_callback("abc def"),
            Err(OAuthError::Rejected(_))
        ));
        assert!(matches!(
            parse_callback("http://localhost:1455/auth/callback"),
            Err(OAuthError::Rejected(_))
        ));
    }

    #[test]
    fn pasted_callback_finishes_the_wait_without_a_browser() {
        let server = LoopbackServer::bind(&[]).expect("bind");
        let (pasted, pasted_rx) = mpsc::channel();
        pasted
            .send(LoopbackCallback {
                path: "/auth/callback".to_string(),
                query: QueryMap::from([("code".to_string(), "abc".to_string())]),
            })
            .expect("park the paste");

        let query = server
            .wait_for_query(&pasted_rx, CALLBACK_TIMEOUT, || false)
            .expect("pasted callback");
        assert_eq!(query.get("code").map(String::as_str), Some("abc"));

        // The same paste keeps its path for a flow that needs it.
        let (pasted, pasted_rx) = mpsc::channel();
        pasted
            .send(LoopbackCallback {
                path: "/oauth/callback".to_string(),
                query: QueryMap::from([("code".to_string(), "abc".to_string())]),
            })
            .expect("park the paste");
        let callback = server
            .wait_for_callback(&pasted_rx, CALLBACK_TIMEOUT, || false)
            .expect("pasted callback");
        assert_eq!(callback.path, "/oauth/callback");
    }

    #[test]
    fn a_silent_callback_door_times_out() {
        let server = LoopbackServer::bind(&[]).expect("bind");
        let (_pasted, pasted_rx) = mpsc::channel();
        let error = server
            .wait_for_query(&pasted_rx, Duration::from_millis(50), || false)
            .expect_err("nothing arrives");
        assert!(matches!(error, OAuthError::Rejected(_)), "got {error:?}");
        assert!(error.to_string().contains("超时"));
    }

    #[test]
    fn a_cancelled_wait_stops_immediately() {
        let server = LoopbackServer::bind(&[]).expect("bind");
        let (_pasted, pasted_rx) = mpsc::channel();
        let error = server
            .wait_for_query(&pasted_rx, CALLBACK_TIMEOUT, || true)
            .expect_err("cancelled");
        assert!(matches!(error, OAuthError::Rejected(_)), "got {error:?}");
        assert!(error.to_string().contains("已取消"));
    }

    #[test]
    fn redirect_uri_matches_the_bound_port() {
        let server = LoopbackServer::bind(&[]).expect("bind");
        assert_eq!(server.origin(), format!("http://localhost:{}", server.port()));
        assert_eq!(
            server.redirect_uri(),
            format!("http://localhost:{}/auth/callback", server.port())
        );
    }

    #[test]
    fn a_registered_callback_path_travels_with_the_listener() {
        let server = LoopbackServer::bind_with(&[], "/oauth-callback").expect("bind");
        assert_eq!(
            server.redirect_uri(),
            format!("http://localhost:{}/oauth-callback", server.port())
        );
        assert_eq!(
            server.origin(),
            format!("http://localhost:{}", server.port()),
            "the origin never carries the path"
        );

        // A pasted callback for that path parses into the same callback.
        let callback = parse_callback(&format!(
            "http://localhost:{}/oauth-callback?code=abc&state=s1",
            server.port()
        ))
        .expect("parse");
        assert_eq!(callback.path, "/oauth-callback");
        assert_eq!(callback.query.get("code").map(String::as_str), Some("abc"));
    }

    #[test]
    fn busy_preferred_port_falls_through() {
        // Hold one port with a plain listener, then ask the server for it.
        let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind taken port");
        let taken_port = taken.local_addr().expect("addr").port();
        let server = LoopbackServer::bind(&[taken_port]).expect("bind other port");
        assert_ne!(server.port(), taken_port);
    }

    #[test]
    fn a_fixed_bind_takes_a_listed_port_or_refuses() {
        // An OS-assigned port would never be reached, so a fixed bind must not
        // quietly fall back to one.
        let held = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind a port to keep");
        let held_port = held.local_addr().expect("addr").port();
        let error = LoopbackServer::bind_fixed(&[held_port], CALLBACK_PATH)
            .expect_err("a busy port is refused, not swapped for a dynamic one");
        assert!(matches!(error, OAuthError::Other(_)), "got {error:?}");
        assert!(error.to_string().contains(&held_port.to_string()), "got {error}");

        // A busy candidate is skipped for the next listed one.
        let released = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind a port to give up");
        let released_port = released.local_addr().expect("addr").port();
        drop(released);
        let server = LoopbackServer::bind_fixed(&[held_port, released_port], CALLBACK_PATH)
            .expect("the free listed port");
        assert_eq!(server.port(), released_port);
    }

    #[test]
    fn listener_answers_the_callback_with_html() {
        let server = LoopbackServer::bind(&[]).expect("bind");
        let port = server.port();
        let handle = std::thread::spawn(move || server.recv_callback(Duration::from_secs(10)));

        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        write!(
            stream,
            "GET /auth/callback?code=abc&state=s1 HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
        )
        .expect("request");
        let response = read_until_marker(&mut stream, "</html>");
        assert!(response.starts_with("HTTP/1.1 200"), "response: {response}");
        assert!(response.contains("登录成功"), "response: {response}");
        assert!(
            response.to_ascii_lowercase().contains("text/html"),
            "response: {response}"
        );

        let callback = handle
            .join()
            .expect("thread")
            .expect("recv")
            .expect("one callback");
        // The path the browser landed on is part of the callback.
        assert_eq!(callback.path, "/auth/callback");
        assert_eq!(callback.query.get("code").map(String::as_str), Some("abc"));
        assert_eq!(callback.query.get("state").map(String::as_str), Some("s1"));
    }

    #[test]
    fn a_callback_without_a_code_is_handed_over_but_is_not_a_success_page() {
        let server = LoopbackServer::bind_with(&[], "/oauth/callback").expect("bind");
        let port = server.port();
        let handle = std::thread::spawn(move || server.recv_callback(Duration::from_secs(10)));

        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        write!(
            stream,
            "GET /oauth/callback?state=s1&login_option=builderid HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
        )
        .expect("request");
        let response = read_until_marker(&mut stream, "</html>");
        assert!(response.starts_with("HTTP/1.1 400"), "response: {response}");

        // The flow still gets it: the reason is its to name.
        let callback = handle
            .join()
            .expect("thread")
            .expect("recv")
            .expect("handed over");
        assert_eq!(callback.path, "/oauth/callback");
        assert_eq!(
            callback.query.get("login_option").map(String::as_str),
            Some("builderid")
        );
    }

    #[test]
    fn request_without_query_keeps_waiting() {
        let server = LoopbackServer::bind(&[]).expect("bind");
        let port = server.port();
        let handle = std::thread::spawn(move || {
            // Keep serving until the deadline: a request without a query gets a
            // 400 page but must not resolve the login.
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            let mut queries = Vec::new();
            while std::time::Instant::now() < deadline {
                if let Some(callback) = server.recv_callback(Duration::from_millis(100)).expect("recv") {
                    queries.push(callback);
                }
            }
            queries
        });

        let mut probe = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        probe
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        write!(
            probe,
            "GET /favicon.ico HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
        )
        .expect("request");
        let response = read_until_marker(&mut probe, "</html>");
        assert!(response.starts_with("HTTP/1.1 400"), "response: {response}");

        assert!(handle.join().expect("thread").is_empty());
    }

    fn read_until_marker(stream: &mut TcpStream, marker: &str) -> String {
        let mut collected = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    collected.extend_from_slice(&buffer[..read]);
                    if String::from_utf8_lossy(&collected).contains(marker) {
                        break;
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(error) => panic!("read failed: {error}"),
            }
        }
        String::from_utf8_lossy(&collected).into_owned()
    }
}
