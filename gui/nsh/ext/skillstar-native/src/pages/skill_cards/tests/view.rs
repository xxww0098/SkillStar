//! 画出来的东西：激活前后的看板、检索、详情抽屉、卡面菜单、每种弹窗的打开 / 校验 /
//! 提交 / 关闭。

use super::{GONE, count, deck_links, opened, page};
use crate::test_support::geom::{near, rect};

/// 激活前看板是空的（不是骨架）；激活一次就读快照，两张卡、计数胶囊和顶栏都出来。
#[test]
fn the_board_stays_blank_until_activation_then_shows_the_deck_cards() -> Result<(), String> {
    let (steps, mut app, _bridge) = page();
    app.wait_for("id:decks-content")?;
    app.wait_for("id:deck-search-editor")?;
    app.wait_for("id:deck-import-btn")?;
    app.wait_for("id:deck-new-btn")?;
    app.wait_for("id:deck-view-switcher")?;
    assert_eq!(count(&app, "id:deck-card-alpha"), 0, "nothing before activation");
    assert_eq!(count(&app, "id:deck-skeleton"), 0, "an inactive page shows no skeleton");

    steps.step(&mut app, |page, cx| page.set_active(true, cx));
    steps.until(&mut app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });
    app.wait_for("id:deck-card-alpha")?;
    app.wait_for("id:deck-card-beta")?;
    app.wait_for("id:deck-count-filter")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state().matching_decks().count(), 2);
    });
    assert_eq!(
        count(&app, "id:deck-detail-drawer"),
        0,
        "no drawer until a deck is selected"
    );
    Ok(())
}

/// 检索词筛掉全部卡组时看板说「没有匹配的」；清空按钮把看板找回来。
#[test]
fn the_search_filters_the_board_and_the_clear_button_brings_it_back() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    app.type_text("id:deck-search-editor", "alpha")?;
    steps.until(&mut app, "only alpha matches", |page| {
        (page.state().matching_decks().count() == 1).then_some(())
    });
    app.wait_for("id:deck-card-alpha")?;
    assert_eq!(count(&app, "id:deck-card-beta"), 0);

    app.type_text("id:deck-search-editor", "zzz")?;
    app.wait_for("id:deck-no-match")?;
    app.wait_for_gone("id:deck-card-alpha", GONE)?;
    assert_eq!(count(&app, "id:deck-card-beta"), 0);

    app.wait_for("id:deck-search-clear")?;
    app.press("id:deck-search-clear")?;
    app.wait_for("id:deck-card-alpha")?;
    app.wait_for("id:deck-card-beta")?;
    assert_eq!(count(&app, "id:deck-no-match"), 0);
    Ok(())
}

/// 点一张卡开详情抽屉：标题、成员、agent 行和操作都在；关掉抽屉抽屉整个收掉。
#[test]
fn opening_a_deck_shows_the_drawer_and_closing_it_clears_the_selection() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    app.press("id:deck-card-alpha")?;
    app.wait_for("id:deck-detail-drawer")?;
    app.wait_for("id:deck-detail-scroll")?;
    app.wait_for("id:deck-member-demo")?;
    app.wait_for("id:deck-drawer-agent-alpha-codex")?;
    app.wait_for("id:deck-drawer-toggle-alpha-codex")?;
    app.wait_for("id:deck-drawer-link-all")?;
    app.wait_for("id:deck-drawer-edit")?;
    app.wait_for("id:deck-drawer-share")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state().selected_deck().map(|deck| deck.name.as_str()),
            Some("Alpha")
        );
    });

    app.press("id:close-deck-detail-drawer")?;
    app.wait_for_gone("id:deck-detail-drawer", GONE)?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.state().selected_deck().is_none());
    });
    Ok(())
}

/// 抽屉页脚的「分享」给选中的那一个卡组开分享面板（Kit 的
/// `skill_cards_page_opens_create_import_and_share_dialogs` 的后半：卡面的分享按钮之外，
/// 抽屉里这一个也要真的开得出来）。
#[test]
fn the_drawer_share_button_opens_the_share_sheet_for_the_selected_deck() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    app.press("id:deck-card-alpha")?;
    app.wait_for("id:deck-drawer-share")?;
    app.press("id:deck-drawer-share")?;
    app.wait_for("id:share-card")?;
    steps.until(&mut app, "the share code arrived", |page| {
        page.share_state().code_text().is_some().then_some(())
    });
    assert!(app.screen().shows("nsh://share/demo-deck#Alpha"));
    Ok(())
}

/// 卡面的「更多操作」菜单：复制直接做，完成后补读快照；删除先确认、取消不动、放行才删
/// 卡上的「更多」菜单开在按钮下方 10，抽屉里的往上开、离按钮 6：Kit 的 `chrome::menu_at`
/// 对着 34 高的控件写死 38 / 34，按钮 28 高（`chrome::menu_gap`）。
#[test]
fn the_deck_menu_keeps_kit_s_distance_from_its_button() -> Result<(), String> {
    let (_steps, mut app, _bridge) = opened()?;
    app.press("id:deck-more-alpha")?;
    app.wait_for("id:deck-menu-duplicate-alpha")?;
    let (more, menu) = (rect(&app, "id:deck-more-alpha"), rect(&app, "id:deck-menu-alpha"));
    assert!(
        near(menu.y - more.bottom(), 10.0),
        "the card's menu does not open 10 below its button: {more:?} {menu:?}"
    );
    app.press("id:deck-more-alpha")?;
    app.wait_for_gone("id:deck-menu-alpha", GONE)?;
    app.press("id:deck-card-alpha")?;
    app.wait_for("id:deck-drawer-more")?;
    app.press("id:deck-drawer-more")?;
    app.wait_for("id:deck-menu-delete-alpha")?;
    let (more, menu) = (rect(&app, "id:deck-drawer-more"), rect(&app, "id:deck-menu-alpha"));
    assert!(
        near(more.y - menu.bottom(), 6.0),
        "the drawer's menu does not open 6 above its button: {more:?} {menu:?}"
    );
    Ok(())
}

/// （卡跟着消失）。
#[test]
fn the_deck_menu_duplicates_and_delete_confirms() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let duplicates_probe = bridge.duplicates.clone();
    let deletes_probe = bridge.deletes.clone();
    drop(bridge);

    // 复制：菜单里直接做，完成后补读快照。
    app.press("id:deck-more-alpha")?;
    app.wait_for("id:deck-menu-duplicate-alpha")?;
    app.press("id:deck-menu-duplicate-alpha")?;
    app.wait_for_gone("id:deck-menu-alpha", GONE)?;
    steps.until(&mut app, "the duplicate settles", |page| {
        (page.state().row_busy.is_none()).then_some(())
    });
    steps.step(&mut app, move |_page, _cx| {
        assert_eq!(
            duplicates_probe.lock().expect("the fake duplicates lock").as_slice(),
            &["alpha".to_string()][..]
        );
    });

    // 删除要先确认：取消什么也不动。
    app.press("id:deck-more-alpha")?;
    app.wait_for("id:deck-menu-delete-alpha")?;
    app.press("id:deck-menu-delete-alpha")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-cancel")?;
    app.wait_for_gone("id:confirm", GONE)?;
    steps.step(&mut app, {
        let deletes_probe = deletes_probe.clone();
        move |_page, _cx| {
            assert!(deletes_probe.lock().expect("the fake deletes lock").is_empty());
        }
    });

    // 放行：「确定」里起的任务归页面（[`Cx::in_page`]）：桥收到这一笔，卡消失。
    app.press("id:deck-more-alpha")?;
    app.wait_for("id:deck-menu-delete-alpha")?;
    app.press("id:deck-menu-delete-alpha")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    app.wait_for_gone("id:confirm", GONE)?;
    app.wait_for_gone("id:deck-card-alpha", GONE)?;
    app.wait_for("id:deck-card-beta")?;
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(
            deletes_probe.lock().expect("the fake deletes lock").as_slice(),
            &["alpha".to_string()][..]
        );
        assert!(
            page.state().decks.iter().all(|deck| deck.id != "alpha"),
            "the reloaded snapshot no longer carries the deck"
        );
    });
    Ok(())
}

/// 新建卡组：没名字 / 没成员不能创建；重名报错；填了名字选了成员才提交，提交成功收
/// 弹窗，载荷带着 trim 过的名字和成员（重名口径 `taken` 在夹具里对每个测试都在）。
#[test]
fn the_create_group_dialog_validates_then_submits() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let commits = bridge.commits.clone();

    app.press("id:deck-new-btn")?;
    app.wait_for("id:pack-dialog")?;
    steps.until(&mut app, "the fresh dialog has its candidates", |page| {
        page
            .create_group
            .as_ref()
            .is_some_and(|state| state.all.len() == 2)
            .then_some(())
    });
    app.wait_for("id:pack-row-demo")?;
    app.wait_for("id:pack-row-extra")?;
    // 没名字（或没成员）不能创建。
    steps.step(&mut app, |page, _cx| {
        let state = page.create_group.as_ref().expect("the editor is open");
        assert!(!state.create_enabled(), "an empty draft cannot be created");
    });

    // 重名：报错条出来，创建按钮仍是死的。
    app.type_text("id:pack-name-editor", "taken")?;
    app.wait_for("id:pack-duplicate")?;
    steps.step(&mut app, |page, _cx| {
        let state = page.create_group.as_ref().expect("the editor is open");
        assert!(state.duplicate());
        assert!(!state.create_enabled());
    });

    // 取消收弹窗，重开是干净的一份。
    app.press("id:pack-cancel")?;
    app.wait_for_gone("id:pack-dialog", GONE)?;
    app.press("id:deck-new-btn")?;
    app.wait_for("id:pack-dialog")?;
    steps.until(&mut app, "the reopened editor has its candidates", |page| {
        page
            .create_group
            .as_ref()
            .is_some_and(|state| state.all.len() == 2)
            .then_some(())
    });

    // 填名字、选成员：创建解锁；提交成功收弹窗，载荷 trim 过、成员是选中的那个。
    app.type_text("id:pack-name-editor", "  Gamma  ")?;
    app.press("id:pack-row-demo")?;
    steps.step(&mut app, |page, _cx| {
        let state = page.create_group.as_ref().expect("the editor is open");
        assert_eq!(state.members, ["demo".to_string()]);
        assert!(state.create_enabled(), "a named draft with a member can be created");
    });
    app.press("id:pack-create")?;
    app.wait_for_gone("id:pack-dialog", GONE)?;
    steps.step(&mut app, move |_page, _cx| {
        let commits = commits.lock().expect("the fake commits lock");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].name, "Gamma");
        assert_eq!(commits[0].members, ["demo".to_string()]);
    });
    Ok(())
}

/// 分享码：卡面的分享按钮开出面板，码在卡上；点码复制（状态记上）；导出把路径落到
/// 卡上，「在文件夹里显示」走桥。
#[test]
fn the_share_sheet_shows_the_code_and_exports() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    app.press("id:deck-share-alpha")?;
    app.wait_for("id:share-card")?;
    steps.until(&mut app, "the share code arrived", |page| {
        page.share_state().code_text().is_some().then_some(())
    });
    assert!(app.screen().shows("nsh://share/demo-deck#Alpha"));

    app.press("id:share-code")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.share_copied(), "tapping the code copies it");
    });

    app.press("id:share-export")?;
    steps.until(&mut app, "the export path landed", |page| {
        page.share_state().export_path.is_some().then_some(())
    });
    app.wait_for("id:share-export-path")?;
    assert!(app.screen().shows("/tmp/demo-deck.agd#Alpha"));
    app.press("id:share-open-folder")?;

    app.press("id:share-close")?;
    app.wait_for_gone("id:share-card", GONE)?;
    Ok(())
}

/// 导入弹窗：分享码安装完成进完成相位（已安装列表在），「完成」收弹窗；装坏的分享码
/// 把错误留在卡上，重试回输入相位（值保留）。两次提交都走输入框的 Enter。
#[test]
fn the_import_dialog_installs_and_reports_failures() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let installs = bridge.installs.clone();
    let import_error = bridge.import_error.clone();

    app.press("id:deck-import-btn")?;
    app.wait_for("id:deck-import-card")?;
    app.type_text("id:deck-import-editor", "nsh://share/alpha")?;
    // 值非空之后主按钮解锁；提交走输入框的 Enter（on_submit 同一条 submit_import 路）。
    steps.step(&mut app, |page, _cx| {
        let state = page.imports.visible.as_ref().expect("the dialog is open");
        assert!(!state.submit_disabled());
        assert_eq!(state.value, "nsh://share/alpha");
    });
    app.press_keys(&["enter"])?;
    app.wait_for("id:deck-import-completed")?;
    assert!(app.screen().shows("demo"), "the installed skill is listed");
    steps.step(&mut app, move |_page, _cx| {
        assert_eq!(
            installs.lock().expect("the fake installs lock").as_slice(),
            &["alpha".to_string()][..]
        );
    });
    app.press("id:deck-import-done")?;
    app.wait_for_gone("id:deck-import-card", GONE)?;

    // 装坏的一笔：错误留在卡上，重试回输入相位、值保留。
    steps.step(&mut app, move |_page, _cx| {
        *import_error.lock().expect("the fake errors lock") = Some("install failed".into());
    });
    app.press("id:deck-import-btn")?;
    app.wait_for("id:deck-import-card")?;
    app.type_text("id:deck-import-editor", "nsh://share/beta")?;
    app.press_keys(&["enter"])?;
    app.wait_for("id:deck-import-error")?;
    assert!(app.screen().shows("install failed"));
    app.press("id:deck-import-retry")?;
    steps.step(&mut app, |page, _cx| {
        let state = page
            .imports
            .visible
            .as_ref()
            .expect("the dialog stays open");
        assert_eq!(
            state.phase,
            crate::pages::skill_cards::deck_import_state::DeckImportPhase::Input
        );
        assert_eq!(state.value, "nsh://share/beta");
    });
    Ok(())
}

/// 详情抽屉里的 agent 开关：乐观翻、回包成功后留下（假桥把写落进快照，补读看得见）。
#[test]
fn the_drawer_agent_toggle_flips_and_sticks() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    app.press("id:deck-card-alpha")?;
    app.wait_for("id:deck-drawer-toggle-alpha-codex")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            deck_links(page, "alpha"),
            ["codex".to_string()],
            "alpha starts linked to codex"
        );
    });

    app.press("id:deck-drawer-toggle-alpha-codex")?;
    steps.until(&mut app, "the drawer toggle settled", |page| {
        page.state().link_pending.is_empty().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(
            deck_links(page, "alpha").is_empty(),
            "the successful toggle leaves the agent unlinked"
        );
    });
    Ok(())
}
