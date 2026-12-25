//! 导入链与来源面板：扫描选择安装、深扫失败与重装全部、分享 / Quick Pack /
//! 收编 / 导入包直达桥，来源的收藏与按仓重装（Kit 的余项接线用例）。

use std::sync::Arc;

use crate::{
    pages::my_skills::{
        filters::{SkillRecord, SkillType},
        import_modal_state::{Phase, ShareOutcome, ShareSkill, ShareView},
        residual_actions::FavoriteToggleOutcome,
        state::MySkillsState,
    },
    test_support::Steps,
};

use super::super::open_with_state;
use super::fixtures::*;

/// 扫描 → 选择（全选默认可装技能）→ 安装直达桥，日志按序（Kit 的
/// `my_skills_import_scan_select_install_wiring`）。
#[test]
fn import_scan_select_install_wiring() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    set_slot(&slots.scan, Ok(scan_view()));
    set_slot(&slots.install, Ok(vec!["s1".into(), "s2".into()]));
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.import_modal = Some(Phase::Input);
        page.import_url = "o/repo".into();
        cx.notify();
    });
    app.press("id:import-scan")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.import_modal,
            page.import_selected.len(),
            page.import_error.clone(),
        )
    });
    assert_eq!(state.0, Some(Phase::Select));
    assert_eq!(state.1, 2);
    assert_eq!(state.2, None);
    assert_eq!(lines(&slots.log), ["scan:o/repo:false".to_string()]);
    app.press("id:import-install")?;
    let state = steps.step(&mut app, |page, _cx| {
        (page.import_modal, page.import_installed_count)
    });
    assert_eq!(state.0, Some(Phase::Completed));
    assert_eq!(state.1, 2);
    assert_eq!(
        lines(&slots.log),
        [
            "scan:o/repo:false".to_string(),
            "install:https://github.com/o/repo:s1,s2".to_string(),
        ]
    );
    Ok(())
}

/// 深扫失败落 Failed 相并把 network 前缀译成网络文案；全装过的选择相给
/// 「重装全部」一键勾回（Kit 的 `my_skills_import_deep_scan_failure_and_reinstall_all`）。
#[test]
fn deep_scan_failure_and_reinstall_all() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    set_slot(&slots.scan, Err("network: timeout".into()));
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.import_modal = Some(Phase::Input);
        page.import_url = "o/repo".into();
        cx.notify();
    });
    app.press("id:import-deep-scan-start")?;
    let state = steps.step(&mut app, |page, _cx| {
        (page.import_modal, page.import_error.clone())
    });
    assert_eq!(state.0, Some(Phase::Failed));
    assert!(
        state.1.as_deref().is_some_and(|error| error.contains("网络")),
        "{state:?}"
    );
    assert_eq!(lines(&slots.log), ["scan:o/repo:true".to_string()]);

    let mut scan = scan_view();
    for item in &mut scan.skills {
        item.already_installed = true;
    }
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, move |page, cx| {
        page.import_modal = Some(Phase::Select);
        page.import_scan = Some(scan);
        page.import_selected.clear();
        cx.notify();
    });
    app.press("id:import-reinstall-all")?;
    let selected = steps.step(&mut app, |page, _cx| page.import_selected.len());
    assert_eq!(selected, 2);
    Ok(())
}

/// 分享码安装、Quick Pack、收编目录与导入 .ags 都直达桥（Kit 的
/// `my_skills_import_share_pack_adopt_bundle_wiring`）。
#[test]
fn share_pack_adopt_and_bundle_wiring() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    set_slot(
        &slots.share,
        Ok(ShareOutcome {
            requested: 1,
            installed: vec!["skill-a".into()],
            ..Default::default()
        }),
    );
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.import_modal = Some(Phase::SharePreview);
        page.import_share = Some(ShareView {
            kind: "url".into(),
            name: "deck".into(),
            description: "desc".into(),
            icon: "pkg".into(),
            skills: vec![ShareSkill {
                n: "skill-a".into(),
                u: "https://x/skill-a".into(),
                c: None,
                p: None,
            }],
        });
        cx.notify();
    });
    app.press("id:import-share-install")?;
    let state = steps.step(&mut app, |page, _cx| {
        (page.import_modal, page.import_installed_count)
    });
    assert_eq!(state.0, Some(Phase::Completed));
    assert_eq!(state.1, 1);
    assert_eq!(lines(&slots.log), ["share:deck".to_string()]);

    steps.step(&mut app, |page, cx| {
        page.import_modal = Some(Phase::Pack);
        page.import_pack_name = "pack-a".into();
        page.import_pack_members = vec!["s1".into(), "s2".into()];
        cx.notify();
    });
    app.press("id:import-pack-create")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None);
    assert_eq!(lines(&slots.log).last(), Some(&"pack:pack-a:s1,s2".to_string()));

    steps.step(&mut app, |page, cx| {
        page.run_import_adopt_folder("/tmp/adopt", cx)
    });
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, Some(Phase::Completed));
    steps.step(&mut app, |page, cx| page.run_import_bundle("/tmp/x.ags", cx));
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, Some(Phase::Completed));
    assert_eq!(lines(&slots.log).last(), Some(&"bundle:/tmp/x.ags".to_string()));
    Ok(())
}

/// 来源面板的收藏与按仓重装直达桥（Kit 的 `my_skills_origin_repo_actions_wiring`）。
#[test]
fn origin_repo_favorite_and_reinstall_wiring() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let state = MySkillsState {
        loading: false,
        skills: vec![SkillRecord {
            name: "alpha".into(),
            source: Some("owner/repo".into()),
            skill_type: SkillType::Hub,
            git_url: "https://github.com/owner/repo.git".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut app = open_with_state(&steps, state);
    let slots = Slots::default();
    set_slot(
        &slots.favorite,
        Ok(FavoriteToggleOutcome {
            favorites: vec!["owner/repo".into()],
            locked: false,
            stored: true,
        }),
    );
    set_slot(&slots.reinstall, Ok(1));
    install_residual(&steps, &mut app, slots.clone());
    app.press("id:my-skills-origin-trigger")?;
    app.wait_for("id:origin-repo-favorite-owner/repo")?;
    app.press("id:origin-repo-favorite-owner/repo")?;
    let favorites = steps.step(&mut app, |page, _cx| {
        page.state.favorite_repos.contains("owner/repo")
    });
    assert!(favorites);
    assert_eq!(lines(&slots.log), ["favorite:owner/repo".to_string()]);
    app.press("id:origin-repo-reinstall-owner/repo")?;
    assert_eq!(
        lines(&slots.log).last(),
        Some(&"reinstall:https://github.com/owner/repo.git".to_string())
    );
    let reinstalling = steps.step(&mut app, |page, _cx| page.state.reinstalling_repo.clone());
    assert_eq!(reinstalling, None);
    Ok(())
}
