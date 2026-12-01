use super::*;
use RemovalScope::{ByName, LedgerOwned};

/// The layout magpie writes today: its marker is an indented comment on the entry's second line.
const MAGPIE_MARKER_INDENTED: &str = "\
- insert:
    # magpie
    - id: magpie-mcp-context7
      name: \"@deepseek-ai/dsh-mcp-client\"
      config:
        serverName: \"context7\"
        transport: \"streamable-http\"
        url: \"https://mcp.context7.com/mcp\"
";

/// The layout magpie wrote before: its marker trails the `insert:` key itself.
const MAGPIE_MARKER_INLINE: &str = "\
- insert: # magpie
    - id: magpie-mcp-context7
      name: \"@deepseek-ai/dsh-mcp-client\"
      config:
        serverName: \"context7\"
        transport: \"stdio\"
        command: npx
";

const HEADER: &str = "\
# Your patch layer for this dsh profile, applied after every bundle layer:
# a top-level YAML array of loader patch entries.

- id: ui-theme
  name: \"@deepseek-ai/dsh-client-ui-theme\"
  config:
    preference: system

";

const MODEL_ENTRY: &str = "\
- id: llm-pi-ai # magpie
  name: \"@deepseek-ai/dsh-llm-pi-ai\"
  config:
    providers:
      magpie:
        baseURL: http://127.0.0.1:3425/v1
";

/// A row as `dsh mcp add` writes it: one row per entry, single quotes, no marker.
fn dsh_native_row(id: &str, server: &str) -> String {
    format!(
        "\
- insert:
    - id: {id}
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: {server}
        transport: stdio
        command: npx
"
    )
}

fn remote(name: &str, url: &str) -> McpServer {
    McpServer {
        name: name.into(),
        transport: Transport::Http,
        url: url.into(),
        ..Default::default()
    }
}

fn stdio(name: &str, command: &str) -> McpServer {
    McpServer {
        name: name.into(),
        transport: Transport::Stdio,
        command: command.into(),
        ..Default::default()
    }
}

fn names(src: &str) -> Vec<String> {
    dsh_extract_servers(src)
        .into_iter()
        .map(|srv| srv.name)
        .collect()
}

#[test]
fn dsh_remove_by_name_ignores_where_the_marker_sits() {
    let prod = dsh_native_row("mcp-context7-prod", "context7-prod");
    let src = format!(
        "{HEADER}{MAGPIE_MARKER_INDENTED}{MAGPIE_MARKER_INLINE}{prod}{}{MODEL_ENTRY}",
        dsh_native_row("mcp-context7", "context7")
    );
    assert_eq!(
        names(&src),
        ["context7", "context7", "context7-prod", "context7"]
    );

    let out = dsh_remove_server(&src, "context7", ByName).unwrap();

    // Every row naming context7 is gone, in all three layouts. The row whose
    // name merely starts with `context7` and everything around them keep their bytes.
    assert_eq!(out, format!("{HEADER}{prod}{MODEL_ENTRY}"));
    // Nothing left to do reads as "unchanged", not as a rewrite.
    assert_eq!(dsh_remove_server(&out, "context7", ByName).unwrap(), out);
}

#[test]
fn dsh_withdrawal_takes_back_only_what_skillstar_wrote() {
    let others = format!(
        "{MAGPIE_MARKER_INDENTED}{MAGPIE_MARKER_INLINE}{}",
        dsh_native_row("mcp-context7", "context7")
    );
    let with_own = format!(
        "{HEADER}{others}{}{MODEL_ENTRY}",
        dsh_upsert_server(
            "",
            &remote("context7", "https://mcp.context7.com/mcp"),
            None
        )
        .unwrap()
    );

    let out = dsh_remove_server(&with_own, "context7", LedgerOwned).unwrap();

    // magpie's rows, in either layout, and the unmarked `dsh mcp add` row belong to
    // whoever wrote them: a sync takes them over by name, a withdrawal leaves them.
    assert_eq!(names(&out), ["context7", "context7", "context7"]);
    assert_eq!(out, format!("{HEADER}{others}{MODEL_ENTRY}"));
}

#[test]
fn dsh_remove_keeps_sibling_rows_and_inter_item_comments() {
    let src = "\
---
# loader patch
- insert:
    # both added by hand
    - id: mcp-a
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: alpha
        command: npx
        # alpha only
        env:
          A: !!js process.env.A_TOKEN

    # bravo sits below
    - id: mcp-b
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: bravo
        command: uvx
        env:
          B: !!js process.env.B_TOKEN
# trailing note for the next entry
- id: other
  config:
    key: value
";

    let out = dsh_remove_server(src, "alpha", ByName).unwrap();

    assert_eq!(
        out,
        "\
---
# loader patch
- insert:
    # both added by hand

    # bravo sits below
    - id: mcp-b
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: bravo
        command: uvx
        env:
          B: !!js process.env.B_TOKEN
# trailing note for the next entry
- id: other
  config:
    key: value
"
    );

    // Emptying the list takes the entry with it, and still nothing around the entry.
    let out = dsh_remove_server(&out, "bravo", ByName).unwrap();
    assert_eq!(
        out,
        "\
---
# loader patch
# trailing note for the next entry
- id: other
  config:
    key: value
"
    );
    assert!(names(&out).is_empty());
}

#[test]
fn dsh_upsert_leaves_one_row_of_the_name_whatever_wrote_the_others() {
    let bravo = dsh_native_row("mcp-bravo", "bravo");
    let prod = MAGPIE_MARKER_INLINE
        .replace("magpie-mcp-context7", "magpie-mcp-context7-prod")
        .replace("serverName: \"context7\"", "serverName: context7-prod");
    let src = format!(
        "{HEADER}{MAGPIE_MARKER_INDENTED}{bravo}{prod}{}",
        dsh_native_row("mcp-context7", "context7")
    );
    let context7 = remote("context7", "https://mcp.context7.com/mcp");

    let out = dsh_upsert_server(&src, &context7, None).unwrap();

    // Both earlier rows of the name are gone, marked or not; near-matches and other servers stay.
    assert_eq!(names(&out), ["bravo", "context7-prod", "context7"]);
    assert_eq!(out.matches("serverName: \"context7\"").count(), 1);
    assert!(out.contains("- insert: # skillstar\n    - id: skillstar-mcp-context7\n"));
    assert!(out.contains(
        "        transport: streamable-http\n        url: \"https://mcp.context7.com/mcp\"\n"
    ));
    assert!(out.contains(&bravo));
    assert!(out.contains("serverName: context7-prod\n"));
    // Syncing the same definition again does not touch the file.
    assert_eq!(dsh_upsert_server(&out, &context7, None).unwrap(), out);
}

#[test]
fn dsh_upsert_leaves_other_servers_rows_byte_for_byte() {
    let mut with_env = stdio("bravo", "npx");
    with_env
        .env
        .insert("BRAVO_TOKEN".into(), "${BRAVO_TOKEN}".into());
    with_env.args.push("-y".into());
    let src = dsh_upsert_server("", &with_env, None).unwrap();
    assert!(src.contains("          \"BRAVO_TOKEN\": !!js process.env.BRAVO_TOKEN\n"));

    let out = dsh_upsert_server(&src, &remote("alpha", "https://example.com/mcp"), None).unwrap();

    assert_eq!(names(&out), ["bravo", "alpha"]);
    assert!(
        out.starts_with(&src),
        "the untouched row keeps its bytes and its place"
    );

    // Editing a managed server replaces its own row and only its own row.
    let mut retuned = with_env.clone();
    retuned.command = "uvx".into();
    let out = dsh_upsert_server(&out, &retuned, None).unwrap();
    assert_eq!(names(&out), ["alpha", "bravo"]);
    assert_eq!(out.matches("command: \"npx\"").count(), 0);
    assert!(out.contains("        command: \"uvx\"\n"));
}

#[test]
fn dsh_upsert_keeps_the_id_and_what_it_does_not_model() {
    let src = "\
- id: ptc-runtime
  config:
    nodeExecutable: /opt/homebrew/bin/node
# kaze, added by hand
- insert:
    - id: kaze-browser
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: kaze
        transport: stdio
        command: !!js process.env.HOME + '/bin/kaze-mcp'
        # keep in sync with the agent preset
        cwd: /tmp/work
        enabled: false
        startupTimeoutMs: 30000
        reconnect:
          enabled: true
          initialDelayMs: 1000
          maxAttempts: [3, 5]
      disabled: true
      isolate: true
";
    let existing = dsh_find_row(src, "kaze").unwrap();
    let read = dsh_extract_servers(src).remove(0);
    assert_eq!(
        read.command,
        "__SKILLSTAR_JS__:process.env.HOME + '/bin/kaze-mcp'"
    );
    let mut kaze = stdio("kaze", &read.command);
    kaze.args.push("--verbose".into());

    let out = dsh_upsert_server(src, &kaze, Some(&existing)).unwrap();

    // The row is rendered anew at the end of the file: its id and everything beyond
    // the modeled fields come along, a comment that stood inside the old row does not.
    assert_eq!(
        out,
        "\
- id: ptc-runtime
  config:
    nodeExecutable: /opt/homebrew/bin/node
# kaze, added by hand
- insert: # skillstar
    - id: kaze-browser
      name: \"@deepseek-ai/dsh-mcp-client\"
      config:
        serverName: \"kaze\"
        transport: stdio
        command: !!js process.env.HOME + '/bin/kaze-mcp'
        args:
          - \"--verbose\"
        cwd: \"/tmp/work\"
        enabled: false
        startupTimeoutMs: 30000
        reconnect:
          enabled: true
          initialDelayMs: 1000
          maxAttempts:
            - 3
            - 5
      disabled: true
      isolate: true
"
    );
    assert_eq!(names(&out), ["kaze"]);

    // A server without a row yet gets an id of its own.
    let fresh = dsh_upsert_server("", &stdio("alpha", "npx"), None).unwrap();
    assert!(fresh.contains("    - id: skillstar-mcp-alpha\n"));

    // A field carrying a YAML tag cannot be carried over, so the row is left alone.
    let tagged = "- insert:\n    - id: mcp-tagged\n      name: '@deepseek-ai/dsh-mcp-client'\n      config:\n        serverName: tagged\n        cwd: !env HOME\n";
    let Some(existing) = dsh_find_row(tagged, "tagged") else {
        panic!("the tagged row should parse")
    };
    let err = dsh_upsert_server(tagged, &stdio("tagged", "npx"), Some(&existing)).unwrap_err();
    assert!(matches!(err, McpHubError::ConfigEdit { .. }));
    assert!(err.to_string().contains("YAML tag"), "{err}");
}

#[test]
fn dsh_js_expressions_round_trip() {
    let src = "\
- insert:
    - id: mcp-remote
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: remote
        transport: streamable-http
        url: https://example.com/mcp
        headers:
          Authorization: !!js `Bearer ${process.env.TOKEN}`
";
    let existing = dsh_find_row(src, "remote").unwrap();
    let read = dsh_extract_servers(src).remove(0);
    assert_eq!(
        read.headers.get("Authorization").unwrap(),
        "__SKILLSTAR_JS__:`Bearer ${process.env.TOKEN}`"
    );
    let mut server = remote("remote", &read.url);
    server.headers = read.headers.clone();

    let out = dsh_upsert_server(src, &server, Some(&existing)).unwrap();

    assert!(
        out.contains("          \"Authorization\": !!js `Bearer ${process.env.TOKEN}`\n"),
        "{out}"
    );
    assert_eq!(dsh_extract_servers(&out)[0].headers, read.headers);
}

#[test]
fn dsh_transport_round_trips_streamable_http() {
    let src = "\
- insert:
    - id: a
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: remote
        transport: streamable-http
        url: https://example.com/mcp
- insert: # skillstar
    - id: skillstar-mcp-legacy
      name: \"@deepseek-ai/dsh-mcp-client\"
      config:
        serverName: legacy
        transport: http
        url: https://legacy.example.com/mcp
";

    let servers = dsh_extract_servers(src);
    assert_eq!(
        servers
            .iter()
            .map(|srv| (srv.name.as_str(), srv.transport, srv.url.as_str()))
            .collect::<Vec<_>>(),
        [
            ("remote", Transport::Http, "https://example.com/mcp"),
            ("legacy", Transport::Http, "https://legacy.example.com/mcp"),
        ]
    );
    // Only rows of the MCP client plugin are servers, whatever else shares the list.
    assert!(
        dsh_extract_servers("- insert:\n    - id: a\n      config:\n        serverName: a\n")
            .is_empty()
    );

    let rendered =
        dsh_upsert_server("", &remote("remote", "https://example.com/mcp"), None).unwrap();
    assert!(rendered.contains("        transport: streamable-http\n"));
    assert!(!rendered.contains("transport: http"));
    assert!(
        dsh_upsert_server(
            "",
            &McpServer {
                transport: Transport::Sse,
                ..remote("events", "https://e.example.com/sse")
            },
            None
        )
        .unwrap_err()
        .to_string()
        .contains("does not support SSE")
    );
}

#[test]
fn dsh_foreign_rows_name_managed_servers_other_writers_still_register() {
    let own = dsh_upsert_server("", &stdio("alpha", "npx"), None).unwrap();
    let src = format!(
        "{MAGPIE_MARKER_INDENTED}{}{}{own}",
        dsh_native_row("mcp-kaze", "kaze"),
        dsh_native_row("mcp-bravo", "bravo")
    );
    let managed = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();

    // SkillStar's own row is not a foreign one. magpie's is, even though magpie
    // marks it as magpie's: that is exactly a row written back behind SkillStar.
    assert_eq!(
        dsh_foreign_rows(&src, &managed(&["alpha", "context7", "kaze"])),
        ["context7", "kaze"]
    );
    assert_eq!(dsh_foreign_rows(&src, &managed(&["bravo"])), ["bravo"]);
    assert!(dsh_foreign_rows(&src, &managed(&["alpha"])).is_empty());
    assert!(dsh_foreign_rows(&src, &managed(&[])).is_empty());
}

#[test]
fn dsh_edit_refuses_what_it_cannot_address_line_wise() {
    // Discovery reads it, so the user can pick it; the editor cannot take out one row of it.
    let flow =
        "- insert: [{id: a, name: '@deepseek-ai/dsh-mcp-client', config: {serverName: stuck}}]\n";
    assert_eq!(names(flow), ["stuck"]);
    let err = dsh_remove_server(flow, "stuck", ByName).unwrap_err();
    assert!(matches!(err, McpHubError::ConfigEdit { .. }));
    assert!(err.to_string().contains("one row per line"), "{err}");

    // A multi-row list written as one flow line is refused the same way.
    let flow_list = "- insert: [\n    {id: a, name: '@deepseek-ai/dsh-mcp-client', config: {serverName: stuck}},\n    {id: b, name: '@deepseek-ai/dsh-mcp-client', config: {serverName: other}}\n  ]\n";
    assert_eq!(names(flow_list), ["stuck", "other"]);
    let err = dsh_remove_server(flow_list, "stuck", ByName).unwrap_err();
    assert!(err.to_string().contains("one row per line"), "{err}");

    // A file that is not a patch sequence is never rewritten into one.
    let err = dsh_upsert_server("some_mapping:\n  key: value\n", &stdio("demo", "npx"), None)
        .unwrap_err();
    assert!(err.to_string().contains("sequence"), "{err}");
    let err = dsh_upsert_server("", &stdio("bad name", "npx"), None).unwrap_err();
    assert!(err.to_string().contains("at most 32 letters"), "{err}");
}
