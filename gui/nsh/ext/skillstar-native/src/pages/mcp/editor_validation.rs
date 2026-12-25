//! MCP 编辑器的草稿校验。
//!
//! shell 参数切分/回写、env/headers 行解析、超时校验、草稿校验与配置等价比较。

use std::collections::BTreeMap;

use crate::i18n::Locale;
use crate::pages::mcp::mcp_strings::ms;
use crate::pages::mcp::types::{McpServerRecord, McpTransport};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShellArgsParse {
    pub(crate) args: Vec<String>,
    pub(crate) error: Option<String>,
}

/// `parseShellArgs`：'...'、"..." 与反斜杠转义的 shell 式切分。
pub(crate) fn parse_shell_args(locale: Locale, raw: &str) -> ShellArgsParse {
    let chars: Vec<char> = raw.chars().collect();
    let mut args: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut has_token = false;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if escaped {
            cur.push(ch);
            escaped = false;
            has_token = true;
            i += 1;
            continue;
        }
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                cur.push(ch);
            }
            has_token = true;
            i += 1;
            continue;
        }
        if in_double {
            if ch == '\\' {
                let next = chars.get(i + 1).copied();
                if matches!(next, Some('"') | Some('\\') | Some('$') | Some('`')) {
                    escaped = true;
                } else {
                    cur.push(ch);
                }
            } else if ch == '"' {
                in_double = false;
            } else {
                cur.push(ch);
            }
            has_token = true;
            i += 1;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            has_token = true;
        } else if ch == '\'' {
            in_single = true;
            has_token = true;
        } else if ch == '"' {
            in_double = true;
            has_token = true;
        } else if ch.is_whitespace() {
            if has_token {
                args.push(std::mem::take(&mut cur));
                has_token = false;
            }
        } else {
            cur.push(ch);
            has_token = true;
        }
        i += 1;
    }
    if escaped {
        cur.push('\\');
        has_token = true;
    }
    if in_single || in_double {
        return ShellArgsParse {
            args: Vec::new(),
            error: Some(ms(locale, "validationArgsUnterminatedQuote")),
        };
    }
    if has_token {
        args.push(cur);
    }
    ShellArgsParse { args, error: None }
}

/// `formatShellArgs`：需要时补双引号（含空白、引号或反斜杠时）。
pub(crate) fn format_shell_args(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            let needs_quote = arg.is_empty()
                || arg
                    .chars()
                    .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\'));
            if needs_quote {
                let escaped = arg.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\"")
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EnvLinesParse {
    pub(crate) env: BTreeMap<String, String>,
    pub(crate) error: Option<String>,
}

/// `parseEnvLines`：`KEY=VALUE` 每行一条；坏行要响。
pub(crate) fn parse_env_lines(locale: Locale, raw: &str) -> EnvLinesParse {
    let mut env = BTreeMap::new();
    for raw_line in raw.split('\n') {
        let raw_line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(eq_idx) = raw_line.find('=') else {
            return EnvLinesParse {
                env: BTreeMap::new(),
                error: Some(format!("{}{}", ms(locale, "validationEnvFormat"), trimmed)),
            };
        };
        if eq_idx == 0 {
            return EnvLinesParse {
                env: BTreeMap::new(),
                error: Some(format!("{}{}", ms(locale, "validationEnvFormat"), trimmed)),
            };
        }
        let key = raw_line[..eq_idx].trim();
        if key.is_empty() || key.chars().any(char::is_whitespace) {
            return EnvLinesParse {
                env: BTreeMap::new(),
                error: Some(format!("{}{}", ms(locale, "validationEnvFormat"), trimmed)),
            };
        }
        env.insert(key.to_string(), raw_line[eq_idx + 1..].trim().to_string());
    }
    EnvLinesParse { env, error: None }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HeaderLinesParse {
    pub(crate) headers: BTreeMap<String, String>,
    pub(crate) error: Option<String>,
}

/// `parseHeaderLines`：`Key: Value` 每行一条。
pub(crate) fn parse_header_lines(locale: Locale, raw: &str) -> HeaderLinesParse {
    let mut headers = BTreeMap::new();
    for raw_line in raw.split('\n') {
        let raw_line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(colon_idx) = raw_line.find(':') else {
            return HeaderLinesParse {
                headers: BTreeMap::new(),
                error: Some(format!(
                    "{}{}",
                    ms(locale, "validationHeaderFormat"),
                    trimmed
                )),
            };
        };
        if colon_idx == 0 {
            return HeaderLinesParse {
                headers: BTreeMap::new(),
                error: Some(format!(
                    "{}{}",
                    ms(locale, "validationHeaderFormat"),
                    trimmed
                )),
            };
        }
        let key = raw_line[..colon_idx].trim();
        if key.is_empty() || key.chars().any(char::is_whitespace) {
            return HeaderLinesParse {
                headers: BTreeMap::new(),
                error: Some(format!(
                    "{}{}",
                    ms(locale, "validationHeaderFormat"),
                    trimmed
                )),
            };
        }
        headers.insert(
            key.to_string(),
            raw_line[colon_idx + 1..].trim().to_string(),
        );
    }
    HeaderLinesParse {
        headers,
        error: None,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TimeoutParse {
    pub(crate) timeout: Option<f64>,
    pub(crate) error: Option<String>,
}

/// `parseTimeoutSec`：空串 = 未填；否则须为有限正数。
pub(crate) fn parse_timeout_sec(locale: Locale, raw: &str) -> TimeoutParse {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return TimeoutParse::default();
    }
    match trimmed.parse::<f64>() {
        Ok(parsed) if parsed.is_finite() && parsed > 0.0 => TimeoutParse {
            timeout: Some(parsed),
            error: None,
        },
        _ => TimeoutParse {
            timeout: None,
            error: Some(ms(locale, "validationTimeoutInvalid")),
        },
    }
}

/// `validateServerDraft`：保存前必填校验，返回第一条文案。
pub(crate) fn validate_server_draft(locale: Locale, draft: &McpServerRecord) -> Option<String> {
    if draft.name.trim().is_empty() {
        return Some(ms(locale, "validationNameRequired"));
    }
    if draft.transport == McpTransport::Stdio {
        if draft.command.trim().is_empty() {
            return Some(ms(locale, "validationCommandRequired"));
        }
        return None;
    }
    let url = draft.url.trim();
    if url.is_empty() {
        return Some(ms(locale, "validationUrlRequired"));
    }
    let lower = url.to_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"));
    match rest {
        Some(rest) if !rest.is_empty() && !rest.chars().any(char::is_whitespace) => None,
        _ => Some(ms(locale, "validationUrlInvalid")),
    }
}

/// `sameServerConfig`：比较功能性的连接/执行配置（忽略名称等）。
pub(crate) fn same_server_config(a: &McpServerRecord, b: &McpServerRecord) -> bool {
    a.transport == b.transport
        && a.command == b.command
        && a.args == b.args
        && a.env == b.env
        && a.url == b.url
        && a.headers == b.headers
        && a.startup_timeout_sec == b.startup_timeout_sec
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> McpServerRecord {
        McpServerRecord::default()
    }

    #[test]
    fn shell_args_round_trip_and_errors() {
        let parsed = parse_shell_args(Locale::En, "a 'b c' \"d e\" f\\ g");
        assert!(parsed.error.is_none());
        assert_eq!(parsed.args, vec!["a", "b c", "d e", "f g"]);
        assert_eq!(format_shell_args(&parsed.args), "a \"b c\" \"d e\" \"f g\"");
        assert!(parse_shell_args(Locale::En, "'open").error.is_some());
        assert!(parse_shell_args(Locale::En, "\"open").error.is_some());
        assert!(format_shell_args(&["".to_string()]).starts_with('"'));
    }

    #[test]
    fn env_and_header_lines_parse_and_reject() {
        let env = parse_env_lines(Locale::En, " A=1\r\n\nB = two ");
        assert!(env.error.is_none());
        assert_eq!(env.env.get("A").map(String::as_str), Some("1"));
        assert_eq!(env.env.get("B").map(String::as_str), Some("two"));
        assert!(parse_env_lines(Locale::En, "NOEQUALS").error.is_some());
        assert!(parse_env_lines(Locale::En, "A B=1").error.is_some());

        let headers = parse_header_lines(Locale::En, "X-Test: v\nAuthorization: Bearer z");
        assert!(headers.error.is_none());
        assert_eq!(headers.headers.get("X-Test").map(String::as_str), Some("v"));
        assert!(parse_header_lines(Locale::En, "bad").error.is_some());
    }

    #[test]
    fn timeout_and_draft_validation_match() {
        assert!(parse_timeout_sec(Locale::En, "  ").timeout.is_none());
        assert_eq!(parse_timeout_sec(Locale::En, "30").timeout, Some(30.0));
        assert!(parse_timeout_sec(Locale::En, "0").error.is_some());
        assert!(parse_timeout_sec(Locale::En, "x").error.is_some());

        let mut draft = record();
        assert!(validate_server_draft(Locale::En, &draft).is_some());
        draft.name = "s".into();
        draft.transport = McpTransport::Stdio;
        assert!(validate_server_draft(Locale::En, &draft).is_some());
        draft.command = "npx".into();
        assert!(validate_server_draft(Locale::En, &draft).is_none());
        draft.transport = McpTransport::Http;
        assert!(validate_server_draft(Locale::En, &draft).is_some());
        draft.url = "https://x.test/mcp".into();
        assert!(validate_server_draft(Locale::En, &draft).is_none());
        draft.url = "ftp://x".into();
        assert!(validate_server_draft(Locale::En, &draft).is_some());
    }

    #[test]
    fn same_server_config_compares_functional_fields_only() {
        let mut a = record();
        let mut b = record();
        assert!(same_server_config(&a, &b));
        a.name = "a".into();
        assert!(same_server_config(&a, &b));
        a.args = vec!["x".into()];
        assert!(!same_server_config(&a, &b));
        b.args = vec!["x".into()];
        a.env.insert("K".into(), "V".into());
        assert!(!same_server_config(&a, &b));
        b.env.insert("K".into(), "V".into());
        assert!(same_server_config(&a, &b));
        a.startup_timeout_sec = Some(3.);
        assert!(!same_server_config(&a, &b));
    }
}
