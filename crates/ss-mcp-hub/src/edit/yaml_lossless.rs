use crate::error::{McpHubError, McpHubResult};
use serde_yaml::{Mapping, Value};

/// Parse a YAML file into `serde_yaml::Value`. Blank documents map to an empty Mapping.
pub fn parse_yaml(input: &str) -> McpHubResult<Value> {
    if input.trim().is_empty() {
        return Ok(Value::Mapping(Mapping::new()));
    }
    serde_yaml::from_str(input).map_err(|err| McpHubError::ConfigParse {
        path: "<yaml>".to_string(),
        detail: err.to_string(),
    })
}

/// Top-level line block editor for YAML configs (e.g. Goose `extensions`, Hermes `mcp_servers`).
/// Unrelated top-level sections, document markers (`---`), and surrounding comments stay byte-intact.
pub fn patch_yaml_section_entry(
    src: &str,
    section_key: &str,
    entry_key: &str,
    entry_val: Option<&Value>,
) -> McpHubResult<String> {
    let mut parsed = parse_yaml(src)?;
    let root_map = parsed
        .as_mapping_mut()
        .ok_or_else(|| McpHubError::ConfigParse {
            path: "<yaml>".to_string(),
            detail: "expected top-level YAML mapping".to_string(),
        })?;
    let sec_k = Value::String(section_key.to_string());
    let ent_k = Value::String(entry_key.to_string());

    if let Some(val) = entry_val {
        let mut sec_map = root_map
            .get(&sec_k)
            .and_then(|v| v.as_mapping())
            .cloned()
            .unwrap_or_default();
        sec_map.insert(ent_k, val.clone());
        root_map.insert(sec_k.clone(), Value::Mapping(sec_map));
    } else if let Some(sec_map) = root_map.get_mut(&sec_k).and_then(|v| v.as_mapping_mut()) {
        sec_map.remove(&ent_k);
        if sec_map.is_empty() {
            // Keep explicit empty section or remove if absent cleanly — preserve sibling behavior cleanly.
            root_map.insert(sec_k.clone(), Value::Mapping(Mapping::new()));
        }
    } else {
        return Ok(src.to_string());
    }

    let rendered_section = match root_map.get(&sec_k) {
        Some(section_val) => {
            let mut single = Mapping::new();
            single.insert(sec_k, section_val.clone());
            let yaml = serde_yaml::to_string(&Value::Mapping(single)).map_err(|err| {
                McpHubError::ConfigEdit {
                    path: "<yaml>".to_string(),
                    detail: err.to_string(),
                }
            })?;
            yaml.strip_prefix("---\n")
                .unwrap_or(&yaml)
                .trim_end_matches('\n')
                .to_string()
        }
        None => String::new(),
    };

    let normalized = src.replace("\r\n", "\n");
    if normalized.trim().is_empty() {
        return Ok(if rendered_section.is_empty() {
            String::new()
        } else {
            format!("{rendered_section}\n")
        });
    }

    let lines: Vec<&str> = normalized.trim_end_matches('\n').split('\n').collect();
    let (sec_start, sec_end) = find_top_level_yaml_block(&lines, section_key);

    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len() + 16);
    if let Some((start, end)) = sec_start.zip(sec_end) {
        for line in &lines[..start] {
            out_lines.push((*line).to_string());
        }
        if !rendered_section.is_empty() {
            for r_line in rendered_section.lines() {
                out_lines.push(r_line.to_string());
            }
        }
        for line in &lines[end..] {
            out_lines.push((*line).to_string());
        }
    } else {
        for line in &lines {
            out_lines.push((*line).to_string());
        }
        if !rendered_section.is_empty() {
            if out_lines.last().is_some_and(|l| !l.trim().is_empty()) {
                out_lines.push(String::new());
            }
            for r_line in rendered_section.lines() {
                out_lines.push(r_line.to_string());
            }
        }
    }

    let mut out = out_lines.join("\n").trim_end_matches('\n').to_string();
    if !out.is_empty() {
        out.push('\n');
    }
    Ok(out)
}

fn find_top_level_yaml_block(lines: &[&str], section_key: &str) -> (Option<usize>, Option<usize>) {
    let quoted = format!("\"{section_key}\":");
    let squoted = format!("'{section_key}':");
    let bare = format!("{section_key}:");

    let mut start = None;
    let mut end = None;
    for (idx, line) in lines.iter().enumerate() {
        if line.starts_with(' ') || line.starts_with('\t') || line.starts_with('#') {
            continue;
        }
        let trimmed = line.trim_end();
        if trimmed == "---" || trimmed == "..." || trimmed.is_empty() {
            continue;
        }
        if start.is_none() {
            if line.starts_with(&bare) || line.starts_with(&quoted) || line.starts_with(&squoted) {
                start = Some(idx);
            }
        } else {
            end = Some(idx);
            break;
        }
    }
    let Some(s) = start else {
        return (None, None);
    };
    let mut e = end.unwrap_or(lines.len());
    // Exclude trailing blank lines and top-level `#` comments before the next section or EOF
    // so comments between top-level sections remain untouched outside the replaced block.
    while e > s + 1 && (lines[e - 1].trim().is_empty() || lines[e - 1].starts_with('#')) {
        e -= 1;
    }
    (Some(s), Some(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_yaml_preserves_inter_section_comments() {
        let yaml_src = "extensions:\n  old:\n    cmd: echo\n\n# User model block\nGOOSE_MODEL: gpt-5\n";
        let mut entry = Mapping::new();
        entry.insert("cmd".into(), "npx".into());
        let patched = patch_yaml_section_entry(yaml_src, "extensions", "new", Some(&Value::Mapping(entry))).unwrap();
        assert!(patched.contains("# User model block"), "{patched}");
        assert!(patched.contains("GOOSE_MODEL: gpt-5"), "{patched}");
    }
}
