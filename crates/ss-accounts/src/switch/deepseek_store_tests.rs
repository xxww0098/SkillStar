//! 改官方客户端凭据文件的测试。排版取自真机文件的脱敏副本
//! （`tests/fixtures/deepseek/credentials_redacted.yaml`，2026-12-12 落盘）：键、缩进、顺序、
//! 结尾换行都与 `~/.dsh/.credentials.yaml` 相同，凭据与身份值换成了同形的占位。

use serde_yaml::Value;

use super::*;

const REAL_FILE: &str =
    include_str!("../../tests/fixtures/deepseek/credentials_redacted.yaml");
/// 那份文件里 DeepSeek 账号的令牌占位。
const STORED: &str = "REDACTED-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
const NEW: &str = "new-token-00000000000000000000000000000000000000000000000000000000";
const ISSUER: &str = "https://platform.deepseek.com";
/// 真文件里那一条记录从第几行开始（从 0 数），一共几行。
const RECORD_LINE: usize = 11;
const RECORD_LINES: usize = 6;

fn parsed(text: &str) -> Value {
    parse_unlabelled(text).expect("the text parses")
}

/// 这一条记录写进官方客户端那份文件时的样子：它的键缩进两格。
fn client_record(token: &str) -> String {
    format!(
        "  {RECORD}:\n    kind: grant\n    payload:\n      version: 1\n      token: \"{token}\"\n      issuer: {ISSUER}\n"
    )
}

/// 去掉那一条记录之后的文档：拿它比「别处一件没变」。
fn without_record(document: &Value) -> Value {
    let mut rest = document.clone();
    if let Value::Mapping(records) = rest.get_mut(SECTION).expect("the section") {
        records.remove(RECORD);
    }
    rest
}

/// 真文件里那一条记录所在的几行（登出后的样子就是把它们删掉）。
fn logged_out() -> String {
    REAL_FILE
        .lines()
        .enumerate()
        .filter(|(index, _)| !(RECORD_LINE..RECORD_LINE + RECORD_LINES).contains(index))
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[test]
fn the_real_file_reads_back_exactly_the_deepseek_login() {
    let document = parsed(REAL_FILE);
    assert_eq!(token_in(&document).as_deref(), Some(STORED));
    // 设备号那一条记录、浏览器会话、用户存的 API key：都不是登录。
    assert_eq!(token_in(&parsed(&logged_out())), None, "a logged-out client");

    for (from, to, why) in [
        (
            format!("  {RECORD}:\n    kind: grant"),
            format!("  {RECORD}:\n    kind: api-key"),
            "the record is not a grant",
        ),
        (
            format!("issuer: {ISSUER}\nrefs:"),
            "issuer: https://staging.example\nrefs:".to_string(),
            "the login belongs to another platform",
        ),
        (
            format!("token: {STORED}"),
            "token: \"  \"".to_string(),
            "a blank token",
        ),
        (
            format!("token: {STORED}"),
            "token: null".to_string(),
            "a null token",
        ),
    ] {
        let text = REAL_FILE.replace(&from, &to);
        assert!(text != REAL_FILE, "the edit did not apply: {why}");
        assert_eq!(token_in(&parsed(&text)), None, "{why}");
    }
    // 没有这一段、空文档、只有一个键、顶层是个列表：都没有登录可读。
    for text in [
        "",
        "version: 1\n",
        "refs:\n  DEEPSEEK_API_KEY: sk-1\n",
        "- a\n- list\n",
    ] {
        assert_eq!(token_in(&parsed(text)), None, "{text:?}");
    }
}

#[test]
fn rendering_replaces_the_one_record_and_leaves_every_other_line_as_it_was() {
    let after = render(Some(REAL_FILE), NEW).expect("rendered");
    let before: Vec<&str> = REAL_FILE.lines().collect();
    let rendered: Vec<&str> = after.lines().collect();
    assert_eq!(rendered.len(), before.len(), "the record keeps its size");
    let changed: Vec<usize> = (0..before.len())
        .filter(|&index| before[index] != rendered[index])
        .collect();
    assert_eq!(
        changed,
        [RECORD_LINE + 4],
        "only the token line of that one record is rewritten"
    );
    assert_eq!(rendered[RECORD_LINE + 4], format!("      token: \"{NEW}\""));
    assert!(after.ends_with('\n'), "the file still ends with a newline");

    let document = parsed(&after);
    assert_eq!(token_in(&document).as_deref(), Some(NEW));
    assert_eq!(
        without_record(&document),
        without_record(&parsed(REAL_FILE)),
        "everything but that one record reads the same"
    );
}

#[test]
fn a_logged_out_client_gets_the_record_back_at_the_end_of_its_section() {
    let before = logged_out();
    let after = render(Some(&before), NEW).expect("rendered");
    let before: Vec<&str> = before.lines().collect();
    let after: Vec<&str> = after.lines().collect();
    assert_eq!(after.len(), before.len() + RECORD_LINES);
    let record = client_record(NEW);
    let expected: Vec<&str> = record.lines().collect();
    assert_eq!(
        &after[RECORD_LINE..RECORD_LINE + RECORD_LINES],
        expected.as_slice(),
        "the record is written the way the client writes it, after the device record"
    );
    assert_eq!(
        &after[..RECORD_LINE],
        &before[..RECORD_LINE],
        "what came before it is untouched"
    );
    assert_eq!(
        &after[RECORD_LINE + RECORD_LINES..],
        &before[RECORD_LINE..],
        "refs and everything after them are untouched"
    );
    assert_eq!(token_in(&parsed(&after.join("\n"))).as_deref(), Some(NEW));
}

#[test]
fn a_file_without_a_records_section_gets_one_at_the_end() {
    // 只存了 API key 的文件：末尾开一段，别的原样（官方客户端新建这一段时也添在最后）。
    let text = concat!(
        "version: 1\n",
        "refs:\n",
        "  DEEPSEEK_API_KEY: sk-keep\n",
    );
    let after = render(Some(text), NEW).expect("rendered");
    assert_eq!(after, format!("{text}records:\n{}", client_record(NEW)));

    // 结尾的空行还留在最后。
    let padded = format!("{text}\n\n");
    let after = render(Some(&padded), NEW).expect("rendered");
    assert_eq!(
        after,
        format!("{text}records:\n{}\n\n", client_record(NEW))
    );

    // 空的一段被写成了花括号：换成块式，位置不动。
    let braces = concat!(
        "version: 1\n",
        "records: {}\n",
        "refs:\n",
        "  A: \"1\"\n",
    );
    let after = render(Some(braces), NEW).expect("rendered");
    assert_eq!(
        after,
        format!("version: 1\nrecords:\n{}refs:\n  A: \"1\"\n", client_record(NEW))
    );
}

#[test]
fn an_empty_file_gets_the_whole_document_the_client_would_write() {
    // 官方客户端把空文档当空库，自己一写就带上 `version: 1`；只添一段的话，它会因为文档
    // 没有版本号而拒绝加载。所以空文件、只有空白的文件都从头写整份，和文件不存在时一样。
    for text in ["", "\n", "  \n\n", " \n"] {
        let after = render(Some(text), NEW).expect("rendered");
        assert_eq!(
            after,
            format!("version: 1\nrecords:\n{}", client_record(NEW)),
            "{text:?}"
        );
    }
}

#[test]
fn a_document_that_only_has_its_version_gets_the_section_after_it() {
    // 只剩 `version: 1` 的文件不是空文档：那一段开在它后面，版本号不动。
    let after = render(Some("version: 1\n"), NEW).expect("rendered");
    assert_eq!(
        after,
        format!("version: 1\nrecords:\n{}", client_record(NEW))
    );
    let after = render(Some("version: 1"), NEW).expect("rendered");
    assert_eq!(after, format!("version: 1\nrecords:\n{}", client_record(NEW)));
}

#[test]
fn a_missing_file_gets_the_document_the_client_itself_writes() {
    let after = render(None, NEW).expect("rendered");
    assert_eq!(after, format!("version: 1\nrecords:\n{}", client_record(NEW)));
    let document = parsed(&after);
    assert_eq!(document.as_mapping().expect("a mapping").len(), 2);
    assert_eq!(token_in(&document).as_deref(), Some(NEW));
}

#[test]
fn an_empty_section_takes_the_record_at_two_spaces() {
    // 空的一段（`records:` 后面直接是下一个顶层键，或只有空行）：记录写成两格缩进。
    for before in [
        "version: 1\nrecords:\nrefs:\n  A: b\n",
        "version: 1\nrecords:\n\n\nrefs:\n  A: b\n",
        "version: 1\nrecords:\n",
    ] {
        let after = render(Some(before), NEW).expect("rendered");
        let record = client_record(NEW);
        let at = before.find("records:\n").expect("the section") + "records:\n".len();
        let trailing = &before[at..];
        let blank = trailing.len() - trailing.trim_start_matches('\n').len();
        assert_eq!(
            after,
            format!(
                "{}records:\n{}{}{}",
                &before[..at - "records:\n".len()],
                record,
                "\n".repeat(blank),
                trailing.trim_start_matches('\n')
            ),
            "{before:?}"
        );
    }
}

#[test]
fn blank_lines_around_the_record_stay_where_they_are() {
    // 记录在：原位整条换，前后的空行不动。
    let before = concat!(
        "version: 1\n",
        "records:\n",
        "\n",
        "  deepseek-account-platform/default:\n",
        "    kind: grant\n",
        "    payload:\n",
        "      version: 1\n",
        "      token: \"old\"\n",
        "      issuer: https://platform.deepseek.com\n",
        "\n",
        "\n",
        "  deepseek-account-platform/device:\n",
        "    kind: grant\n",
        "    payload:\n",
        "      id: 3333\n",
        "\n",
        "\n",
        "refs: {}\n",
    );
    assert!(before.contains(&client_record("old")));
    let after = render(Some(before), NEW).expect("rendered");
    assert_eq!(
        after,
        before.replace("token: \"old\"", &format!("token: \"{NEW}\""))
    );

    // 记录不在：新记录接在最后一个子项后面，段尾那两行空行还留在它和 refs 之间。
    let without = before.replace(&client_record("old"), "");
    assert_ne!(without, before);
    assert_eq!(token_in(&parsed(&without)), None);
    let after = render(Some(&without), NEW).expect("rendered");
    assert_eq!(after, without.replace("      id: 3333\n", &format!("      id: 3333\n{}", client_record(NEW))));
    assert_eq!(
        after.replace(&client_record(NEW), ""),
        without,
        "the blank lines and everything else stay where they were"
    );
}

#[test]
fn a_file_without_a_final_newline_ends_with_one_afterwards() {
    let before = REAL_FILE.trim_end_matches('\n');
    let after = render(Some(before), NEW).expect("rendered");
    assert!(after.ends_with('\n'));
    assert_eq!(token_in(&parsed(&after)).as_deref(), Some(NEW));
}

#[test]
fn layouts_the_client_never_wrote_are_refused() {
    let record = client_record("old");
    for (text, why) in [
        (
            "version: 1\n# a hand-written note\nrecords:\n".to_string(),
            "a comment",
        ),
        ("version: 1\r\nrecords:\r\n".to_string(), "CRLF"),
        (
            "version: 1\nrecords:\n\tdeepseek-account-platform/default:\n".to_string(),
            "a tab",
        ),
        (
            "version: 1\nrecords: {deepseek-account-platform/default: {kind: grant}}\n".to_string(),
            "flow style",
        ),
        (
            "version: 1\nrecords:\n  deepseek-account-platform/default: {kind: grant, payload: {token: old}}\n"
                .to_string(),
            "the record in flow style",
        ),
        (
            "---\nversion: 1\nrecords:\n".to_string(),
            "a document marker",
        ),
        (
            "%YAML 1.2\n---\nversion: 1\nrecords:\n".to_string(),
            "a directive",
        ),
        (
            "version: 1\nrecords:\nrecords:\n".to_string(),
            "the section twice",
        ),
        ("version: 1\nrecords: null\n".to_string(), "a null section"),
        (
            format!("version: 1\nrecords:\n{record}{record}"),
            "the record twice",
        ),
        (
            concat!(
                "version: 1\n",
                "records:\n",
                "    deepseek-account-platform/device:\n",
                "        kind: grant\n",
                "        payload:\n",
                "            id: 3333\n",
            )
            .to_string(),
            "a section another tool indented",
        ),
        (
            "  version: 1\n  records: {}\n".to_string(),
            "a document another tool indented",
        ),
        (
            "  version: 1\nrecords: {}\n".to_string(),
            "top-level keys that do not line up",
        ),
        // 官方客户端不读没有版本号（或不是第 1 版）的文档：往里写一条也救不回来。
        (
            "records:\n  deepseek-account-platform/default:\n    kind: grant\n".to_string(),
            "no version",
        ),
        ("version: 2\nrecords: {}\n".to_string(), "another version"),
        ("version: '1'\nrecords: {}\n".to_string(), "a quoted version"),
        ("- just\n- a list\n".to_string(), "not a mapping"),
        ("just a scalar\n".to_string(), "not a mapping"),
    ] {
        let reason = render(Some(&text), NEW).expect_err(why).to_string();
        assert!(!reason.is_empty(), "{why}");
        assert!(
            !reason.contains("old") && !reason.contains("3333"),
            "{why}: the reason quotes the file: {reason}"
        );
    }
    // 没有版本号的那一种点明原因，别只说「排版不对」。
    let unversioned = render(Some("records:\n  other: 1\n"), NEW).expect_err("no version");
    assert!(
        matches!(unversioned, Refusal::Unversioned),
        "got {unversioned:?}"
    );
    assert!(unversioned.to_string().contains("version: 1"));
    // 认不出排版的那几种报的都是同一条，读不出的那一种带着位置。
    let indented = render(Some("  version: 1\n  records: {}\n"), NEW).expect_err("indented");
    assert!(matches!(indented, Refusal::Unrecognized), "{indented:?}");
    let broken = render(Some("records: [\n"), NEW).expect_err("broken");
    assert!(
        matches!(broken, Refusal::Unreadable(Some(_))),
        "{broken:?}"
    );
}

#[test]
fn a_file_the_client_cannot_load_anyway_is_still_read_for_a_login() {
    // 写的一侧 refuses；读的一侧只认那一条记录：官方客户端读不读这份文档，与这里能不能
    // 把登录导进来无关。
    let hand_edited = format!("# notes\n{REAL_FILE}");
    assert!(render(Some(&hand_edited), NEW).is_err());
    assert_eq!(
        token_in(&parsed(&hand_edited)).as_deref(),
        Some(STORED)
    );
}

#[test]
fn a_token_that_cannot_be_a_deepseek_token_is_refused() {
    for bad in ["", " ", "a b", "含中文", "a\nb", "a\tb", "\u{7f}"] {
        assert!(render(Some(REAL_FILE), bad).is_err(), "{bad:?}");
        assert!(render(None, bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_token_is_always_read_back_exactly_as_it_was_written() {
    // 这些不是平台发得出的令牌，但写进去的东西读回来必须一字不差：YAML 会把 `123` 读成
    // 整数、`true` 读成布尔、`*x` 读成别名。令牌一律写成双引号字符串就不怕这些。
    for token in [
        "123",
        "0x1F",
        "1e5",
        ".5",
        "1_000",
        "0o7",
        "true",
        "True",
        "null",
        "Null",
        "~",
        "yes",
        "off",
        "#x",
        "-x",
        "a\"b",
        "a\\b",
        "*ref",
        "&anchor",
        "!tag",
        "%y",
        "@x",
        "`x",
        "=v",
        ">x",
        ",x",
        "[x]",
        "{x}",
        "'q'",
        "|x",
        "?x",
        ":x",
        "sk-abc.def/ghi+jkl=",
        "x".repeat(200).as_str(),
    ] {
        let after = match render(Some(REAL_FILE), token) {
            Ok(after) => after,
            Err(reason) => panic!("{token:?}: {reason}"),
        };
        assert_eq!(
            token_in(&parsed(&after)).as_deref(),
            Some(token),
            "{token:?}"
        );
    }
}

#[test]
fn an_unreadable_file_is_reported_by_position_without_quoting_it() {
    let path = std::path::Path::new("/home/dev/.dsh/.credentials.yaml");
    let error = match parse(
        path,
        "records:\n  deepseek-account-platform/default: [unclosed\n  token: sk-a-secret-value\n",
    ) {
        Err(error) => error,
        Ok(_) => panic!("an unclosed flow sequence is not a document"),
    };
    let shown = error.to_string();
    assert!(shown.contains("不是一份读得出的 YAML 文档"), "{shown}");
    assert!(shown.contains(&path.display().to_string()), "{shown}");
    assert!(
        !shown.contains("sk-a-secret-value")
            && !format!("{error:?}").contains("sk-a-secret-value"),
        "the file's contents stay out of the error: {shown}"
    );

    // 空文本是一份空文档，不是错误。
    let empty = parse(path, "").expect("an empty document");
    assert!(empty.as_mapping().expect("a mapping").is_empty());
    assert_eq!(
        token_in(&parse(path, REAL_FILE).expect("the real file")),
        Some(STORED.to_string())
    );
}
