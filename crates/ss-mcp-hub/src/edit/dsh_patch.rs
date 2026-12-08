//! Line-level editor for DeepSeek Harness patch files (`cordis.patch.yml`).
//!
//! A patch file is a top-level YAML sequence of loader entries. An MCP server is
//! one row of an entry's `insert` list, keyed by `config.serverName`, so an edit
//! addresses single rows: the other rows of that list, sibling entries, and the
//! blank lines and column-0 comments between entries keep their exact bytes.
//!
//! DSH composes several patch files as layers, each profile's own under a home
//! layer that reaches every profile, and `insert` only appends. A server named
//! in two layers is registered twice, so SkillStar keeps one row of its own in
//! the home layer and takes the others over by name, keeping whatever they hold
//! beyond the fields SkillStar models.
//!
//! What a row of SkillStar's looks like is `dsh_row`.
//!
//! Every result is parsed again and compared with the tree the edit meant to
//! produce. Anything the line scan cannot address is refused, never guessed.

use crate::edit::dsh_row::{
    DSH_PLUGIN_NAME, DSH_REMOTE_TRANSPORT, EDIT_LABEL, intended_row, neutralize_yaml_js_tags,
    render_dsh_insert_block, rendered_entry, str_field, yaml_string_map,
};
use crate::edit::yaml_lossless::parse_yaml;
use crate::error::{McpHubError, McpHubResult};
use crate::model::{McpServer, RemovalScope, Transport};
use regex::Regex;
use serde_yaml::Value;
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::LazyLock;

/// The comment SkillStar writes on its own rows. Only a row under it is SkillStar's
/// to withdraw; rows other tools mark as theirs are taken over by name when a
/// server is synced, never withdrawn.
const OWNERSHIP_MARK: &str = "# skillstar";

#[expect(clippy::expect_used, reason = "regex literal; the bad-name upsert case in `dsh_patch_tests` compiles it")]
static DSH_NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,32}$").expect("DSH server-name regex"));

/// Validate server name constraint enforced by DeepSeek Harness (`@deepseek-ai/dsh-mcp-client`).
pub fn validate_dsh_name(name: &str) -> McpHubResult<()> {
    if DSH_NAME_RE.is_match(name) {
        Ok(())
    } else {
        Err(McpHubError::UnsupportedForAgent {
            agent: "dsh".to_string(),
            reason: "DeepSeek Harness takes a server name of at most 32 letters, digits, - and _"
                .to_string(),
        })
    }
}

/// Parse the MCP servers a patch file registers through `@deepseek-ai/dsh-mcp-client`.
pub fn dsh_extract_servers(src: &str) -> Vec<McpServer> {
    mcp_rows(src)
        .iter()
        .filter_map(|(row, _)| decode_row(row))
        .collect()
}

/// The first row registering `server_name`, as parsed. What it holds beyond the
/// modeled fields is what taking it over keeps.
pub fn dsh_find_row(src: &str, server_name: &str) -> Option<Value> {
    mcp_rows(src)
        .into_iter()
        .find(|(row, _)| server_name_of(row) == Some(server_name))
        .map(|(row, _)| row)
}

/// Servers among `managed` that rows other than SkillStar's own still register.
pub fn dsh_foreign_rows(src: &str, managed: &BTreeSet<String>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (row, owned) in mcp_rows(src) {
        if owned {
            continue;
        }
        if let Some(name) = server_name_of(&row)
            && managed.contains(name)
            && !names.iter().any(|known| known == name)
        {
            names.push(name.to_string());
        }
    }
    names
}

/// Replace every row registering `server.name` with the one SkillStar renders.
///
/// `existing` is that row as it stands, in this file or in a layer below it. Its
/// `id` and everything else SkillStar does not model move into the new row.
pub fn dsh_upsert_server(
    src: &str,
    server: &McpServer,
    existing: Option<&Value>,
) -> McpHubResult<String> {
    validate_dsh_name(&server.name)?;
    if server.transport == Transport::Sse {
        return Err(McpHubError::UnsupportedForAgent {
            agent: "dsh".to_string(),
            reason: "DeepSeek Harness does not support SSE MCP servers".to_string(),
        });
    }
    let block = render_dsh_insert_block(server, existing)?;
    let entry = rendered_entry(&block)?;
    let rendered_row = entry
        .as_mapping()
        .and_then(|entry| entry.get("insert"))
        .and_then(Value::as_sequence)
        .and_then(|rows| rows.first());
    if rendered_row != Some(&intended_row(server, existing)) {
        return Err(unrendered(&server.name));
    }
    edit(src, RemovalScope::ByName, &server.name, Some(block))
}

/// Remove the rows that register `server_name`, as far as `scope` allows.
pub fn dsh_remove_server(
    src: &str,
    server_name: &str,
    scope: RemovalScope,
) -> McpHubResult<String> {
    edit(src, scope, server_name, None)
}

/// Drop the rows `scope` matches under `server_name`, then append `block` when given.
fn edit(
    src: &str,
    scope: RemovalScope,
    server_name: &str,
    block: Option<Vec<String>>,
) -> McpHubResult<String> {
    let lines = if src.trim().is_empty() {
        Vec::new()
    } else {
        split_lines(src)
    };
    let mut intended = parse_entries(src)?;
    let entries = scan_entries(&lines);
    if entries.len() != intended.len() {
        return Err(unaddressable(server_name));
    }

    let mut dropped = vec![false; lines.len()];
    let mut changed = false;
    let mut kept = Vec::with_capacity(intended.len() + usize::from(block.is_some()));

    for (item, entry) in intended.drain(..).zip(&entries) {
        let owned = is_owned_entry(&lines[entry.span.clone()]);
        let Some(map) = item.as_mapping() else {
            kept.push(item);
            continue;
        };
        let Some(rows) = insert_rows(&item) else {
            kept.push(item);
            continue;
        };
        let hits: Vec<bool> = rows
            .iter()
            .map(|row| row_matches(scope, owned, server_name, row))
            .collect();
        if !hits.iter().any(|hit| *hit) {
            kept.push(item);
            continue;
        }
        let spans = entry
            .rows
            .as_ref()
            .filter(|spans| spans.len() == rows.len())
            .ok_or_else(|| unaddressable(server_name))?;
        changed = true;
        for (span, hit) in spans.iter().zip(&hits) {
            if *hit {
                dropped[span.clone()].fill(true);
            }
        }
        let remaining: Vec<Value> = rows
            .iter()
            .zip(&hits)
            .filter(|(_, hit)| !*hit)
            .map(|(row, _)| row.clone())
            .collect();
        if remaining.is_empty() && map.len() == 1 {
            // An `insert` that no longer inserts anything is not an entry worth keeping.
            dropped[entry.span.clone()].fill(true);
            continue;
        }
        let mut next = map.clone();
        next.insert(Value::String("insert".into()), Value::Sequence(remaining));
        kept.push(Value::Mapping(next));
    }

    if let Some(block) = &block {
        kept.push(rendered_entry(block)?);
        changed = true;
    }
    if !changed {
        return Ok(src.to_string());
    }

    let mut out_lines: Vec<&str> = lines
        .iter()
        .zip(&dropped)
        .filter(|(_, gone)| !**gone)
        .map(|(line, _)| *line)
        .collect();
    if let Some(block) = &block {
        out_lines.extend(block.iter().map(String::as_str));
    }
    let mut out = out_lines.join("\n").trim_end_matches('\n').to_string();
    if !out.is_empty() {
        out.push('\n');
    }

    if parse_entries(&out)? != kept {
        return Err(McpHubError::ConfigEdit {
            path: EDIT_LABEL.into(),
            detail: format!(
                "refused to edit MCP row '{server_name}': the result would not parse back to the intended patch"
            ),
        });
    }
    Ok(out)
}

/// The row sits in a shape the line scan cannot take apart, so the file is left alone.
fn unaddressable(server_name: &str) -> McpHubError {
    McpHubError::ConfigEdit {
        path: EDIT_LABEL.into(),
        detail: format!(
            "'{server_name}' sits in a patch entry that is not written one row per line; edit that entry by hand"
        ),
    }
}

/// The row could not be rendered to mean what it must, so the file is left alone.
fn unrendered(server_name: &str) -> McpHubError {
    McpHubError::ConfigEdit {
        path: EDIT_LABEL.into(),
        detail: format!(
            "refused to write MCP row '{server_name}': a field of the existing row cannot be carried over"
        ),
    }
}

/// Whether `row` is one SkillStar wrote for `server_name` (`LedgerOwned`), or
/// any row registering it (`ByName`).
fn row_matches(scope: RemovalScope, owned: bool, server_name: &str, row: &Value) -> bool {
    match scope {
        RemovalScope::ByName => server_name_of(row) == Some(server_name),
        RemovalScope::LedgerOwned => {
            let owned_id = format!("skillstar-mcp-{server_name}");
            owned
                && (server_name_of(row) == Some(server_name)
                    || row.as_mapping().and_then(|map| str_field(map, "id"))
                        == Some(owned_id.as_str()))
        }
    }
}

/// Every MCP client row of a patch file, with the flag telling whether the entry
/// carrying it is SkillStar's own.
fn mcp_rows(src: &str) -> Vec<(Value, bool)> {
    let lines = if src.trim().is_empty() {
        Vec::new()
    } else {
        split_lines(src)
    };
    let entries = scan_entries(&lines);
    top_level_entries(src)
        .into_iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            let owned = entries
                .get(idx)
                .is_some_and(|entry| is_owned_entry(&lines[entry.span.clone()]));
            Some((insert_rows(&item)?.clone(), owned))
        })
        .flat_map(|(rows, owned)| rows.into_iter().map(move |row| (row, owned)))
        .collect()
}

/// The MCP server a row registers, as far as SkillStar models one.
fn decode_row(row: &Value) -> Option<McpServer> {
    let config = row
        .as_mapping()?
        .get("config")
        .and_then(Value::as_mapping)?;
    let transport = match str_field(config, "transport").unwrap_or("stdio") {
        // `http` is what SkillStar wrote before it learned DSH's spelling.
        "http" | DSH_REMOTE_TRANSPORT => Transport::Http,
        "sse" => Transport::Sse,
        _ => Transport::Stdio,
    };
    Some(McpServer {
        name: server_name_of(row)?.to_string(),
        transport,
        command: str_field(config, "command").unwrap_or("").to_string(),
        args: string_list(config.get("args")),
        env: yaml_string_map(config.get("env")),
        url: str_field(config, "url").unwrap_or("").to_string(),
        headers: yaml_string_map(config.get("headers")),
        ..Default::default()
    })
}

/// The name of the MCP server a row registers, if it is a row of the MCP client plugin.
fn server_name_of(row: &Value) -> Option<&str> {
    let map = row.as_mapping()?;
    if str_field(map, "name") != Some(DSH_PLUGIN_NAME) {
        return None;
    }
    str_field(map.get("config").and_then(Value::as_mapping)?, "serverName")
        .filter(|name| !name.is_empty())
}

/// Whether any of an entry's own lines carries the mark SkillStar writes.
fn is_owned_entry(lines: &[&str]) -> bool {
    lines.iter().any(|line| line.contains(OWNERSHIP_MARK))
}

/// The `insert` rows of one top-level entry, when it is a mapping carrying an `insert` sequence.
fn insert_rows(item: &Value) -> Option<&Vec<Value>> {
    item.as_mapping()?.get("insert")?.as_sequence()
}

/// A top-level entry: its own lines, and the lines of each row of its `insert`
/// list when that list is written one row per line.
struct Entry {
    span: Range<usize>,
    rows: Option<Vec<Range<usize>>>,
}

fn scan_entries(lines: &[&str]) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if is_entry_start(line) {
            entries.push(Entry {
                span: idx..idx + 1,
                rows: None,
            });
        } else if let Some(last) = entries.last_mut() {
            last.span.end = idx + 1;
        }
    }
    for entry in &mut entries {
        // What trails an entry introduces the next one, or closes the file. It
        // outlives this entry.
        while entry.span.end > entry.span.start + 1 && is_trivia(lines[entry.span.end - 1]) {
            entry.span.end -= 1;
        }
        entry.rows = scan_rows(lines, &entry.span);
    }
    entries
}

/// Spans of an entry's `insert` rows. `None` when the list is not laid out one
/// row per line.
fn scan_rows(lines: &[&str], span: &Range<usize>) -> Option<Vec<Range<usize>>> {
    let body = &lines[span.start + 1..span.end];
    let (key_line, key_indent) = match lines[span.start].strip_prefix('-') {
        Some(rest) if is_insert_key(rest) => (span.start, 0),
        _ => {
            // An entry may lead with other keys; its keys all sit at the indent of its first one.
            let key_indent = body
                .iter()
                .find(|line| is_significant(line))
                .map(|line| indent_of(line))?;
            let offset = body
                .iter()
                .enumerate()
                .find(|(_, line)| {
                    is_significant(line) && indent_of(line) == key_indent && is_insert_key(line)
                })?
                .0;
            (span.start + 1 + offset, key_indent)
        }
    };
    let after_key = &lines[key_line + 1..span.end];
    let Some(first) = after_key.iter().position(|line| is_significant(line)) else {
        return Some(Vec::new());
    };
    let row_indent = indent_of(after_key[first]);
    if row_indent <= key_indent || !is_row_start(after_key[first]) {
        return None;
    }
    // The list runs until a significant line backs out of its indent.
    let list_end = after_key[first..]
        .iter()
        .position(|line| is_significant(line) && indent_of(line) < row_indent)
        .map_or(span.end, |offset| key_line + 1 + first + offset);

    let mut starts = Vec::new();
    for (offset, line) in after_key.iter().enumerate() {
        if !is_significant(line) {
            continue;
        }
        match indent_of(line).cmp(&row_indent) {
            std::cmp::Ordering::Less => break,
            std::cmp::Ordering::Equal => {
                if !is_row_start(line) {
                    return None;
                }
                starts.push(key_line + 1 + offset);
            }
            std::cmp::Ordering::Greater => {}
        }
    }
    let mut rows = Vec::with_capacity(starts.len());
    for (idx, start) in starts.iter().enumerate() {
        let mut end = starts.get(idx + 1).copied().unwrap_or(list_end);
        // Blank lines and comments trailing a row introduce the next one.
        while end > start + 1 && !is_significant(lines[end - 1]) {
            end -= 1;
        }
        rows.push(*start..end);
    }
    Some(rows)
}

fn split_lines(src: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = src.split('\n').collect();
    if src.ends_with('\n') {
        lines.pop();
    }
    lines
}

/// Top-level entries of a patch file. An empty file has none.
fn parse_entries(src: &str) -> McpHubResult<Vec<Value>> {
    if src.trim().is_empty() {
        return Ok(Vec::new());
    }
    match parse_yaml(&neutralize_yaml_js_tags(src))? {
        Value::Sequence(items) => Ok(items),
        Value::Null => Ok(Vec::new()),
        _ => Err(McpHubError::ConfigParse {
            path: EDIT_LABEL.into(),
            detail: "expected top-level YAML sequence for DSH patch config".to_string(),
        }),
    }
}

/// The entries of a patch file as far as it parses; a file that does not parse
/// as a sequence has none to offer a reader.
fn top_level_entries(src: &str) -> Vec<Value> {
    parse_entries(src).unwrap_or_default()
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

/// A line that is neither blank nor a comment.
fn is_significant(line: &str) -> bool {
    !line.trim().is_empty() && !line.trim_start().starts_with('#')
}

/// Blank lines, column-0 comments and document markers stand between entries;
/// none of them belongs to the one above.
fn is_trivia(line: &str) -> bool {
    line.trim().is_empty()
        || line.starts_with('#')
        || line.starts_with("---")
        || line.starts_with("...")
}

fn is_entry_start(line: &str) -> bool {
    line == "-" || line.starts_with("- ")
}

fn is_row_start(line: &str) -> bool {
    line.trim_start().starts_with("- ")
}

/// `insert:` alone on its line, at most followed by a comment.
fn is_insert_key(text: &str) -> bool {
    let rest = text.trim_start();
    rest == "insert:" || rest.starts_with("insert: #")
}

fn string_list(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "dsh_patch_tests.rs"]
mod dsh_patch_tests;
