//! SKILL.md 分块器（frontmatter + markdown 分块）。

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdBlock {
    Code(String),
    Prose(String),
}

/// `skill_reader.rs peel_frontmatter`：`---\n…\n---` 变 ```yaml 栅栏；CRLF 归一。
pub fn peel_frontmatter(text: &str) -> (Option<String>, String) {
    let normalized = text.replace("\r\n", "\n");
    if let Some(after) = normalized.strip_prefix("---\n")
        && let Some(end) = after.find("\n---")
    {
        let yaml = after[..end].trim_end();
        let mut body = &after[end + 4..];
        if body.starts_with('\n') {
            body = &body[1..];
        }
        return (
            Some(format!("```yaml\n{yaml}\n```")),
            body.to_string(),
        );
    }
    (None, normalized)
}

fn flush_prose(blocks: &mut Vec<MdBlock>, prose: &mut String) {
    let trimmed = prose.trim();
    if !trimmed.is_empty() {
        blocks.push(MdBlock::Prose(trimmed.to_string()));
    }
    prose.clear();
}

/// `skill_reader.rs split_markdown`：Code 块 + 空行分隔的 Prose 块。
pub fn split_markdown(text: &str) -> Vec<MdBlock> {
    let (front, body) = peel_frontmatter(text);
    let mut blocks: Vec<MdBlock> = Vec::new();
    if let Some(front) = front {
        blocks.push(MdBlock::Code(front));
    }
    let mut prose = String::new();
    let mut code = String::new();
    let mut in_code = false;
    for line in body.split('\n') {
        if in_code {
            code.push_str(line);
            code.push('\n');
            if line.trim_start().starts_with("```") {
                in_code = false;
                blocks.push(MdBlock::Code(code.trim_end().to_string()));
                code.clear();
            }
            continue;
        }
        if line.trim_start().starts_with("```") {
            flush_prose(&mut blocks, &mut prose);
            in_code = true;
            code.push_str(line);
            code.push('\n');
            continue;
        }
        if line.trim().is_empty() {
            flush_prose(&mut blocks, &mut prose);
            continue;
        }
        if !prose.is_empty() {
            prose.push('\n');
        }
        prose.push_str(line);
    }
    if in_code {
        blocks.push(MdBlock::Code(code.trim_end().to_string()));
    } else {
        flush_prose(&mut blocks, &mut prose);
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peel_frontmatter_turns_yaml_into_code_and_normalizes_crlf() {
        let (front, body) = peel_frontmatter("---\nname: x\n---\n# Title\n");
        assert_eq!(front.as_deref(), Some("```yaml\nname: x\n```"));
        assert_eq!(body, "# Title\n");
        let (none, kept) = peel_frontmatter("hello\r\nworld");
        assert!(none.is_none());
        assert_eq!(kept, "hello\nworld");
    }

    #[test]
    fn split_markdown_separates_code_and_prose_blocks() {
        let blocks = split_markdown("intro\n\n```rust\nfn main() {}\n```\n\nafter\n");
        assert_eq!(blocks.len(), 3);
        assert!(matches!(&blocks[0], MdBlock::Prose(text) if text == "intro"));
        assert!(matches!(&blocks[1], MdBlock::Code(text) if text.starts_with("```rust")));
        assert!(matches!(&blocks[2], MdBlock::Prose(text) if text == "after"));
    }

    #[test]
    fn split_markdown_handles_frontmatter_as_first_code_block() {
        let blocks = split_markdown("---\nname: a\n---\nbody text");
        assert!(matches!(&blocks[0], MdBlock::Code(text) if text.contains("yaml")));
        assert!(matches!(&blocks[1], MdBlock::Prose(text) if text == "body text"));
    }
}