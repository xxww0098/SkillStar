//! 导入与发布弹窗、GitHub 登录弹层的无头用例（Kit 的 tests/my_skills_page.rs 里
//! `my_skills_page_import_modal_host` / `my_skills_page_publish_modal_phase_ids` /
//! GitHub 登录那条，和 tests/my_skills_interactions.rs 的分享码预览段）。

use std::sync::Arc;

use nsh_core::prelude::*;

use crate::{
    pages::my_skills::{
        import_modal_state::{AuditRow, Phase, ScanView, ShareSkill, ShareView, SkillRow},
        state::MySkillsState,
    },
    shell::PageHost,
    test_support::Steps,
};

use super::{open_with_state, residual};

fn mount_phase(
    steps: &Arc<Steps<crate::pages::my_skills::MySkillsPage>>,
    app: &mut nsh_testing::Headless,
    adjust: impl FnOnce(&mut crate::pages::my_skills::MySkillsPage) + Send + 'static,
) {
    steps.step(app, move |page, cx| {
        adjust(page);
        cx.notify();
    });
}

/// 导入弹窗的壳：512 定宽的卡、头部、输入相；Esc 收层（Kit 的
/// `my_skills_page_import_modal_host`；遮罩按压在 nsh 走 chrome::modal 的同一 `on_close`）。
#[test]
fn import_modal_host_and_input() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Input);
    });
    app.wait_for("id:import-modal-card")?;
    app.wait_until(
        "the import card is 512 wide",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .layout("id:import-modal-card")
                .ok()
                .flatten()
                .is_some_and(|card| card.bounds.size.width.0 == 512.0)
        },
    )?;
    app.wait_for("id:import-modal-header")?;
    app.wait_for("id:import-input")?;
    // 检测到分享码时提示出现。
    mount_phase(&steps, &mut app, |page| {
        page.import_share_detected = true;
    });
    app.wait_for("id:import-share-detected")?;
    // 点遮罩（`modal-veil` 的角上，不碰居中的卡片）收层——Kit 的
    // import-modal-veil 在 nsh 是 chrome::modal 的公共遮罩。
    app.press_at(
        "id:modal-veil",
        nsh_core::geometry::point(nsh_core::geometry::Points(8.0), nsh_core::geometry::Points(8.0)),
    )?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None, "a veil press closes the import modal");
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Input);
    });
    app.wait_for("id:import-input")?;
    // Esc（chrome::modal 的 on_cancel）收层。
    app.press_keys(&["Escape"])?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None, "escape closes the import modal");
    Ok(())
}

/// 输入相的历史来源行：点了带着上一次的深度直接扫（Kit 输入相的 recent 段）。
#[test]
fn import_history_rows_rescan_with_the_last_depth() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Input);
        page.import_history = vec!["owner/repo".into(), "other/repo".into()];
        page.import_flow.full_depth = true;
    });
    app.wait_for("id:import-recent-repos")?;
    app.wait_for("id:import-history-0")?;
    app.press("id:import-history-1")?;
    let (url, depth) = steps.step(&mut app, |page, _cx| {
        (page.import_url.clone(), page.import_flow.full_depth)
    });
    assert_eq!(url, "other/repo");
    assert!(depth, "the history row keeps the full-depth switch");
    Ok(())
}

/// 选择相：技能行、全选、审计面板、安装条（Kit 的
/// `my_skills_page_import_select_body` 的界面段）。
#[test]
fn import_select_body_lists_skills_and_toggles() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Select);
        page.import_scan = Some(ScanView {
            cached_at: Some("2026-12-01".into()),
            skills: vec![
                SkillRow {
                    id: "alpha".into(),
                    folder_path: "alpha-path".into(),
                    installable: true,
                    already_installed: true,
                    yaml_error: Some("bad yaml".into()),
                    ..Default::default()
                },
                SkillRow {
                    id: "beta".into(),
                    folder_path: "beta-path".into(),
                    installable: true,
                    already_installed: false,
                    yaml_error: None,
                    internal: false,
                    description: String::new(),
                    frontmatter_issues: Vec::new(),
                },
            ],
            short: String::new(),
            repo_url: String::new(),
            plugin: false,
            cache_hit: false,
            preselected_skills: Vec::new(),
        });
        page.import_audits = vec![AuditRow {
            skill: "beta".into(),
            audits: vec![crate::pages::my_skills::import_modal_state::AuditEntry {
                name: "danger".into(),
                result: "critical".into(),
            }],
        }];
    });
    app.wait_for("id:import-select")?;
    app.wait_for("id:import-select-all")?;
    app.wait_for("id:import-select-list")?;
    // 上游带缓存时间：有「刷新上游」钮（「全部重装」只在全员已装时挂，
    // residual/imports.rs 的重装用例按的就是它）。
    app.wait_for("id:import-refresh-upstream")?;
    app.wait_for("id:import-skill-alpha-path")?;
    app.wait_for("id:import-issue-alpha-path")?;
    // alpha 的 yaml 问题行直接挂出来；审计面板只列选中的行：勾上 beta 才出现。
    mount_phase(&steps, &mut app, |page| {
        page.import_selected.insert("beta".into());
    });
    app.wait_for("id:import-audits")?;
    app.wait_for("id:import-audit-beta")?;
    app.wait_for("id:import-quick-pack")?;
    // 摘掉再走全选的 fresh 流：全选优先可安装的新技能（alpha 本机已有，不算）。
    mount_phase(&steps, &mut app, |page| {
        page.import_selected.clear();
    });
    app.press("id:import-select-all")?;
    let selected = steps.step(&mut app, |page, _cx| page.import_selected.clone());
    assert_eq!(selected.len(), 1, "select-all takes the fresh skills");
    assert!(selected.contains("beta"));
    app.press("id:import-select-all")?;
    let selected = steps.step(&mut app, |page, _cx| page.import_selected.clone());
    assert!(selected.is_empty(), "select-all clears when everything is picked");
    Ok(())
}

/// 分享码预览：名字、嵌入内容与私有标按成员挂出，本机已有的成员有「已安装」标，
/// 装按钮带可安装计数（Kit 的
/// `my_skills_page_import_share_preview_and_pack` 的预览段 +
/// `share_paste_opens_preview_and_marks_already_installed_members` 的视图段）。
#[test]
fn share_preview_marks_installed_members() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let state = MySkillsState {
        skills: vec![crate::pages::my_skills::filters::SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut app = open_with_state(&steps, state);
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::SharePreview);
        page.import_share = Some(ShareView {
            kind: "url".into(),
            name: "deck".into(),
            description: "desc".into(),
            icon: "pkg".into(),
            skills: vec![
                ShareSkill {
                    n: "alpha".into(),
                    u: "https://x/skill-a".into(),
                    c: None,
                    p: Some(true),
                },
                ShareSkill {
                    n: "beta".into(),
                    c: Some("example".into()),
                    ..Default::default()
                },
            ],
        });
    });
    app.wait_for("id:import-share-preview")?;
    app.wait_for("id:import-share-name")?;
    app.wait_for("id:import-share-list")?;
    app.wait_for("id:share-skill-0")?;
    // beta 带嵌入内容 → 嵌入提示；alpha p=true → 私有提示；本机已有 alpha → 已装提示。
    app.wait_for("id:import-share-embedded")?;
    app.wait_for("id:import-share-private")?;
    app.wait_for("id:import-share-existing")?;
    app.wait_for("id:import-share-back2")?;
    // 装按钮数的是可安装的成员：beta 一个（alpha 本机已有）。
    let install_label = app
        .screen()
        .accessibility(Some("id:import-share-install"))
        .map_err(|error| error.to_string())?
        .and_then(|node| node.label);
    let expected = crate::i18n::tf(
        crate::i18n::Locale::ZhCn,
        "shareCodeImport.installSkills",
        &[("count", "1")],
    );
    assert_eq!(install_label.as_deref(), Some(expected.as_str()));
    app.press("id:import-share-install")?;
    let phase = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(phase, Some(Phase::ShareInstalling), "install moves to the share phase");
    Ok(())
}

/// 装载相：进度标签、取消；跑得慢时给「停到后台」（Kit 装载相的行为）。
#[test]
fn import_loading_shows_progress_cancel_and_park() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Installing);
        page.import_progress_label = "installing beta".into();
        page.import_flow.slow = true;
    });
    app.wait_for("id:import-loading")?;
    app.wait_for("id:import-progress-label")?;
    app.wait_for("id:import-cancel")?;
    app.wait_for("id:import-park")?;
    app.press("id:import-park")?;
    let parked = steps.step(&mut app, |page, _cx| {
        (page.import_flow.parked, page.import_modal)
    });
    assert!(parked.0, "the park button keeps the job");
    Ok(())
}

/// 停到后台还在装载的导入是交给壳的桌面任务：退出 / 安装更新前壳靠它开确认卡，
/// 确认之后经 `cancel_jobs` 收掉导入（Kit 壳的 `cancellable_jobs` /
/// `cancel_and_quit`）。弹窗开着但没停到后台的不算——那时遮罩本来就挡着退出。
#[test]
fn a_parked_import_is_a_cancellable_job_for_the_shell() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Installing);
        page.import_progress_label = "installing beta".into();
        page.import_flow.slow = true;
    });
    app.wait_for("id:import-park")?;
    let in_front = steps.step(&mut app, |page, _cx| page.import_job());
    assert!(
        in_front.is_none(),
        "an import that is still in front is not a desktop job: {in_front:?}"
    );
    app.press("id:import-park")?;
    let parked = steps.step(&mut app, |page, _cx| page.import_job());
    let job = parked.ok_or_else(|| "the parked import is not a desktop job".to_string())?;
    assert!(job.cancellable, "{job:?}");
    assert_eq!(job.id, "skills-import");
    assert!(
        job.fraction.is_none(),
        "the import measures no progress: {job:?}"
    );
    // 宿主那一层：步骤里页面正被独占着，宿主的方法借不到页面，等这一轮过去再调
    //（产品里跨页订阅的同一手，`host::subscribe_shell_events`）。
    let (sender, receiver) = std::sync::mpsc::channel();
    steps.step(&mut app, move |_page, cx| {
        let cx = cx.clone();
        Owner::detached().run(|| {
            spawn(async move {
                let host = crate::pages::my_skills::host::MySkillsHost::with(cx);
                let jobs = host.jobs();
                host.cancel_jobs();
                sender.send(jobs).ok();
            })
        });
    });
    steps.until(&mut app, "cancelling closes the import", |page| {
        (!page.import_flow.parked && page.import_modal.is_none()).then_some(())
    });
    let reported = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| format!("the host never answered: {error}"))?;
    assert_eq!(reported, vec![job], "the host reports the page's job");
    Ok(())
}

/// 发布弹窗各相的壳与关键控件（Kit 的 `my_skills_page_publish_modal_phase_ids`）。
#[test]
fn publish_modal_phases_mount_their_bodies() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.publish_open = true;
        page.publish_phase = "checking".into();
    });
    app.wait_for("id:publish-modal-card")?;
    app.wait_for("id:publish-modal-close")?;
    app.wait_for("id:publish-phase-checking")?;
    mount_phase(&steps, &mut app, |page| {
        page.publish_phase = "publishing".into();
    });
    app.wait_for("id:publish-phase-publishing")?;
    mount_phase(&steps, &mut app, |page| {
        page.publish_phase = "not_installed".into();
        page.publish_install_instructions = vec![("brew".into(), "brew install gh".into())];
        page.publish_git_download_url = "https://git-scm.com/downloads".into();
    });
    app.wait_for("id:publish-phase-not-installed")?;
    app.wait_for("id:publish-install-0")?;
    // 缺 Git：下载指引 + 重新检查。
    app.wait_for("id:publish-git-download")?;
    app.wait_for("id:publish-recheck")?;
    mount_phase(&steps, &mut app, |page| {
        page.publish_phase = "not_authenticated".into();
    });
    app.wait_for("id:publish-phase-not-authenticated")?;
    app.wait_for("id:publish-sign-in")?;
    app.wait_for("id:publish-recheck")?;
    mount_phase(&steps, &mut app, |page| {
        page.publish_phase = "ready".into();
        page.publish_ready_user = "octocat".into();
        page.publish_skill_name = "alpha".into();
    });
    app.wait_for("id:publish-phase-ready")?;
    app.wait_for("id:publish-ready-user")?;
    app.wait_for("id:publish-repo-input")?;
    app.wait_for("id:publish-visibility-label")?;
    app.wait_for("id:publish-desc-input")?;
    app.wait_for("id:publish-cancel")?;
    app.wait_for("id:publish-submit")?;
    app.wait_for("id:publish-private-switch")?;
    app.press("id:publish-private-switch")?;
    let private = steps.step(&mut app, |page, _cx| page.publish_private);
    assert!(private, "the switch flips visibility");
    mount_phase(&steps, &mut app, |page| {
        page.publish_phase = "done".into();
        page.publish_done_url = "https://github.com/o/r".into();
        page.publish_source_folder = "~/x/alpha".into();
    });
    app.wait_for("id:publish-done-url")?;
    app.wait_for("id:publish-done-folder")?;
    app.wait_for("id:publish-copy-url")?;
    app.wait_for("id:publish-open-url")?;
    app.wait_for("id:publish-done-close")?;
    mount_phase(&steps, &mut app, |page| {
        page.publish_phase = "error".into();
        page.publish_error = "push failed".into();
    });
    app.wait_for("id:publish-error-msg")?;
    app.wait_for("id:publish-cancel")?;
    app.wait_for("id:publish-retry")?;
    app.press("id:publish-modal-close")?;
    let open = steps.step(&mut app, |page, _cx| page.publish_open);
    assert!(!open, "the close button dismisses the modal");
    Ok(())
}

/// 仓库名非法时输入框描红、错误文案出现（Kit 的 `invalid_repo_name...` 的视图段）。
#[test]
fn publish_repo_input_shows_errors_until_valid() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.publish_open = true;
        page.publish_phase = "ready".into();
        page.publish_skill_name = "alpha".into();
    });
    app.wait_for("id:publish-repo-input")?;
    app.type_text("id:publish_repo_input-editor", "not ok!")?;
    let (value, valid) = steps.step(&mut app, |page, _cx| {
        (
            page.publish_repo_input.clone(),
            crate::pages::my_skills::residual_actions::valid_repo_name(&page.publish_repo_input),
        )
    });
    assert_eq!(value, "not ok!");
    assert!(!valid);
    app.clear("id:publish_repo_input-editor")?;
    app.type_text("id:publish_repo_input-editor", "ok-name")?;
    let valid = steps.step(&mut app, |page, _cx| {
        crate::pages::my_skills::residual_actions::valid_repo_name(&page.publish_repo_input)
    });
    assert!(valid);
    Ok(())
}

/// GitHub 登录弹层的各相：等待相带码与三个按钮，失败相可重试，取消收层
/// （Kit 的 GitHub 登录弹层用例）。
#[test]
fn github_sign_in_phases_mount_their_bodies() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.github_sign_in_open = true;
        page.github_sign_in_phase = "waiting".into();
        page.github_sign_in_code = "ABCD-1234".into();
        page.github_sign_in_uri = "https://github.com/login/device".into();
    });
    app.wait_for("id:github-sign-in-card")?;
    app.wait_for("id:github-sign-in-code")?;
    app.wait_for("id:github-sign-in-copy")?;
    app.wait_for("id:github-sign-in-open")?;
    app.wait_for("id:github-sign-in-poll")?;
    app.wait_for("id:github-sign-in-expiry")?;
    // 复制按钮点亮「已复制」。
    app.press("id:github-sign-in-copy")?;
    let copied = steps.step(&mut app, |page, _cx| page.github_copied);
    assert!(copied);
    // 失败相：错误文案 + 重试（没有桥时重试直接回到等待相）。
    mount_phase(&steps, &mut app, |page| {
        page.github_sign_in_phase = "failed".into();
        page.github_sign_in_error = "boom".into();
    });
    app.wait_for("id:github-sign-in-error")?;
    app.press("id:github-sign-in-retry")?;
    let phase = steps.step(&mut app, |page, _cx| page.github_sign_in_phase.clone());
    assert_eq!(phase, "waiting", "retry restarts the device flow");
    app.press("id:github-sign-in-cancel")?;
    let open = steps.step(&mut app, |page, _cx| page.github_sign_in_open);
    assert!(!open, "cancel dismisses the sign-in layer");
    Ok(())
}

/// 输入相的全部控件：地址框、扫描、全深度、选文件 / 选目录、历史与最近来源
/// （Kit 的 `my_skills_page_import_input_body`；点「扫描」进装载相）。
#[test]
fn import_input_body_mounts_its_controls() -> Result<(), String> {
    use std::rc::Rc;

    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = residual::fixtures::Slots::default();
    let outside = slots.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(residual::fixtures::FakeResidual { slots: outside });
        page.residual_actions =
            Some(fake as Rc<dyn crate::pages::my_skills::residual_actions::MySkillsResidualActions>);
        page.import_modal = Some(Phase::Input);
        page.import_url = "https://github.com/o/r".into();
        page.import_share_detected = true;
        page.import_history = vec!["https://github.com/o/r".into()];
        cx.notify();
    });
    for id in [
        "import-share-detected",
        "import-url",
        "import-scan",
        "import-deep-scan-start",
        "import-pick-file",
        "import-pick-folder",
        "import-history-0",
        "import-recent-repos",
        "import-recent-scroll",
    ] {
        app.wait_for(&format!("id:{id}"))?;
    }
    app.press("id:import-scan")?;
    // 假桥同步完成：装载相一闪而过，落在选择相（装载相的壳见
    // import_loading_shows_progress_cancel_and_park）。
    let phase = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(phase, Some(Phase::Select));
    Ok(())
}

/// 装载相的取消、完成相的收尾与失败相的重试（Kit 的
/// `my_skills_page_import_loading_completed_failed`；装载的「停到后台」另有专测）。
#[test]
fn import_completed_and_failed_phases() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    // 装载相：进度 + 取消，不慢时没有「停到后台」。
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Scanning);
        page.import_progress_label = "scanning repo".into();
    });
    app.wait_for("id:import-loading")?;
    app.wait_for("id:import-cancel")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:import-park"), Ok(0));
    app.press("id:import-cancel")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None);
    // 完成相：结果读数 + 收尾；没有分组的总结块。
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Completed);
        page.import_installed_count = 2;
    });
    app.wait_for("id:import-completed")?;
    app.wait_for("id:import-result")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:import-summary"), Ok(0));
    app.wait_for("id:import-done")?;
    app.press("id:import-done")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None);
    // 失败相：标题 + 信息 + 重试回输入相。
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Failed);
        page.import_error = Some("boom".into());
    });
    app.wait_for("id:import-failed")?;
    app.wait_for("id:import-failed-title")?;
    app.wait_for("id:import-failed-message")?;
    app.press("id:import-retry")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, Some(Phase::Input));
    Ok(())
}

/// 分享码报错相与 Quick Pack 相的壳（Kit 的
/// `my_skills_page_import_share_preview_and_pack` 的报错与建组分节）。
#[test]
fn import_share_error_and_pack_body() -> Result<(), String> {
    use std::rc::Rc;

    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = residual::fixtures::Slots::default();
    let outside = slots.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(residual::fixtures::FakeResidual { slots: outside });
        page.residual_actions =
            Some(fake as Rc<dyn crate::pages::my_skills::residual_actions::MySkillsResidualActions>);
        page.import_modal = Some(Phase::SharePreview);
        page.import_error = Some("bad share".into());
        cx.notify();
    });
    app.wait_for("id:import-share-error")?;
    app.wait_for("id:import-share-error-message")?;
    app.press("id:import-share-back")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, Some(Phase::Input));
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Pack);
        page.import_pack_name = "my pack".into();
    });
    app.wait_for("id:import-pack")?;
    app.wait_for("id:import-pack-name")?;
    app.press("id:import-pack-create")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None, "a successful pack create closes the modal");
    Ok(())
}

/// 输入框里贴进分享码：检测条出现、直接落到分享码预览，返回输入相时清空预览
/// （Kit 的 `share_paste_opens_preview_and_marks_already_installed_members` 的粘贴段）。
#[test]
fn pasting_a_share_code_opens_the_preview_and_back_returns() -> Result<(), String> {
    use ss_skills::share_install::{ShareCodeKind, ShareCodePayload, ShareCodeSkill, encode_share_code};

    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Input);
    });
    app.wait_for("id:import-url")?;
    let share = encode_share_code(
        ShareCodeKind::Deck,
        &ShareCodePayload {
            n: "sample".into(),
            d: "".into(),
            i: "".into(),
            s: vec![ShareCodeSkill {
                n: "SKILL-1".into(),
                u: "https://github.com/demo/cards".into(),
                c: None,
                p: None,
            }],
        },
    );
    // 粘贴是一次 onChange（type_text 的逐键会串中途就触发检测），照真机的粘贴走。
    app.paste(
        "id:import_url-editor",
        &nsh_core::PasteEvent::new(format!("sample {share}")),
    )?;
    app.wait_for("id:import-share-preview")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.import_share.clone().map(|share| share.kind),
            page.import_modal,
        )
    });
    assert_eq!(state.0.as_deref(), Some("deck"), "the paste decodes as a deck");
    assert_eq!(state.1, Some(Phase::SharePreview));
    // 返回输入相：预览清掉、检测条还亮着（地址没动）。
    app.press("id:import-share-back2")?;
    let state = steps.step(&mut app, |page, _cx| {
        (page.import_modal, page.import_share.is_some())
    });
    assert_eq!(state.0, Some(Phase::Input));
    assert!(!state.1, "the preview clears on the way back");
    app.wait_for("id:import-share-detected")?;
    Ok(())
}

/// 装分享码的装载相不给取消与「停到后台」；完成相带总结的滚动区，18 条跳过的技能
/// 在里面滚、收尾按钮不动（Kit 的 `share_install_does_not_offer_git_cancel_and_long_results_scroll`）。
#[test]
fn share_install_offers_no_cancel_and_the_summary_scrolls() -> Result<(), String> {
    use crate::pages::my_skills::import_modal_state::{ShareOutcome, ShareSkipped};

    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::ShareInstalling);
        page.import_progress_label = "installing sample".into();
    });
    app.wait_for("id:import-loading")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:import-cancel"), Ok(0), "no cancel mid-share");
    assert_eq!(screen.count("id:import-park"), Ok(0), "no park mid-share");
    // 完成相：总结块带 220 高的滚动区，滚列表不动收尾按钮。
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Completed);
        page.import_flow.summary = Some(ShareOutcome {
            requested: 18,
            skipped: (0..18)
                .map(|index| ShareSkipped {
                    name: format!("skill-{index}"),
                    reason: "repo_missing".into(),
                })
                .collect(),
            ..Default::default()
        });
    });
    app.wait_for("id:import-summary")?;
    app.wait_for("id:import-skipped-0")?;
    let done = crate::test_support::geom::rect(&app, "id:import-done");
    let top = crate::test_support::geom::rect(&app, "id:import-skipped-0").y;
    app.wheel(
        "id:import-summary-scroll",
        nsh_core::geometry::point(
            nsh_core::geometry::Points(0.0),
            nsh_core::geometry::Points(800.0),
        ),
    )?;
    app.wait_until(
        "the skipped list scrolled",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .layout("id:import-skipped-0")
                .ok()
                .flatten()
                .is_some_and(|row| row.bounds.origin.y.0 < top)
        },
    )?;
    let done_after = crate::test_support::geom::rect(&app, "id:import-done");
    assert_eq!(done, done_after, "the done button stays put");
    app.press("id:import-done")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None, "done closes the modal");
    Ok(())
}

/// 勾上一个带审计结果的技能：审计面板从列表上面进来，列表还是原来那个节点，滚到的位置
/// 还在（屏上的行只让面板推下去一个身位）。
#[test]
fn the_audit_panel_keeps_the_skill_list_where_it_was_scrolled() -> Result<(), String> {
    use crate::test_support::geom::{near, rect, visible};

    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Select);
        page.import_scan = Some(ScanView {
            skills: (0..30)
                .map(|index| SkillRow {
                    id: format!("s{index:02}"),
                    folder_path: format!("p{index:02}"),
                    installable: true,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        page.import_audits = vec![AuditRow {
            skill: "s05".into(),
            audits: vec![crate::pages::my_skills::import_modal_state::AuditEntry {
                name: "danger".into(),
                result: "critical".into(),
            }],
        }];
    });
    app.wait_for("id:import-select-list")?;
    // 滚到中间（不在底上：贴底的滚动区在视口变矮时跟着底走，量不出「位置没动」）。
    app.wheel(
        "id:import-select-list",
        nsh_core::geometry::point(nsh_core::geometry::Points(0.0), nsh_core::geometry::Points(200.0)),
    )?;
    app.wait(std::time::Duration::from_millis(64))?;
    let list = app.screen().id("id:import-select-list")?;
    let watched = (0..30)
        .map(|index| format!("import-skill-p{index:02}"))
        .find(|id| visible(&app, &format!("id:{id}")))
        .ok_or("none of the rows is on screen")?;
    let list_at = rect(&app, "id:import-select-list").y;
    let row_at = rect(&app, &watched).y;
    mount_phase(&steps, &mut app, |page| {
        page.import_selected.insert("s05".into());
    });
    app.wait_for("id:import-audits")?;
    assert_eq!(
        app.screen().id("id:import-select-list")?,
        list,
        "the audit panel remade the skill list"
    );
    let moved = rect(&app, &watched).y - rect(&app, "id:import-select-list").y;
    assert!(
        near(moved, row_at - list_at),
        "{watched} sits {moved} pt into the list, was {}",
        row_at - list_at
    );
    mount_phase(&steps, &mut app, |page| {
        page.import_selected.clear();
    });
    app.wait_for_gone(
        "id:import-audits",
        std::time::Duration::from_secs(5),
    )?;
    assert_eq!(
        app.screen().id("id:import-select-list")?,
        list,
        "clearing the selection remade the skill list"
    );
    assert!(
        near(rect(&app, &watched).y, row_at) && near(rect(&app, "id:import-select-list").y, list_at),
        "{watched} did not come back"
    );
    Ok(())
}

/// 预览开着的时候本机技能库变了（后台刷新回来、别的会话装了东西）：「本机已有」提示从列表
/// 上面进来、再收走，列表还是原来那个节点，滚到的位置还在。
#[test]
fn the_existing_hint_keeps_the_share_list_where_it_was_scrolled() -> Result<(), String> {
    use crate::pages::my_skills::filters::SkillRecord;
    use crate::test_support::geom::{near, rect, visible};

    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::SharePreview);
        page.import_share = Some(ShareView {
            kind: "url".into(),
            name: "deck".into(),
            skills: (0..20)
                .map(|index| ShareSkill {
                    n: format!("s{index:02}"),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
    });
    app.wait_for("id:share-skill-0")?;
    // 滚到中间（不在底上：贴底的滚动区在视口变矮时跟着底走，量不出「位置没动」）。
    app.wheel(
        "id:import-share-list",
        nsh_core::geometry::point(
            nsh_core::geometry::Points(0.0),
            nsh_core::geometry::Points(150.0),
        ),
    )?;
    app.wait(std::time::Duration::from_millis(64))?;
    let list = app.screen().id("id:import-share-list")?;
    let watched = (0..20)
        .map(|index| format!("share-skill-{index}"))
        .find(|id| visible(&app, &format!("id:{id}")))
        .ok_or("none of the rows is on screen")?;
    let row_at = rect(&app, &watched).y - rect(&app, "id:import-share-list").y;
    mount_phase(&steps, &mut app, |page| {
        page.state.skills.push(SkillRecord {
            name: "s03".into(),
            ..Default::default()
        });
    });
    app.wait_for("id:import-share-existing")?;
    assert_eq!(
        app.screen().id("id:import-share-list")?,
        list,
        "the existing hint remade the share list"
    );
    assert!(
        near(
            rect(&app, &watched).y - rect(&app, "id:import-share-list").y,
            row_at
        ),
        "{watched} moved inside the list"
    );
    mount_phase(&steps, &mut app, |page| {
        page.state.skills.clear();
    });
    app.wait_for_gone(
        "id:import-share-existing",
        std::time::Duration::from_secs(5),
    )?;
    assert_eq!(
        app.screen().id("id:import-share-list")?,
        list,
        "clearing the hint remade the share list"
    );
    assert!(
        near(
            rect(&app, &watched).y - rect(&app, "id:import-share-list").y,
            row_at
        ),
        "{watched} moved inside the list"
    );
    Ok(())
}

/// 审计面板只列选中的技能、High 优先排前、最多四行（Kit 的
/// `import_audit_panel_limits_rows_and_prioritizes_selected_warnings`）。
#[test]
fn the_audit_panel_lists_only_selected_and_prioritizes_warnings() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Select);
        page.import_selected = ["a", "b", "c", "d", "z"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        page.import_audits = ["a", "b", "c", "d", "z", "ignored"]
            .into_iter()
            .map(|id| AuditRow {
                skill: id.into(),
                audits: vec![crate::pages::my_skills::import_modal_state::AuditEntry {
                    name: "review".into(),
                    result: if id == "z" || id == "ignored" {
                        "High".into()
                    } else {
                        "ok".into()
                    },
                }],
            })
            .collect();
    });
    app.wait_for("id:import-audit-count")?;
    let z = crate::test_support::geom::rect(&app, "id:import-audit-z");
    let a = crate::test_support::geom::rect(&app, "id:import-audit-a");
    assert!(
        z.y < a.y,
        "the warned skill sorts first: {z:?} before {a:?}"
    );
    let screen = app.screen();
    assert_eq!(screen.count("id:import-audit-ignored"), Ok(0), "unselected rows stay out");
    assert_eq!(screen.count("id:import-audit-d"), Ok(0), "only four rows mount");
    // 清空选择：面板整个收掉。
    mount_phase(&steps, &mut app, |page| {
        page.import_selected.clear();
    });
    let screen = app.screen();
    assert_eq!(screen.count("id:import-audits"), Ok(0), "no selection, no panel");
    Ok(())
}

/// 停到后台的导入：任务卡挂在工作区角落，「打开」回到装载相（地址还在），
/// 再停到后台、从任务卡取消收掉（Kit 的
/// `parked_import_reopens_the_same_phase_and_cancel_stops_it`）。
#[test]
fn parked_import_reopens_the_same_phase_and_cancel_stops_it() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    // 装载相在跑（地址是扫之前输的那串）：跑得慢，「停到后台」出现
    // （无头里直接给慢位，不等真实 SLOW_MS）。
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Scanning);
        page.import_progress_label = "scanning sample/pack".into();
        page.import_url = "sample/pack".into();
        page.import_flow.slow = true;
    });
    app.wait_for("id:import-park")?;
    app.press("id:import-park")?;
    app.wait_for("id:import-job")?;
    // 停到后台：弹窗层不画了（`import_modal_host` 的 parked 分支），活记在页面里。
    let screen = app.screen();
    assert_eq!(screen.count("id:import-modal-card"), Ok(0), "the parked import leaves the modal layer");
    let parked = steps.step(&mut app, |page, _cx| {
        (page.import_flow.parked, page.import_modal.is_some())
    });
    assert!(parked.0 && parked.1, "the job stays parked on the page");
    // 任务卡的「打开」回到装载相：进度条与地址都在。
    app.press("id:import-job-open")?;
    app.wait_for("id:import-progress-label")?;
    let url = steps.step(&mut app, |page, _cx| page.import_url.clone());
    assert_eq!(url, "sample/pack", "the parked job keeps its input");
    // 再停到后台，从任务卡取消：层与任务卡都收掉。
    app.press("id:import-park")?;
    app.wait_for("id:import-job")?;
    app.press("id:import-job-cancel")?;
    let modal = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(modal, None);
    let screen = app.screen();
    assert_eq!(screen.count("id:import-job"), Ok(0), "the job card leaves");
    Ok(())
}

/// 窗口最小的时候（960×600）导入弹窗的选择相也收得住：列表让位，「导入」「深度扫描」留在卡里
/// （Kit 的卡写 `max_h(relative(0.94))`，正文和列表按 GPUI 默认的 `flex-shrink: 1` 让位；nsh
/// 默认不让——2026-12-22 无头里量到「导入」落在卡底之外、被窗口下沿切掉）。
#[test]
fn the_import_select_list_yields_so_its_buttons_stay_in_a_minimum_window() -> Result<(), String> {
    use crate::test_support::geom::rect;

    let steps = Arc::new(Steps::new("step"));
    let mut app = super::open_with_state_in(
        &steps,
        MySkillsState::default(),
        nsh_engine::Size::new(nsh_core::Points(960.0), nsh_core::Points(600.0)),
    );
    mount_phase(&steps, &mut app, |page| {
        page.import_modal = Some(Phase::Select);
        page.import_scan = Some(ScanView {
            skills: (0..30)
                .map(|index| SkillRow {
                    id: format!("s{index:02}"),
                    folder_path: format!("p{index:02}"),
                    installable: true,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
    });
    app.wait_for("id:import-select-list")?;
    app.wait_for("id:import-install")?;
    let (card, list, install, deep) = (
        rect(&app, "id:import-modal-card"),
        rect(&app, "id:import-select-list"),
        rect(&app, "id:import-install"),
        rect(&app, "id:import-deep-scan"),
    );
    assert!((card.h - 564.0).abs() < 0.5, "the card is capped at 94% of the window: {card:?}");
    assert!(
        list.h < 380.0 - 30.0 && list.bottom() <= install.y,
        "the list gives up its room above the actions: {list:?}, install {install:?}"
    );
    assert!(
        install.bottom() <= card.bottom() && deep.bottom() <= card.bottom() && install.bottom() <= 600.0,
        "the actions must stay inside the card and on screen: card {card:?}, install {install:?}, deep {deep:?}"
    );
    Ok(())
}
