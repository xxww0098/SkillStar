//! Machine translation (Google) and OpenAI-compatible LLM translation.
//!
//! Neither path is called from a unit test. Parsers are.

use std::time::Duration;

use anyhow::{Result, anyhow};
use thiserror::Error;

use super::config::{Engine, LlmAuth, TranslationConfig, translation_language};

const CHUNK: usize = 1400;
const CHUNK_HARD_EXTRA: usize = 200;
const GTX_URL: &str = "https://translate.googleapis.com/translate_a/single";
const MAX_ATTEMPTS: usize = 3;
const MAX_RETRY_AFTER: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug)]
struct RetryPolicy {
    transport_delays: [Duration; MAX_ATTEMPTS - 1],
    rate_limit_delays: [Duration; MAX_ATTEMPTS - 1],
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            transport_delays: [Duration::from_millis(350), Duration::from_millis(1000)],
            rate_limit_delays: [Duration::from_millis(1200), Duration::from_millis(2500)],
        }
    }
}

impl RetryPolicy {
    fn transport_delay(self, retry_index: usize) -> Duration {
        self.transport_delays
            .get(retry_index)
            .copied()
            .unwrap_or_default()
    }

    fn rate_limit_delay(self, retry_index: usize) -> Duration {
        self.rate_limit_delays
            .get(retry_index)
            .copied()
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn immediate() -> Self {
        Self {
            transport_delays: [Duration::ZERO, Duration::ZERO],
            rate_limit_delays: [Duration::ZERO, Duration::ZERO],
        }
    }
}

enum AttemptFailure {
    Transient {
        error: anyhow::Error,
        delay: Duration,
        invalidate_pool: bool,
    },
    Permanent(anyhow::Error),
}

fn retry_after_delay(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let raw = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?;
    let seconds = raw.trim().parse::<u64>().ok()?;
    Some(Duration::from_secs(seconds).min(MAX_RETRY_AFTER))
}

fn classify_status_error(
    kind: &str,
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    retry_index: usize,
    policy: RetryPolicy,
) -> AttemptFailure {
    let error = anyhow!("{kind} returned {status}");
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        AttemptFailure::Transient {
            error,
            delay: retry_after_delay(headers).unwrap_or_else(|| policy.rate_limit_delay(retry_index)),
            invalidate_pool: false,
        }
    } else if status == reqwest::StatusCode::REQUEST_TIMEOUT || status.is_server_error() {
        AttemptFailure::Transient {
            error,
            delay: policy.transport_delay(retry_index),
            invalidate_pool: false,
        }
    } else {
        AttemptFailure::Permanent(error)
    }
}

async fn with_retries<F, Fut>(policy: RetryPolicy, mut attempt: F) -> Result<String>
where
    F: FnMut(usize) -> Fut,
    Fut: std::future::Future<Output = std::result::Result<String, AttemptFailure>>,
{
    let _ = policy;
    for retry_index in 0..MAX_ATTEMPTS {
        match attempt(retry_index).await {
            Ok(text) => return Ok(text),
            Err(AttemptFailure::Permanent(error)) => return Err(error),
            Err(AttemptFailure::Transient {
                error,
                delay,
                invalidate_pool,
            }) => {
                if invalidate_pool {
                    crate::infra::http_client::invalidate_probe_http_client();
                }
                if retry_index + 1 >= MAX_ATTEMPTS {
                    return Err(error);
                }
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
            }
        }
    }
    Err(anyhow!("translation failed after {MAX_ATTEMPTS} attempts"))
}

pub(super) fn parse_gtx(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let segments = value.get(0)?.as_array()?;
    let mut out = String::new();
    for segment in segments {
        if let Some(piece) = segment.get(0).and_then(serde_json::Value::as_str) {
            out.push_str(piece);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub(super) fn parse_chat(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let text = value
        .pointer("/choices/0/message/content")?
        .as_str()?
        .trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

pub(super) async fn translate_text(
    source: &str,
    target: &str,
    config: &TranslationConfig,
    auth: &LlmAuth,
) -> Result<String> {
    match config.engine {
        Engine::Machine => translate_machine(source, target).await,
        Engine::Llm => translate_llm(source, target, config, auth).await,
    }
}

async fn translate_machine(source: &str, target: &str) -> Result<String> {
    let mut out = String::new();
    for chunk in chunks(source) {
        let piece = gtx_with_retries(GTX_URL, &chunk, target, RetryPolicy::default()).await?;
        out.push_str(&piece);
    }
    Ok(out)
}

async fn gtx_with_retries(
    url: &str,
    source: &str,
    target: &str,
    policy: RetryPolicy,
) -> Result<String> {
    with_retries(policy, |retry_index| {
        gtx_once_at(url, source, target, retry_index, policy)
    })
    .await
}

async fn gtx_once_at(
    url: &str,
    source: &str,
    target: &str,
    retry_index: usize,
    policy: RetryPolicy,
) -> std::result::Result<String, AttemptFailure> {
    let client = crate::infra::http_client::probe_http_client_for_url(url, Duration::from_secs(20))
        .map_err(AttemptFailure::Permanent)?;
    let response = client
        .post(url)
        .header("User-Agent", "SkillStar")
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", target), ("dt", "t")])
        .form(&[("q", source)])
        .send()
        .await
        .map_err(|error| AttemptFailure::Transient {
            error: anyhow!(
                "machine translation request failed: {}",
                crate::infra::http_client::format_error_chain(&error)
            ),
            delay: policy.transport_delay(retry_index),
            invalidate_pool: true,
        })?;
    let status = response.status();
    let headers = response.headers().clone();
    let body = response.text().await.map_err(|error| AttemptFailure::Transient {
        error: anyhow!(
            "machine translation body: {}",
            crate::infra::http_client::format_error_chain(&error)
        ),
        delay: policy.transport_delay(retry_index),
        invalidate_pool: true,
    })?;
    if !status.is_success() {
        return Err(classify_status_error(
            "machine translation",
            status,
            &headers,
            retry_index,
            policy,
        ));
    }
    parse_gtx(&body).ok_or_else(|| AttemptFailure::Transient {
        error: anyhow!("machine translation response was empty"),
        delay: policy.transport_delay(retry_index),
        invalidate_pool: true,
    })
}

async fn translate_llm(
    source: &str,
    target: &str,
    config: &TranslationConfig,
    auth: &LlmAuth,
) -> Result<String> {
    let key = auth.api_key.trim().to_string();
    if key.is_empty() {
        anyhow::bail!("LLM API key is empty");
    }
    let model = config.llm_model.trim();
    if model.is_empty() {
        anyhow::bail!("LLM model is empty");
    }
    let base = if auth.base_url.trim().is_empty() {
        config.llm_base()
    } else {
        auth.base_url.trim().trim_end_matches('/').to_string()
    };
    let mut out = String::new();
    for chunk in chunks(source) {
        let piece =
            llm_with_retries(&base, &chunk, target, model, &key, RetryPolicy::default()).await?;
        if !out.is_empty() && !out.ends_with('\n') && !piece.starts_with('\n') {
            out.push('\n');
        }
        out.push_str(&piece);
    }
    Ok(out)
}

async fn llm_with_retries(
    base: &str,
    source: &str,
    target: &str,
    model: &str,
    key: &str,
    policy: RetryPolicy,
) -> Result<String> {
    with_retries(policy, |retry_index| {
        llm_once_at(base, source, target, model, key, retry_index, policy)
    })
    .await
}

async fn llm_once_at(
    base: &str,
    source: &str,
    target: &str,
    model: &str,
    key: &str,
    retry_index: usize,
    policy: RetryPolicy,
) -> std::result::Result<String, AttemptFailure> {
    let url = format!("{base}/chat/completions");
    let into = translation_language(target)
        .map(|language| language.prompt)
        .unwrap_or(target);
    let body = serde_json::json!({
        "model": model,
        "temperature": 0,
        "messages": [
            {
                "role": "system",
                "content": format!(
                    "You are a professional translator. Translate the user text into {into}. Return only the translation."
                )
            },
            { "role": "user", "content": source }
        ]
    });
    let client = crate::infra::http_client::probe_http_client_for_url(&url, Duration::from_secs(60))
        .map_err(AttemptFailure::Permanent)?;
    let mut request = client.post(url).bearer_auth(key);
    if let Some((name, value)) = opencode_session(base) {
        request = request.header(name, value);
    }
    let response = request
        .json(&body)
        .send()
        .await
        .map_err(|error| AttemptFailure::Transient {
            error: anyhow!(
                "LLM translation request failed: {}",
                crate::infra::http_client::format_error_chain(&error)
            ),
            delay: policy.transport_delay(retry_index),
            invalidate_pool: true,
        })?;
    let status = response.status();
    let headers = response.headers().clone();
    let text = response.text().await.map_err(|error| AttemptFailure::Transient {
        error: anyhow!(
            "LLM translation body: {}",
            crate::infra::http_client::format_error_chain(&error)
        ),
        delay: policy.transport_delay(retry_index),
        invalidate_pool: true,
    })?;
    if !status.is_success() {
        if status.as_u16() == 400 {
            return Err(AttemptFailure::Permanent(
                LlmRejected {
                    detail: provider_detail(&text),
                }
                .into(),
            ));
        }
        return Err(classify_status_error(
            "LLM translation",
            status,
            &headers,
            retry_index,
            policy,
        ));
    }
    parse_chat(&text).ok_or_else(|| AttemptFailure::Transient {
        error: anyhow!("LLM translation response was empty"),
        delay: policy.transport_delay(retry_index),
        invalidate_pool: false,
    })
}

/// HTTP 400 from a model. The shell shows this and stops the rest of the batch.
#[derive(Debug, Error)]
#[error("LLM translation returned 400 Bad Request")]
struct LlmRejected {
    detail: String,
}

pub(super) fn llm_rejection_detail(error: &anyhow::Error) -> Option<String> {
    error
        .downcast_ref::<LlmRejected>()
        .map(|rejected| rejected.detail.clone())
}

/// A short provider sentence, when the body is an OpenAI-style error object.
/// Anything else stays out of the interface.
fn provider_detail(body: &str) -> String {
    const CAP: usize = 160;
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return String::new();
    };
    let message = value
        .pointer("/error/message")
        .and_then(|item| item.as_str())
        .or_else(|| value.get("error").and_then(|item| item.as_str()))
        .or_else(|| value.get("message").and_then(|item| item.as_str()))
        .unwrap_or("");
    message
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(CAP)
        .collect()
}

/// OpenCode Go rejects chat completions that omit this header.
fn opencode_session<'a>(base: &str) -> Option<(&'a str, &'a str)> {
    base.contains("opencode.ai")
        .then_some(("x-opencode-session", "skillstar-translate"))
}

fn chunks(text: &str) -> Vec<String> {
    if text.chars().count() <= CHUNK {
        return vec![text.to_string()];
    }
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut count = 0usize;
    for ch in text.chars() {
        buf.push(ch);
        count += 1;
        if count >= CHUNK
            && (ch.is_whitespace()
                || matches!(ch, '。' | '！' | '？' | '；')
                || count >= CHUNK + CHUNK_HARD_EXTRA)
        {
            out.push(std::mem::take(&mut buf));
            count = 0;
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{opencode_session, parse_chat, parse_gtx};

    #[test]
    fn gtx_joins_segments() {
        let body = r#"[[["你好","Hello",null,null,1],["世界"," world",null,null,1]],null,"en"]"#;
        assert_eq!(parse_gtx(body).as_deref(), Some("你好世界"));
    }

    #[test]
    fn opencode_go_sends_a_session_header() {
        assert_eq!(
            opencode_session("https://opencode.ai/zen/go/v1"),
            Some(("x-opencode-session", "skillstar-translate"))
        );
        assert!(opencode_session("https://ollama.com/v1").is_none());
        assert!(opencode_session("https://api.commandcode.ai/provider/v1").is_none());
    }

    #[test]
    fn chat_reads_the_message() {
        let body = r#"{"choices":[{"message":{"content":" 你好 "}}]}"#;
        assert_eq!(parse_chat(body).as_deref(), Some("你好"));
        assert!(parse_chat(r#"{"choices":[]}"#).is_none());
    }

    /// The typed key is the only credential the LLM path accepts (D-126).
    /// Without a key, or without a model, the request is refused before the
    /// first await, so no other credential can stand in for a missing key.
    #[test]
    fn llm_translation_without_a_key_or_model_is_refused_before_any_request() {
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        let with_model = super::TranslationConfig {
            engine: super::Engine::Llm,
            llm_model: "demo".into(),
            ..super::TranslationConfig::default()
        };
        let no_key = super::LlmAuth::default();
        let mut future = std::pin::pin!(super::translate_llm(
            "Build desktop apps.",
            "zh-CN",
            &with_model,
            &no_key
        ));
        let error = match future.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(Err(error)) => error,
            _ => unreachable!("an empty key is refused before the first await"),
        };
        assert_eq!(error.to_string(), "LLM API key is empty");

        let no_model = super::TranslationConfig::default();
        let typed_key = super::LlmAuth {
            api_key: "sk-typed".into(),
            ..super::LlmAuth::default()
        };
        let mut future = std::pin::pin!(super::translate_llm(
            "Build desktop apps.",
            "zh-CN",
            &no_model,
            &typed_key
        ));
        let error = match future.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(Err(error)) => error,
            _ => unreachable!("an empty model is refused before the first await"),
        };
        assert_eq!(error.to_string(), "LLM model is empty");
    }

    #[test]
    fn a_model_400_keeps_a_short_provider_sentence() {
        let body = r#"{"error":{"message":"Unsupported parameter: temperature.","type":"invalid_request_error"}}"#;
        let error = super::LlmRejected {
            detail: super::provider_detail(body),
        };
        let detail = super::llm_rejection_detail(&anyhow::Error::from(error)).unwrap();
        assert_eq!(detail, "Unsupported parameter: temperature.");
        assert!(super::provider_detail("<html>no</html>").is_empty());
        assert!(super::provider_detail("not json").is_empty());
        let long = format!(r#"{{"message":"{}"}}"#, "x".repeat(400));
        assert_eq!(super::provider_detail(&long).chars().count(), 160);
    }

    #[test]
    fn gtx_skips_non_string_metadata_segments_and_rejects_empty() {
        let body = r#"[[["你好","Hello",null,null,1],[null,null,"Nǐ hǎo","Hello"],["世界"," world",null,null,1]],null,"en"]"#;
        assert_eq!(parse_gtx(body).as_deref(), Some("你好世界"));
        assert!(parse_gtx(r#"[[[null,null,"pinyin"]],null,"en"]"#).is_none());
        assert!(parse_gtx(r#"[[["   "," "]],null,"en"]"#).is_none());
    }

    enum MockReply {
        Drop,
        Http {
            status: &'static str,
            body: &'static str,
            extra_headers: &'static str,
        },
    }

    async fn read_http_request(stream: &mut tokio::net::TcpStream) -> String {
        use tokio::io::AsyncReadExt;

        let mut buf = Vec::new();
        let mut temp = [0u8; 2048];
        let mut header_end = None;
        let mut content_length = 0usize;
        loop {
            let n = stream.read(&mut temp).await.unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&temp[..n]);
            if header_end.is_none()
                && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
            {
                header_end = Some(pos + 4);
                let headers = String::from_utf8_lossy(&buf[..pos]);
                for line in headers.lines() {
                    if let Some((name, value)) = line.split_once(':')
                        && name.trim().eq_ignore_ascii_case("content-length")
                    {
                        content_length = value.trim().parse::<usize>().unwrap_or(0);
                    }
                }
            }
            if let Some(end) = header_end
                && buf.len() >= end + content_length
            {
                break;
            }
        }
        String::from_utf8_lossy(&buf).into_owned()
    }

    async fn spawn_mock_server(
        replies: Vec<MockReply>,
    ) -> (
        String,
        std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        tokio::task::JoinHandle<()>,
    ) {
        use tokio::io::AsyncWriteExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let recorded = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorded_clone = recorded.clone();
        let handle = tokio::spawn(async move {
            for reply in replies {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                match reply {
                    MockReply::Drop => {
                        recorded_clone.lock().unwrap().push("<dropped>".into());
                        drop(stream);
                    }
                    MockReply::Http {
                        status,
                        body,
                        extra_headers,
                    } => {
                        let req = read_http_request(&mut stream).await;
                        recorded_clone.lock().unwrap().push(req);
                        let response = format!(
                            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra_headers}\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(response.as_bytes()).await;
                        let _ = stream.shutdown().await;
                    }
                }
            }
        });
        (format!("http://{addr}"), recorded, handle)
    }

    #[tokio::test]
    async fn gtx_posts_form_body_and_retries_dropped_connection() {
        let (base, recorded, server) = spawn_mock_server(vec![
            MockReply::Drop,
            MockReply::Http {
                status: "200 OK",
                body: r#"[[["你好","Hello",null,null,1]],null,"en"]"#,
                extra_headers: "",
            },
        ])
        .await;
        let url = format!("{base}/translate_a/single");
        let got = super::gtx_with_retries(
            &url,
            "Hello world",
            "zh-CN",
            super::RetryPolicy::immediate(),
        )
        .await
        .unwrap();
        server.await.unwrap();
        assert_eq!(got, "你好");
        let reqs = recorded.lock().unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0], "<dropped>");
        assert!(reqs[1].starts_with("POST /translate_a/single?client=gtx&sl=auto&tl=zh-CN&dt=t HTTP/1.1"));
        assert!(reqs[1].contains("q=Hello+world"), "request was: {}", reqs[1]);
    }

    #[tokio::test]
    async fn gtx_retries_429_and_503_then_succeeds() {
        let (base, recorded, server) = spawn_mock_server(vec![
            MockReply::Http {
                status: "429 Too Many Requests",
                body: "slow down",
                extra_headers: "Retry-After: 0\r\n",
            },
            MockReply::Http {
                status: "503 Service Unavailable",
                body: "busy",
                extra_headers: "",
            },
            MockReply::Http {
                status: "200 OK",
                body: r#"[[["成功","ok",null,null,1]],null,"en"]"#,
                extra_headers: "",
            },
        ])
        .await;
        let url = format!("{base}/translate_a/single");
        let got = super::gtx_with_retries(&url, "ok", "zh-CN", super::RetryPolicy::immediate())
            .await
            .unwrap();
        server.await.unwrap();
        assert_eq!(got, "成功");
        assert_eq!(recorded.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn gtx_does_not_retry_permanent_403() {
        let (base, recorded, server) = spawn_mock_server(vec![MockReply::Http {
            status: "403 Forbidden",
            body: "denied",
            extra_headers: "",
        }])
        .await;
        let url = format!("{base}/translate_a/single");
        let err = super::gtx_with_retries(&url, "ok", "zh-CN", super::RetryPolicy::immediate())
            .await
            .unwrap_err();
        server.await.unwrap();
        assert!(err.to_string().contains("403"), "unexpected err: {err}");
        assert_eq!(recorded.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn llm_retries_429_and_transport_drop_then_succeeds() {
        let (base, recorded, server) = spawn_mock_server(vec![
            MockReply::Http {
                status: "429 Too Many Requests",
                body: "rate limited",
                extra_headers: "Retry-After: 0\r\n",
            },
            MockReply::Drop,
            MockReply::Http {
                status: "200 OK",
                body: r#"{"choices":[{"message":{"content":"你好"}}]}"#,
                extra_headers: "",
            },
        ])
        .await;
        let got = super::llm_with_retries(
            &base,
            "Hello",
            "zh-CN",
            "demo",
            "sk-test",
            super::RetryPolicy::immediate(),
        )
        .await
        .unwrap();
        server.await.unwrap();
        assert_eq!(got, "你好");
        assert_eq!(recorded.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn llm_400_is_not_retried_and_preserves_rejection_detail() {
        let (base, recorded, server) = spawn_mock_server(vec![MockReply::Http {
            status: "400 Bad Request",
            body: r#"{"error":{"message":"Unsupported parameter: temperature."}}"#,
            extra_headers: "",
        }])
        .await;
        let err = super::llm_with_retries(
            &base,
            "Hello",
            "zh-CN",
            "demo",
            "sk-test",
            super::RetryPolicy::immediate(),
        )
        .await
        .unwrap_err();
        server.await.unwrap();
        assert_eq!(
            super::llm_rejection_detail(&err).as_deref(),
            Some("Unsupported parameter: temperature.")
        );
        assert_eq!(recorded.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn llm_401_is_not_retried() {
        let (base, recorded, server) = spawn_mock_server(vec![MockReply::Http {
            status: "401 Unauthorized",
            body: "bad key",
            extra_headers: "",
        }])
        .await;
        let err = super::llm_with_retries(
            &base,
            "Hello",
            "zh-CN",
            "demo",
            "sk-test",
            super::RetryPolicy::immediate(),
        )
        .await
        .unwrap_err();
        server.await.unwrap();
        assert!(err.to_string().contains("401"), "unexpected err: {err}");
        assert_eq!(recorded.lock().unwrap().len(), 1);
    }

    #[test]
    fn chunks_splits_spaceless_cjk_text_losslessly() {
        let long = "汉".repeat(3500);
        let parts = super::chunks(&long);
        assert!(parts.len() >= 2, "expected multiple chunks, got {}", parts.len());
        assert_eq!(parts.concat(), long);
        for part in &parts {
            assert!(part.chars().count() <= super::CHUNK + super::CHUNK_HARD_EXTRA);
        }

        let punctuated = format!("{}。{}", "字".repeat(1410), "尾".repeat(50));
        let p_parts = super::chunks(&punctuated);
        assert_eq!(p_parts.len(), 2);
        assert!(p_parts[0].ends_with('。'));
        assert_eq!(p_parts.concat(), punctuated);
    }
}
