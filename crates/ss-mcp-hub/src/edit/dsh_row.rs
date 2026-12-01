//! The row SkillStar writes for a DeepSeek Harness MCP server, and how it reads
//! one back.
//!
//! A row is one item of an `insert` list: `id`, the plugin `name`, and a `config`.
//! SkillStar models seven config keys. The rest of a row, starting with its `id`,
//! belongs to whoever wrote it and is carried over when the row is taken over,
//! because a patch keyed by that id keeps landing on it.
//!
//! DSH evaluates `!!js` expressions, which a strict YAML parser rejects. While a
//! file is parsed each expression gives way to a plain marker string holding the
//! same text, and is written back as the expression it was.

use crate::edit::yaml_lossless::parse_yaml;
use crate::env_refs::to_dsh_env_expr;
use crate::error::{McpHubError, McpHubResult};
use crate::model::{McpServer, Transport};
use serde_yaml::{Mapping, Value};
use std::collections::BTreeMap;

pub(super) const DSH_PLUGIN_NAME: &str = "@deepseek-ai/dsh-mcp-client";

pub(super) const DSH_INSERT_MARK: &str = "- insert: # skillstar";

/// The only remote transport `@deepseek-ai/dsh-mcp-client` accepts.
pub(super) const DSH_REMOTE_TRANSPORT: &str = "streamable-http";

/// Row keys SkillStar writes. `id` is not one of them: it comes from the row being
/// replaced, because a patch keyed by that id keeps targeting it.
const MANAGED_ROW_KEYS: [&str; 2] = ["name", "config"];

/// Config keys SkillStar writes. The rest of a row's config belongs to the user.
const MANAGED_CONFIG_KEYS: [&str; 7] = [
    "serverName",
    "transport",
    "command",
    "args",
    "env",
    "url",
    "headers",
];

/// Stands in for a `!!js` expression while a file is parsed, and is written back as one.
pub(super) const JS_MARKER: &str = "__SKILLSTAR_JS__:";

pub(super) const EDIT_LABEL: &str = "<dsh-yaml>";

/// The row SkillStar means to write for `server`: its own fields around whatever
/// `existing` holds beyond them, with `!!js` expressions in their parsed form.
pub(super) fn intended_row(server: &McpServer, existing: Option<&Value>) -> Value {
    let existing = existing.and_then(Value::as_mapping);
    let text = |value: &str| Value::String(sanitized_render(value));
    let mut config = Mapping::new();
    config.insert("serverName".into(), text(&server.name));
    match server.transport {
        Transport::Stdio => {
            config.insert("transport".into(), "stdio".into());
            config.insert("command".into(), text(&server.command));
            if !server.args.is_empty() {
                config.insert(
                    "args".into(),
                    Value::Sequence(server.args.iter().map(|arg| text(arg)).collect()),
                );
            }
            if !server.env.is_empty() {
                config.insert("env".into(), string_mapping(&server.env));
            }
        }
        Transport::Http | Transport::Sse => {
            config.insert("transport".into(), DSH_REMOTE_TRANSPORT.into());
            config.insert("url".into(), text(&server.url));
            if !server.headers.is_empty() {
                config.insert("headers".into(), string_mapping(&server.headers));
            }
        }
    }
    if let Some(kept) = existing
        .and_then(|row| row.get("config"))
        .and_then(Value::as_mapping)
    {
        for (key, value) in kept {
            if !is_managed_key(key, &MANAGED_CONFIG_KEYS) {
                config.insert(key.clone(), value.clone());
            }
        }
    }

    let mut row = Mapping::new();
    let id = existing
        .and_then(|existing| str_field(existing, "id"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("skillstar-mcp-{}", server.name));
    row.insert("id".into(), text(&id));
    row.insert("name".into(), DSH_PLUGIN_NAME.into());
    row.insert("config".into(), Value::Mapping(config));
    for (key, value) in existing.into_iter().flatten() {
        if key.as_str() != Some("id") && !is_managed_key(key, &MANAGED_ROW_KEYS) {
            row.insert(key.clone(), value.clone());
        }
    }
    Value::Mapping(row)
}

/// The `- insert: # skillstar` entry holding SkillStar's row for `server`.
pub(super) fn render_dsh_insert_block(
    server: &McpServer,
    existing: Option<&Value>,
) -> McpHubResult<Vec<String>> {
    let existing = existing.and_then(Value::as_mapping);
    let id = existing
        .and_then(|row| str_field(row, "id"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("skillstar-mcp-{}", server.name));
    let mut lines = vec![
        DSH_INSERT_MARK.to_string(),
        format!("    - id: {}", plain_scalar(&id)),
        format!("      name: \"{DSH_PLUGIN_NAME}\""),
        "      config:".to_string(),
        format!("        serverName: {}", yaml_scalar(&server.name)),
    ];
    match server.transport {
        Transport::Stdio => {
            lines.push("        transport: stdio".to_string());
            lines.push(format!(
                "        command: {}",
                yaml_env_or_scalar(&server.command)
            ));
            if !server.args.is_empty() {
                lines.push("        args:".to_string());
                for arg in &server.args {
                    lines.push(format!("          - {}", yaml_env_or_scalar(arg)));
                }
            }
            if !server.env.is_empty() {
                lines.push("        env:".to_string());
                for (key, value) in &server.env {
                    lines.push(format!(
                        "          {}: {}",
                        yaml_scalar(key),
                        yaml_env_or_scalar(value)
                    ));
                }
            }
        }
        Transport::Http | Transport::Sse => {
            lines.push(format!("        transport: {DSH_REMOTE_TRANSPORT}"));
            lines.push(format!("        url: {}", yaml_env_or_scalar(&server.url)));
            if !server.headers.is_empty() {
                lines.push("        headers:".to_string());
                for (key, value) in &server.headers {
                    lines.push(format!(
                        "          {}: {}",
                        yaml_scalar(key),
                        yaml_env_or_scalar(value)
                    ));
                }
            }
        }
    }
    // What SkillStar does not model is the user's; it moves with the row.
    if let Some(config) = existing
        .and_then(|row| row.get("config"))
        .and_then(Value::as_mapping)
    {
        for (key, value) in config {
            if !is_managed_key(key, &MANAGED_CONFIG_KEYS) {
                lines.extend(render_entry(key, value, 8)?);
            }
        }
    }
    for (key, value) in existing.into_iter().flatten() {
        if key.as_str() != Some("id") && !is_managed_key(key, &MANAGED_ROW_KEYS) {
            lines.extend(render_entry(key, value, 6)?);
        }
    }
    Ok(lines)
}

/// The string a mapping holds under `key`, when it holds a string.
pub(super) fn str_field<'a>(map: &'a Mapping, key: &str) -> Option<&'a str> {
    map.get(key)?.as_str()
}

fn is_managed_key(key: &Value, managed: &[&str]) -> bool {
    key.as_str().is_some_and(|key| managed.contains(&key))
}

fn string_mapping(map: &BTreeMap<String, String>) -> Value {
    let mut out = Mapping::new();
    for (key, value) in map {
        out.insert(
            Value::String(key.clone()),
            Value::String(sanitized_render(value)),
        );
    }
    Value::Mapping(out)
}

/// `key: value` in block style at `indent`, the way SkillStar writes its own rows.
fn render_entry(key: &Value, value: &Value, indent: usize) -> McpHubResult<Vec<String>> {
    let pad = " ".repeat(indent);
    let key = match key {
        Value::String(text) => plain_scalar(text),
        other => scalar_text(other)?,
    };
    match value {
        Value::Mapping(map) if !map.is_empty() => {
            let mut lines = vec![format!("{pad}{key}:")];
            for (key, value) in map {
                lines.extend(render_entry(key, value, indent + 2)?);
            }
            Ok(lines)
        }
        Value::Sequence(items) if !items.is_empty() => {
            let mut lines = vec![format!("{pad}{key}:")];
            for item in items {
                lines.extend(render_item(item, indent + 2)?);
            }
            Ok(lines)
        }
        other => Ok(vec![format!("{pad}{key}: {}", scalar_text(other)?)]),
    }
}

/// One `- item` of a block sequence at `indent`.
fn render_item(item: &Value, indent: usize) -> McpHubResult<Vec<String>> {
    let mut lines = Vec::new();
    match item {
        Value::Mapping(map) if !map.is_empty() => {
            for (key, value) in map {
                lines.extend(render_entry(key, value, indent + 2)?);
            }
        }
        Value::Sequence(items) if !items.is_empty() => {
            for item in items {
                lines.extend(render_item(item, indent + 2)?);
            }
        }
        other => {
            return Ok(vec![format!(
                "{}- {}",
                " ".repeat(indent),
                scalar_text(other)?
            )]);
        }
    }
    // The collection's first line hangs off the dash instead of its own indentation.
    if let Some(first) = lines.first_mut() {
        *first = format!("{}- {}", " ".repeat(indent), first.trim_start());
    }
    Ok(lines)
}

/// One YAML scalar as text: a round-tripping `!!js` expression, or whatever
/// quoting the value needs.
fn scalar_text(value: &Value) -> McpHubResult<String> {
    match value {
        Value::String(text) => Ok(yaml_env_or_scalar(text)),
        Value::Tagged(_) => Err(McpHubError::ConfigEdit {
            path: EDIT_LABEL.into(),
            detail: "a field of the existing row carries a YAML tag SkillStar cannot carry over"
                .to_string(),
        }),
        other => serde_yaml::to_string(other)
            .map(|text| text.trim_end().to_string())
            .map_err(|err| McpHubError::ConfigEdit {
                path: EDIT_LABEL.into(),
                detail: format!("could not render a field of the existing row: {err}"),
            }),
    }
}

fn yaml_scalar(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""))
}

/// A string the way YAML spells it unquoted when it can, quoted when it must.
fn plain_scalar(s: &str) -> String {
    serde_yaml::to_string(&Value::String(s.to_string()))
        .map(|text| text.trim_end().to_string())
        .unwrap_or_else(|_| yaml_scalar(s))
}

/// A managed string on disk: an env reference becomes the `!!js` expression DSH
/// evaluates, and so does the expression a row was read with.
fn yaml_env_or_scalar(s: &str) -> String {
    if let Some(js) = to_dsh_env_expr(s) {
        return format!("!!js {js}");
    }
    if let Some(expr) = s.strip_prefix(JS_MARKER) {
        return format!("!!js {expr}");
    }
    yaml_scalar(s)
}

/// A managed string as the sanitized parse of its rendering holds it.
fn sanitized_render(s: &str) -> String {
    match to_dsh_env_expr(s) {
        Some(js) => format!("{JS_MARKER}{js}"),
        None => s.to_string(),
    }
}

pub(super) fn yaml_string_map(val: Option<&Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(map) = val.and_then(Value::as_mapping) else {
        return out;
    };
    for (key, val) in map {
        if let (Some(ks), Some(vs)) = (key.as_str(), val.as_str()) {
            // Restore `!!js process.env.VAR` markers back to canonical `${VAR}`.
            if let Some(rest) = vs.strip_prefix("__SKILLSTAR_JS__:process.env.") {
                out.insert(ks.to_string(), format!("${{{rest}}}"));
            } else {
                out.insert(ks.to_string(), vs.to_string());
            }
        }
    }
    out
}

/// Replace every `!!js` expression with a plain string holding the same text,
/// so a strict YAML parser can read a file DSH accepts.
pub(super) fn neutralize_yaml_js_tags(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.lines() {
        if let Some(idx) = line.find("!!js ") {
            let (before, after) = line.split_at(idx);
            let expr = after.trim_start_matches("!!js ").trim();
            let encoded = serde_json::to_string(&format!("{JS_MARKER}{expr}"))
                .unwrap_or_else(|_| "\"\"".to_string());
            out.push_str(before);
            out.push_str(&encoded);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// The single entry a rendered block parses to.
pub(super) fn rendered_entry(block: &[String]) -> McpHubResult<Value> {
    match parse_yaml(&neutralize_yaml_js_tags(&block.join("\n")))? {
        Value::Sequence(mut items) if items.len() == 1 => Ok(items.remove(0)),
        _ => Err(McpHubError::ConfigEdit {
            path: EDIT_LABEL.into(),
            detail: "rendered MCP block did not parse back as one patch entry".to_string(),
        }),
    }
}
