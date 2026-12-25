//! 弹窗与菜单里的交互：添加弹窗的四个页签、两池导入、重登路径。
//! （对账基线：Kit 的 accounts_add_dialog / accounts_batch_import。）

use super::super::{
    fake_bridge::{local_login, sub2api_export},
    types::{OAuthModeOption, PoolSource},
};

use super::{fixture, wait_for_call, GONE};

/// 添加弹窗：四个页签齐全，取消收窗（Kit 的 add_dialog_opens_tabs_and_closes）。
#[test]
fn add_dialog_opens_tabs_and_closes() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.wait_for("id:acct-add-title")?;
    // 页签 id 照 Kit：OAuth / token / 本机 / 批量（token 一枚不带 tab 前缀）。
    for tab in ["acct-tab-oauth", "acct-add-token", "acct-tab-local", "acct-tab-batch"] {
        app.wait_for(&format!("id:{tab}"))?;
    }
    app.press("id:acct-add-close")?;
    app.wait_for_gone("id:acct-add-card", GONE)?;
    Ok(())
}

/// agent 带自定义 OAuth 模式：模式条出现、选中模式连同 idc 字段进 start options
/// （Kit 的 add_dialog_oauth_mode_fields / oauth_sends_selected_oauth_mode_options）。
#[test]
fn oauth_mode_selection_goes_into_start_options() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state.agents[0].oauth_modes = Some(vec![
            OAuthModeOption {
                id: "chatgpt".to_string(),
                label: "ChatGPT".to_string(),
                option_key: Some("provider".to_string()),
                fields: None,
            },
            OAuthModeOption {
                id: "idc".to_string(),
                label: "IDC".to_string(),
                option_key: Some("mode".to_string()),
                fields: Some(vec![
                    "idcRegion".to_string(),
                    "idcStartUrl".to_string(),
                ]),
            },
        ]);
    });
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.wait_for("id:acct-oauth-modes")?;
    app.press("id:acct-oauth-mode-idc")?;
    app.wait_for("id:acct-idc-region")?;
    app.wait_for("id:acct-idc-start-url")?;
    app.type_text("id:idc_region-editor", "us-west-2")?;
    app.press("id:acct-add-oauth")?;
    app.wait_for("id:acct-add-waiting")?;
    wait_for_call(&bridge, "start_login:codex");
    let options = bridge
        .start_options()
        .unwrap_or_else(|| panic!("start_login recorded its options"));
    // 「mode」键走 leg；idc 字段照填。
    assert_eq!(options.leg.as_deref(), Some("idc"), "{options:?}");
    assert_eq!(options.idc_region.as_deref(), Some("us-west-2"), "{options:?}");
    Ok(())
}

/// 空的 API key 不发给桥，别的错误提示照常显示
/// （Kit 的 empty_api_key_uses_the_provider_hint_and_preserves_other_errors）。
#[test]
fn empty_api_key_stays_unsent() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-token")?;
    app.press("id:acct-add-token-submit")?;
    // 弹窗还开着，桥没收到调用。
    assert!(app.screen().layout("id:acct-add-card")?.is_some());
    let calls = bridge.calls();
    assert!(
        !calls.iter().any(|heard| heard.starts_with("add_from_token")),
        "an empty payload still went out: {calls:?}"
    );
    // 别的错误照常显示（provider 提示没有吃掉它）。
    steps.step(&mut app, |page, _cx| {
        page.add.error = Some("some other error".to_string());
    });
    app.wait_for("id:acct-add-error")?;
    Ok(())
}

/// batch 页签：扫出来的池、勾选行、只导选中的（Kit 的
/// the_fourth_tab_lists_the_pool_and_imports_what_is_checked；页签打开不自动扫描，
/// 先按「扫描」——与 Kit 同款）。
#[test]
fn batch_tab_lists_two_pools_and_imports_checked() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    fixture::both_pools(&bridge);
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-tab-batch")?;
    // 两个池块都挂出来，各自扫描。
    app.wait_for("id:acct-pool-block-cli-proxy-api")?;
    app.wait_for("id:acct-pool-block-sub2api")?;
    app.press("id:acct-pool-scan")?;
    app.wait_for("id:acct-pool-row-cli-proxy-api-0")?;
    // 跳过的一条也数进 summary。
    let summary = app
        .screen()
        .accessibility(Some("id:acct-pool-summary-cli-proxy-api"))?
        .map(|node| node.name)
        .unwrap_or_default();
    assert!(!summary.is_empty(), "the pool summary is labeled");
    // 扫出来的行默认已勾（「已导入」的那条不勾）：挑掉第一条、勾上第二条，导入只发勾着的两行。
    app.press("id:acct-pool-row-cli-proxy-api-0")?;
    app.press("id:acct-pool-row-cli-proxy-api-1")?;
    app.press("id:acct-pool-import")?;
    wait_for_call(&bridge, "import:cli-proxy-api:");
    app.wait_for_gone("id:acct-add-card", GONE)?;
    let calls = bridge.calls();
    let imports = calls.iter().filter(|heard| heard.starts_with("import:")).count();
    assert_eq!(imports, 2, "only the checked rows import: {calls:?}");
    assert!(
        !calls.iter().any(|heard| heard.contains(":codex-a")),
        "the unchecked row still went out: {calls:?}"
    );
    Ok(())
}

/// sub2api 池：粘 JSON 进多行框，扫出来的行默认全选、按序导入
/// （Kit 的 sub2api_reads_pasted_json_in_the_multiline_box_and_imports_in_order）。
#[test]
fn sub2api_reads_pasted_json_and_imports_in_order() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    bridge.set_scans(vec![(PoolSource::Sub2Api, sub2api_export())]);
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-tab-batch")?;
    app.wait_for("id:acct-pool-block-sub2api")?;
    // 多行框：粘一段导出 JSON 再点「读取」。
    app.type_text("id:pool-export-editor", "[{\"key\":\"ops\"}]")?;
    app.press("id:acct-pool-read")?;
    app.wait_for("id:acct-pool-row-sub2api-0")?;
    app.wait_for("id:acct-pool-row-sub2api-1")?;
    app.press("id:acct-pool-import")?;
    app.wait_for_gone("id:acct-add-card", GONE)?;
    wait_for_call(&bridge, "import:sub2api:");
    Ok(())
}

/// 扫描失败：弹窗开着，错误写在各自的池块底下（Kit 的
/// a_failed_scan_keeps_the_dialog_open_and_says_why_under_its_own_pool）。
#[test]
fn a_failed_scan_keeps_the_dialog_open_and_says_why() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-tab-batch")?;
    // 两个池都没给扫描结果 → 点扫描后各自报错，弹窗不关。
    app.press("id:acct-pool-scan")?;
    app.press("id:acct-pool-read")?;
    // 两个池都没给扫描结果 → 各自报错，弹窗不关。
    app.wait_for("id:acct-pool-error-cli-proxy-api")?;
    app.wait_for("id:acct-pool-error-sub2api")?;
    assert!(app.screen().layout("id:acct-add-card")?.is_some());
    Ok(())
}

/// 换目录：清单与其勾选一起清掉（Kit 的 typing_another_directory_drops_the_list）。
#[test]
fn typing_another_directory_drops_the_list_and_its_picks() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    fixture::both_pools(&bridge);
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-tab-batch")?;
    app.press("id:acct-pool-scan")?;
    app.wait_for("id:acct-pool-row-cli-proxy-api-0")?;
    app.press("id:acct-pool-row-cli-proxy-api-0")?;
    // 改目录：清单收走。
    app.type_text("id:pool-dir-editor", "/tmp/other")?;
    steps.until(&mut app, "the pool list drops", |page| {
        page.add.batch.cli_proxy_api.scan.is_none().then_some(())
    });
    assert!(
        app.screen()
            .layout("id:acct-pool-row-cli-proxy-api-0")?
            .is_none(),
        "the stale list stayed on screen"
    );
    Ok(())
}

/// 导入失败：弹窗收掉，错误挂横幅（Kit 的
/// a_failed_import_closes_the_dialog_and_raises_the_banner）。
#[test]
fn a_failed_import_closes_the_dialog_and_raises_the_banner() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    fixture::both_pools(&bridge);
    bridge.set_imports(vec![("codex-a".to_string(), Err("import refused".to_string()))]);
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-tab-batch")?;
    app.press("id:acct-pool-scan")?;
    app.wait_for("id:acct-pool-row-cli-proxy-api-0")?;
    // 默认勾着的两条直接导（第一条会失败）。
    app.press("id:acct-pool-import")?;
    app.wait_for_gone("id:acct-add-card", GONE)?;
    steps.until(&mut app, "the banner rises", |page| {
        page.state.banner.is_some().then_some(())
    });
    app.wait_for("id:acct-banner")?;
    Ok(())
}

/// 回调报错后换语言：错误行重画，登录不重来
/// （Kit 的 callback_error_changes_language_without_restarting_login）。
#[test]
fn callback_error_changes_language_without_restarting_login() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    bridge.set_start_login(Ok(local_login()));
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-oauth")?;
    app.wait_for("id:acct-add-waiting")?;
    steps.step(&mut app, |page, _cx| {
        page.add.error = Some("bad paste".to_string());
    });
    app.wait_for("id:acct-add-error")?;
    let generation = super::read(&steps, &mut app, |page| page.add.generation);
    // 换语言：错误行重画，登录还是同一次。
    steps.step(&mut app, |page, _cx| {
        page.locale = crate::i18n::Locale::En;
    });
    let same_login = super::read(&steps, &mut app, |page| {
        (page.add.generation, page.add.login.is_some())
    });
    assert_eq!(same_login.0, generation, "the login restarted");
    assert!(same_login.1, "the login dropped");
    Ok(())
}

/// agent 不支持 OAuth：入口态给引导与本地 / token 两条路，各把弹窗带到对应页签
/// （Kit 的 add_dialog 的 no-oauth 入口：`acct-use-local` / `acct-use-token` 是
/// `select_add_step`，切页签后由页签自己的提交钮开导）。
#[test]
fn oauth_entry_falls_back_to_local_or_token() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state.agents[0].supports_oauth = Some(false);
    });
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.wait_for("id:acct-no-oauth")?;
    app.wait_for("id:acct-use-local")?;
    app.wait_for("id:acct-use-token")?;
    // 本地那条路：切到本地页签，提交后开导。
    app.press("id:acct-use-local")?;
    app.wait_for("id:acct-add-local")?;
    app.press("id:acct-add-local")?;
    app.wait_for_gone("id:acct-add-card", GONE)?;
    wait_for_call(&bridge, "add_from_local:codex");
    // token 那条路：切到 token 页签，输入框在。
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-use-token")?;
    app.wait_for("id:acct-add-token-input")?;
    Ok(())
}

/// 核验失败的回包来的那一条错误提示插在步骤面板前面：面板里的输入框不能被重建——接着
/// 打的字还得都落进框里。nsh 把无键的新元素配给「下一个同类旧兄弟」，直接做兄弟的话
/// 错误条一出现，面板就被顶到别的节点上整块重来（见 [`crate::page::Cx::transient`]）。
#[test]
fn an_error_strip_keeps_the_token_editor_alive() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-token")?;
    app.wait_for("id:token-editor")?;
    app.type_text("id:token-editor", "sk-abcdefghij")?;
    let editor = app.screen().id("id:token-editor")?;
    steps.step(&mut app, |page, cx| {
        page.add.error = Some("some other error".to_string());
        cx.notify();
    });
    app.wait_for("id:acct-add-error")?;
    assert_eq!(
        app.screen().id("id:token-editor")?,
        editor,
        "the error strip remade the token editor"
    );
    app.type_text("id:token-editor", "klmnopqrstuvwx")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.add.token, "sk-abcdefghijklmnopqrstuvwx");
    });
    Ok(())
}
