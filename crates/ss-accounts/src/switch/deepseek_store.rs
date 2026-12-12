//! 读、改 DeepSeek Harness 凭据文件（`~/.dsh/.credentials.yaml`）里 DeepSeek 账号那一条记录。
//!
//! ```yaml
//! version: 1
//! records:
//!   deepseek-account-platform/default:
//!     kind: grant
//!     payload:
//!       version: 1
//!       token: <账号令牌，不过期>
//!       issuer: https://platform.deepseek.com
//! refs:
//!   DEEPSEEK_API_KEY: sk-…
//! ```
//!
//! 文件里还有 SkillStar 不该动的东西：设备号（`deepseek-account-platform/device`）、浏览器
//! 会话（`client-connection/browser-session`）、用户存的 API key（`refs`）。所以改法是文本级
//! 的——认得出官方客户端写出来的排版才动，只重写那一条记录所在的行，别处一个字节不变
//! （官方客户端自己改它时也是整条换）；认不出就报错、不碰文件。写之前再用 YAML 解析器把
//! 改前、改后各读一遍，核对「除了这一条记录，别处一件没变」，核对不上同样不写。
//!
//! 这里报出的原因（[`Refusal`]）不带文件内容：这份文件里全是凭据，解析器自己给的说明也
//! 不转述。

use serde_yaml::{Mapping, Value};

use crate::error::{AccountError, AccountResult};
use crate::oauth::agents::deepseek;

/// `records` 下 DeepSeek 账号那一条记录的键。
pub(crate) const RECORD: &str = "deepseek-account-platform/default";
/// 顶层那一段的键。
const SECTION: &str = "records";
/// 官方客户端写文件用的缩进。
const CLIENT_INDENT: usize = 2;

/// 这份文件读不出，或这一次不动它的原因。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Refusal {
    /// 不是一份读得出的 YAML 文档。位置是解析器给的，给不出就没有。
    #[error("不是一份读得出的 YAML 文档{}", position(.0))]
    Unreadable(Option<(usize, usize)>),
    /// 换行、缩进、注释、文档标记、整份文档缩进过——不是官方客户端写出来的排版。
    #[error("排版不是官方客户端写出来的那一种")]
    Unrecognized,
    /// 官方客户端只读标着 `version: 1` 的非空文档；往里写一条也救不回来。
    #[error("没有标着 `version: 1`：官方客户端不读这样的文档，这里也不往里写")]
    Unversioned,
    #[error("`records` 这一段在文件里出现了不止一次")]
    SectionTwice,
    #[error("`records` 这一段不是一个映射")]
    SectionNotMapping,
    #[error("顶层不是一个映射")]
    NotMapping,
    /// 令牌不是平台发的那一种（不含空格的可见 ASCII）。
    #[error("这枚令牌里有写不进这份文件的字符")]
    TokenNotWritable,
    /// 改完的文本解析出来，不是「改前那份文档，只换了这一条记录」。
    #[error("改完的文本核对不上：除了那一条记录还有别处变了")]
    Verification,
}

fn position(at: &Option<(usize, usize)>) -> String {
    match at {
        Some((line, column)) => format!("（第 {line} 行第 {column} 列）"),
        None => String::new(),
    }
}

/// 把这份文本读成一份 YAML 文档。空文本读成空文档。
pub(crate) fn parse(path: &std::path::Path, text: &str) -> AccountResult<Value> {
    let document =
        parse_unlabelled(text).map_err(|reason| AccountError::Client(format!("{} {reason}", path.display())))?;
    Ok(empty_document_when_null(document))
}

/// 文件里 DeepSeek 平台的登录令牌。没登录、那条记录不是 `grant`、或这条登录属于别的平台
/// 来源时是 `None`。
pub(crate) fn token_in(document: &Value) -> Option<String> {
    let record = document.get(SECTION)?.get(RECORD)?;
    if record.get("kind").and_then(Value::as_str) != Some("grant") {
        return None;
    }
    let payload = record.get("payload")?;
    if let Some(Value::String(issuer)) = payload.get("issuer")
        && issuer != deepseek::PLATFORM_ORIGIN
    {
        return None;
    }
    payload
        .get("token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

/// 把 `token` 写进 `text`（文件还不存在时是 `None`）里那一条记录，返回改完的全文。
/// [`Err`] 是没认出排版、或改完核对不上：两种都不该写文件。
pub(crate) fn render(text: Option<&str>, token: &str) -> Result<String, Refusal> {
    if !is_writable_token(token) {
        return Err(Refusal::TokenNotWritable);
    }
    // 改前先读一遍：读不出的文件不猜着改。
    let read = match text {
        None => Ok(empty_document()),
        Some(text) => parse_unlabelled(text),
    };
    let mut before = empty_document_when_null(read?);
    let version = Value::Number(1_u64.into());
    {
        let Some(root) = before.as_mapping() else {
            return Err(Refusal::NotMapping);
        };
        if !root.is_empty() && root.get("version") != Some(&version) {
            return Err(Refusal::Unversioned);
        }
    }
    let after = if before.as_mapping().is_some_and(Mapping::is_empty) {
        // 空文件（或只有空白）：官方客户端把空文档当空库，自己一写就盖上 `version: 1`。这里
        // 同样从头写整份——只添一段的话，它会因为文档没有版本号而拒绝加载。
        before = Value::Mapping(mapping([("version", version)]));
        fresh_document(token)
    } else {
        edit(text.unwrap_or_default(), token)?
    };
    verify(&before, &after, token)?;
    Ok(after)
}

// ---------------------------------------------------------------------------
// 改：认得出的排版才动
// ---------------------------------------------------------------------------

/// 一行文本：前导空格的个数，和去掉它的那一截。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    indent: usize,
    body: String,
}

fn indented(indent: usize, body: impl Into<String>) -> Line {
    Line {
        indent,
        body: body.into(),
    }
}

fn is_blank(line: &Line) -> bool {
    line.body.is_empty()
}

/// 只认官方客户端写出来的排版：LF 换行、块式、顶格的顶层键、不带引号的键、没有注释，也
/// 没有文档标记或指令。别的都不动：这里不猜一种改法的含义。
fn recognize(text: &str) -> Result<Vec<Line>, Refusal> {
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        if raw.contains('\r') {
            return Err(Refusal::Unrecognized);
        }
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        let body = &raw[indent..];
        if body.starts_with('\t')
            || body.starts_with('#')
            || (indent == 0 && (body.starts_with('%') || matches!(body, "---" | "...")))
        {
            return Err(Refusal::Unrecognized);
        }
        lines.push(indented(indent, body));
    }
    // 顶层键都顶格写。整份文档缩进过的，是别的工具的排版。
    if lines
        .iter()
        .find(|line| !is_blank(line))
        .is_some_and(|first| first.indent != 0)
    {
        return Err(Refusal::Unrecognized);
    }
    Ok(lines)
}

fn edit(text: &str, token: &str) -> Result<String, Refusal> {
    let mut lines = recognize(text)?;
    let headers: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.indent == 0 && line.body.starts_with(&format!("{SECTION}:")))
        .map(|(index, _)| index)
        .collect();
    let Some(&header) = headers.first() else {
        // 没有这一段：开在文档末尾，结尾的空行还留在最后（官方客户端新建这一段时也添在最后）。
        let at = lines
            .iter()
            .rposition(|line| !is_blank(line))
            .map_or(0, |last| last + 1);
        let mut block = vec![indented(0, format!("{SECTION}:"))];
        block.extend(record_block(CLIENT_INDENT, token));
        lines.splice(at..at, block);
        return Ok(join(lines));
    };
    if headers.len() > 1 {
        return Err(Refusal::SectionTwice);
    }
    let section = lines[header].body.as_str();
    let empty_section = format!("{SECTION}: {{}}");
    let open_section = format!("{SECTION}:");
    if section == empty_section {
        // 空的一段被写成了花括号：换成块式，里面放这一条。
        let mut block = vec![indented(0, format!("{SECTION}:"))];
        block.extend(record_block(CLIENT_INDENT, token));
        lines.splice(header..=header, block);
        return Ok(join(lines));
    }
    if section != open_section {
        return Err(Refusal::Unrecognized);
    }

    // 这一段到下一个顶层键为止。段里的子项一律缩进两格（官方客户端的写法）；空段也按它写。
    // 缩进不是两格的文件是别的工具排的版，不往里写半条对不齐的记录。
    let end = lines
        .iter()
        .enumerate()
        .skip(header + 1)
        .find(|(_, line)| line.indent == 0 && !is_blank(line))
        .map_or(lines.len(), |(index, _)| index);
    let entries = &lines[header + 1..end];
    let child_indent = entries
        .iter()
        .find(|entry| !is_blank(entry))
        .map_or(CLIENT_INDENT, |entry| entry.indent);
    if child_indent != CLIENT_INDENT {
        return Err(Refusal::Unrecognized);
    }
    let header_line = format!("{RECORD}:");
    let existing = entries
        .iter()
        .position(|entry| entry.indent == child_indent && entry.body == header_line)
        .map(|at| header + 1 + at);

    let mut block = record_block(child_indent, token);
    match existing {
        Some(at) => {
            // 整条换掉（官方客户端也是），它后面跟着的空行留在原处。
            let stop = lines
                .iter()
                .enumerate()
                .skip(at + 1)
                .find(|(_, line)| !is_blank(line) && line.indent <= child_indent)
                .map_or(lines.len(), |(index, _)| index);
            let mut block_end = stop;
            while block_end > at + 1 && is_blank(&lines[block_end - 1]) {
                block_end -= 1;
            }
            block.remove(0);
            lines.splice(at + 1..block_end, block);
        }
        None => {
            let at = entries
                .iter()
                .rposition(|entry| !is_blank(entry))
                .map_or(header + 1, |last| header + 2 + last);
            lines.splice(at..at, block);
        }
    }
    Ok(join(lines))
}

/// 这一条记录：从它的键到 `issuer`。`indent` 是它的键缩进几格，往下每层再加两格。
fn record_block(indent: usize, token: &str) -> Vec<Line> {
    vec![
        indented(indent, format!("{RECORD}:")),
        indented(indent + CLIENT_INDENT, "kind: grant"),
        indented(indent + CLIENT_INDENT, "payload:"),
        indented(indent + 2 * CLIENT_INDENT, "version: 1"),
        indented(indent + 2 * CLIENT_INDENT, format!("token: {}", quoted(token))),
        indented(
            indent + 2 * CLIENT_INDENT,
            format!("issuer: {}", deepseek::PLATFORM_ORIGIN),
        ),
    ]
}

/// 空文件（或文件还不存在）时写下的整份文档：和官方客户端第一次登录后写出来的一样。
fn fresh_document(token: &str) -> String {
    let mut lines = vec![
        indented(0, "version: 1"),
        indented(0, format!("{SECTION}:")),
    ];
    lines.extend(record_block(CLIENT_INDENT, token));
    join(lines)
}

fn join(lines: Vec<Line>) -> String {
    let mut text = lines
        .iter()
        .map(|line| format!("{}{}", " ".repeat(line.indent), line.body))
        .collect::<Vec<_>>()
        .join("\n");
    // 官方客户端写的文件以换行结尾；补上的这一格不影响 YAML 的读法。
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// 令牌一律写成双引号字符串：不管它长什么样，YAML 都只把它读成这一串字符本身。
fn quoted(token: &str) -> String {
    let mut quoted = String::from("\"");
    for character in token.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// 平台发的令牌是一串不含空格的可见 ASCII（官方客户端换票时也只认这一种）。别的写不进去。
fn is_writable_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .chars()
            .all(|character| ('!'..='~').contains(&character))
}

// ---------------------------------------------------------------------------
// 核对：改完的文本解析出来，必须恰好是「改前那份文档，只换了这一条记录」
// ---------------------------------------------------------------------------

fn verify(before: &Value, after: &str, token: &str) -> Result<(), Refusal> {
    let mut expected = before.clone();
    let section_key = Value::String(SECTION.to_string());
    let Value::Mapping(root) = &mut expected else {
        return Err(Refusal::NotMapping);
    };
    if !matches!(root.get(&section_key), Some(Value::Mapping(_))) {
        // 这一段还没有，或者是空的一段（读出来是 null）：核对时当作空映射。
        if !matches!(root.get(&section_key), None | Some(Value::Null)) {
            return Err(Refusal::SectionNotMapping);
        }
        root.insert(section_key.clone(), Value::Mapping(Mapping::new()));
    }
    let Some(Value::Mapping(records)) = root.get_mut(&section_key) else {
        return Err(Refusal::SectionNotMapping);
    };
    records.insert(
        Value::String(RECORD.to_string()),
        expected_record(token),
    );
    let parsed = empty_document_when_null(parse_unlabelled(after)?);
    if parsed != expected {
        return Err(Refusal::Verification);
    }
    Ok(())
}

fn expected_record(token: &str) -> Value {
    let payload = mapping([
        ("version", Value::Number(1_u32.into())),
        ("token", Value::String(token.to_string())),
        ("issuer", Value::String(deepseek::PLATFORM_ORIGIN.to_string())),
    ]);
    Value::Mapping(mapping([
        ("kind", Value::String("grant".to_string())),
        ("payload", Value::Mapping(payload)),
    ]))
}

fn mapping(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Mapping {
    let mut mapping = Mapping::new();
    for (key, value) in entries {
        mapping.insert(Value::String(key.to_string()), value);
    }
    mapping
}

fn empty_document() -> Value {
    Value::Mapping(Mapping::new())
}

fn empty_document_when_null(document: Value) -> Value {
    if document.is_null() {
        empty_document()
    } else {
        document
    }
}

/// 解析一份文本；失败时只留解析器给的位置。
fn parse_unlabelled(text: &str) -> Result<Value, Refusal> {
    serde_yaml::from_str(text).map_err(|error| {
        Refusal::Unreadable(
            error
                .location()
                .map(|location| (location.line(), location.column())),
        )
    })
}

#[cfg(test)]
#[path = "deepseek_store_tests.rs"]
mod deepseek_store_tests;
