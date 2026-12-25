//! 守卫：界面代码里写死的词条键都得在册（某张词表里有一行）。查词查不到就把键名原样画到
//! 屏上——账号页的工具栏曾经挂着 `accountsPage.view`，空态挂着 `accountsPage.noMatchTitle`。
//!
//! 这里扫源码，不靠把每个页面都画一遍：查词的调用（[`super::t`] / [`super::tf`] 和各页
//! 自己的 `mt` / `mtf`（市场）、`ms`（MCP）、`st`（设置））第二个参数是字面量的，那个字面量
//! 必须以词表一行 `("key", "…"` 的样子出现在某个源文件里。键是运行时拼出来的
//! （`format!(…)` 这种）这里管不到；测试代码里的键也不管（夹具会拿不存在的键试回落）。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// 第二个参数是键的查词函数。
const LOOKUPS: [&str; 6] = ["t", "tf", "mt", "mtf", "ms", "st"];

#[test]
fn every_literal_key_the_ui_looks_up_is_in_a_catalog() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rust_files(&root, &mut files);

    // 只看产品在跑的那一段：测试文件整份不看，别的文件截到第一个 `#[cfg(test)]`。
    let sources: Vec<(String, String)> = files
        .into_iter()
        .filter_map(|path| {
            let name = relative(&root, &path)?;
            if is_test_file(&name) {
                return None;
            }
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
            Some((name, production_part(&text).to_owned()))
        })
        .collect();
    assert!(sources.len() > 100, "found {} source files", sources.len());

    let mut known: BTreeSet<String> = BTreeSet::new();
    for (_, text) in &sources {
        known.extend(tuple_keys(text));
    }

    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, text) in &sources {
        for (key, at) in lookup_keys(text) {
            if !known.contains(&key) {
                missing
                    .entry(key)
                    .or_default()
                    .push(format!("{name}:{}", line_of(text, at)));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "keys the UI looks up but no catalog has (the lookup would draw the key itself):\n{}",
        missing
            .iter()
            .map(|(key, where_)| format!("  {key}  <-  {}", where_.join(", ")))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// 仓库里的叫法（`pages/accounts/toolbar.rs`）；不在 `root` 底下的文件不看。
fn relative(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()
        .map(|rel| rel.to_string_lossy().replace('\\', "/"))
}

/// 测试文件：`tests/` 目录下的、叫 `tests.rs` 的、`*_tests.rs` / `*_test.rs` 的，和这份
/// 守卫自己（它通篇是测试代码，却没有 `#[cfg(test)]` 可以截）。
fn is_test_file(name: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or("");
    name.starts_with("tests/")
        || name.contains("/tests/")
        || file == "tests.rs"
        || file.ends_with("_tests.rs")
        || file.ends_with("_test.rs")
}

fn production_part(text: &str) -> &str {
    text.split("#[cfg(test)]").next().unwrap_or("")
}

/// 源码里所有词表行的键：`(`、空白、`"key"`、`,`、空白、`"`。
fn tuple_keys(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut keys = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'(' {
            i += 1;
            continue;
        }
        let mut at = i + 1;
        if skip_whitespace(bytes, &mut at)
            && bytes.get(at) == Some(&b'"')
            && let Some((key, end)) = string_literal(bytes, at)
        {
            at = end;
            if skip_whitespace(bytes, &mut at)
                && bytes.get(at) == Some(&b',')
                && {
                    at += 1;
                    skip_whitespace(bytes, &mut at)
                }
                && bytes.get(at) == Some(&b'"')
                && !key.is_empty()
            {
                keys.push(key);
            }
            i = end;
            continue;
        }
        i += 1;
    }
    keys
}

/// 源码里所有查词调用的字面量键，连同键所在的下标（报位置用）。
fn lookup_keys(text: &str) -> Vec<(String, usize)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    for (offset, byte) in bytes.iter().enumerate() {
        if *byte != b'(' {
            continue;
        }
        let start = word_start(bytes, offset);
        if !LOOKUPS
            .iter()
            .any(|lookup| lookup.as_bytes() == &bytes[start..offset])
        {
            continue;
        }
        // 第一个参数读到顶层的逗号为止（里面可以有括号和字符串），后面就是键。
        let mut cursor = offset + 1;
        if end_of_arg(bytes, &mut cursor).is_none()
            || bytes.get(cursor) != Some(&b',')
            || {
                cursor += 1;
                !skip_whitespace(bytes, &mut cursor) || bytes.get(cursor) != Some(&b'"')
            }
        {
            continue;
        }
        if let Some((key, _)) = string_literal(bytes, cursor)
            && !key.is_empty()
        {
            found.push((key, cursor));
        }
    }
    found
}

/// 从 `cursor` 起读完一个顶层实参，停在它的逗号或右括号上。
fn end_of_arg(bytes: &[u8], cursor: &mut usize) -> Option<()> {
    let mut depth = 0usize;
    while *cursor < bytes.len() {
        match bytes[*cursor] {
            b'"' => {
                let (_, end) = string_literal(bytes, *cursor)?;
                *cursor = end;
            }
            b'(' => {
                depth += 1;
                *cursor += 1;
            }
            b')' => {
                if depth == 0 {
                    return Some(());
                }
                depth -= 1;
                *cursor += 1;
            }
            b',' if depth == 0 => return Some(()),
            _ => *cursor += 1,
        }
    }
    None
}

/// `end` 前面紧挨着的那个词从哪儿开始（词由字母、数字、下划线组成）。
fn word_start(bytes: &[u8], end: usize) -> usize {
    let mut start = end;
    while start > 0
        && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_')
    {
        start -= 1;
    }
    start
}

fn skip_whitespace(bytes: &[u8], cursor: &mut usize) -> bool {
    while bytes
        .get(*cursor)
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        *cursor += 1;
    }
    bytes.get(*cursor).is_some()
}

/// 从 `at`（正对着开头的引号）读一个字符串字面量：内容和它后面那个下标。
fn string_literal(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    if bytes.get(at) != Some(&b'"') {
        return None;
    }
    let mut out: Vec<u8> = Vec::new();
    let mut i = at + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                // 转义：键里不会有，照抄下一个字节。
                out.extend(bytes.get(i + 1).copied());
                i += 2;
            }
            b'"' => return Some((String::from_utf8_lossy(&out).into_owned(), i + 1)),
            _ => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    None
}

fn line_of(text: &str, at: usize) -> usize {
    1 + text[..at].matches('\n').count()
}
