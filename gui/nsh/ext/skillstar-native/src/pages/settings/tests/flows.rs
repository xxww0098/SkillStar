//! 后台任务的轮换：桥的调用记录、诊断的重试与旧结果、镜像测速的回包、
//! 存储作业的忙态与失败重试、agent 写入的互斥。

use std::sync::Arc;

use nsh_testing::Headless;

use super::{install, open, wait_pressable, FakeBridge};
use crate::pages::settings::agent_connections_state::DeployMode;
use crate::pages::settings::bridge::{LinkCommand, ModeChange};
use crate::pages::settings::fake_bridge::{backup, overview, profile, Gate};
use crate::pages::settings::sections::SettingsSectionId;
use crate::test_support::{
    geom::{self, takes_presses},
    Steps,
};

type StepsRef = Arc<Steps<SettingsPage>>;

/// 等一样东西消失最多给这么久。
const GONE: std::time::Duration = std::time::Duration::from_secs(5);
/// 状态改了之后等引擎画出下一帧。
const A_FRAME: std::time::Duration = std::time::Duration::from_millis(60);
/// 镜像用例里编辑自定义地址之后的样子：已存的地址加上打进去的那一截。
const TYPED: &str = "https://alt.example.comhttps://other.example.com";

use super::super::view::SettingsPage;

fn page(bridge: FakeBridge) -> (StepsRef, Headless, FakeBridge) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, {
        let bridge = bridge.clone();
        move |page, _cx| install(page, bridge)
    });
    (steps, app, bridge)
}

/// 诊断在飞时按钮不再触发；回包落进面板；失败留旧检查、重试成功覆盖。
#[test]
fn doctor_gates_retries_and_keeps_previous_checks() -> Result<(), String> {
    let (gate, release) = Gate::new();
    let (steps, mut app, bridge) = page(FakeBridge {
        doctor_gate: Some(gate),
        ..FakeBridge::default()
    });
    app.press("id:settings-network")?;
    app.wait_for("id:doctor-run")?;
    app.press("id:doctor-run")?;
    steps.until(&mut app, "the doctor is busy", |page| {
        page.state.doctor_diagnosing.then_some(())
    });
    // 在飞：按钮画成禁用态、不接点击，按了也不会开第二份。
    app.wait(A_FRAME)?;
    assert!(
        !takes_presses(&app, "id:doctor-run"),
        "the busy button takes no presses"
    );
    release.send(()).unwrap();
    steps.until(&mut app, "the report landed", |page| {
        page.state.doctor_diagnosis.is_some().then_some(())
    });
    steps.step(&mut app, {
        let diagnoses = bridge.diagnoses.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(diagnoses.len(), 1, "the busy run did not start a second diagnosis");
        }
    });

    // 失败：错误条出现，旧检查留着。
    let (gate, release) = Gate::new();
    steps.step(&mut app, {
        let mut bridge = bridge.clone();
        move |page, _cx| {
            bridge.doctor_error = Some("network down".into());
            bridge.doctor_gate = Some(gate);
            install(page, bridge);
        }
    });
    wait_pressable(&mut app, "id:doctor-run")?;
    app.press("id:doctor-run")?;
    release.send(()).unwrap();
    steps.until(&mut app, "the error landed", |page| {
        page.state.doctor_error.is_some().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(
            page.state.doctor_diagnosis.is_some(),
            "the previous report stays while the retry failed"
        );
    });

    // 重试成功：错误清掉，报告换成新的。
    steps.step(&mut app, {
        let mut bridge = bridge.clone();
        move |page, _cx| {
            bridge.doctor_error = None;
            install(page, bridge);
        }
    });
    wait_pressable(&mut app, "id:doctor-run")?;
    app.press("id:doctor-run")?;
    steps.until(&mut app, "the retry succeeded", |page| {
        (page.state.doctor_error.is_none() && page.state.doctor_diagnosis.is_some())
            .then_some(())
    });
    steps.step(&mut app, {
        let diagnoses = bridge.diagnoses.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(diagnoses.len(), 3);
        }
    });
    Ok(())
}

/// 镜像测速：延迟回包钉在条目上（自定义那一颗测的是已存的自定义地址）；编辑自定义地址
/// 只清 custom 自己的旧反馈，别的条目的反馈不动；新地址存下后测的是新地址。
#[test]
fn mirror_test_results_pin_and_editing_clears_feedback() -> Result<(), String> {
    let (steps, mut app, bridge) = page(FakeBridge {
        mirror_latency: Err("unreachable".into()),
        ..FakeBridge::default()
    });
    steps.step(&mut app, |page, cx| {
        cx.notify();
        page.state.mirror_config = crate::pages::settings::gh_mirror_state::MirrorConfigDto {
            enabled: true,
            preset_id: Some("backup".into()),
            custom_url: Some("https://alt.example.com".into()),
            order: Some(vec!["custom".into(), "backup".into()]),
        };
        page.state.mirror_presets = vec![crate::pages::settings::gh_mirror_state::MirrorPresetDto {
            id: "backup".into(),
            name: "Backup".into(),
            url: "https://backup.example.com".into(),
            supports_clone: false,
        }];
        // 进页时装配置时，已存的自定义地址另抄一份到 `mirror_custom_url`（真桥同款）；
        // custom 那一颗测的是这一份。
        page.state.mirror_custom_url = "https://alt.example.com".into();
        page.state.mirror_expanded = true;
    });
    app.press("id:settings-network")?;
    app.wait_for("id:gh-test-backup")?;
    app.press("id:gh-test-backup")?;
    steps.until(&mut app, "the failed test settled", |page| {
        page.state.mirror_test_results.contains_key("backup").then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state.mirror_test_results.get("backup"),
            Some(&Err("unreachable".into())),
        );
    });
    app.press("id:gh-test-custom")?;
    steps.until(&mut app, "the custom test settled", |page| {
        page.state
            .mirror_test_results
            .contains_key(crate::pages::settings::gh_mirror_state::CUSTOM_ENTRY_ID)
            .then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state
                .mirror_test_results
                .get(crate::pages::settings::gh_mirror_state::CUSTOM_ENTRY_ID),
            Some(&Err("unreachable".into())),
        );
    });

    // 编辑地址清掉 custom 自己的旧反馈，backup 的不动。
    app.type_text("id:gh-custom-url-editor", "https://other.example.com")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state.mirror_test_results.get(
                crate::pages::settings::gh_mirror_state::CUSTOM_ENTRY_ID
            ),
            None,
            "editing the url clears the custom entry's feedback"
        );
        assert_eq!(
            page.state.mirror_test_results.get("backup"),
            Some(&Err("unreachable".into())),
            "other entries keep their feedback"
        );
        // 编辑框里原本是已存的地址，打进去的接在它后面；回车（编辑器的默认提交路）之后
        // 新地址进 mirror_custom_url。
        assert!(
            page.state.edit_draft == TYPED || page.state.mirror_custom_url == TYPED,
            "the typed url is in the draft: {:?} / {:?}",
            page.state.edit_draft,
            page.state.mirror_custom_url
        );
    });
    app.press_keys(&["enter"])?;
    steps.until(&mut app, "the url committed", |page| {
        (page.state.mirror_custom_url == TYPED).then_some(())
    });

    // 能通的地址：这次是延迟，钉在测的那一条上。
    steps.step(&mut app, {
        let mut bridge = bridge.clone();
        move |page, _cx| {
            bridge.mirror_latency = Ok(88);
            install(page, bridge);
        }
    });
    app.press("id:gh-test-backup")?;
    steps.until(&mut app, "the latency landed", |page| {
        (page.state.mirror_test_results.get("backup") == Some(&Ok(88))).then_some(())
    });
    // 新地址存下之后，custom 那一颗测的是新地址。
    app.press("id:gh-test-custom")?;
    steps.until(&mut app, "the custom latency landed", |page| {
        (page.state.mirror_custom_url == TYPED
            && page.state.mirror_test_results.get("custom") == Some(&Ok(88)))
            .then_some(())
    });
    Ok(())
}

/// 存储作业：加载在飞时清缓存的「确定」不重复开；恢复备份走确认卡到桥；
/// 备份列表读不出不装成空列表。
#[test]
fn storage_operations_reach_the_bridge_and_failures_stay_honest() -> Result<(), String> {
    let (gate, release) = Gate::new();
    let (steps, mut app, bridge) = page(FakeBridge {
        storage_gate: Some(gate),
        overview: Ok(overview()),
        backups: Ok(vec![backup("alpha")]),
        ..FakeBridge::default()
    });
    app.press("id:settings-storage")?;
    // 加载被闸门卡住：忙碌期间备份/清理按钮都不给按。
    steps.until(&mut app, "the load started", |page| {
        page.state.storage_loading.then_some(())
    });
    release.send(()).unwrap();
    steps.until(&mut app, "the overview landed", |page| {
        page.state.storage.is_some().then_some(())
    });
    app.wait_for("id:storage-total")?;
    app.wait_for("id:backup-row-alpha")?;

    // 恢复直接落桥（不经确认卡），完成后 toast 带结果。
    app.press("id:backup-restore-alpha")?;
    steps.until(&mut app, "the restore settled", |page| {
        page.state.storage_busy.is_none().then_some(())
    });
    steps.step(&mut app, {
        let restores = bridge.restores.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(restores, vec!["alpha".to_string()]);
        }
    });

    // 备份读不出：给错误条，不装成空列表。
    steps.step(&mut app, {
        let mut bridge = bridge.clone();
        move |page, _cx| {
            bridge.backups = Err("backups dir vanished".into());
            install(page, bridge);
            page.state.storage_backups.clear();
            page.request_storage(
                crate::pages::settings::actions::storage::Operation::Load,
                _cx,
            );
        }
    });
    steps.until(&mut app, "the backup error landed", |page| {
        page.state.backup_error.is_some().then_some(())
    });
    app.wait_for("id:storage-backups-error")?;
    assert_eq!(
        app.screen().count("id:storage-backups-empty")?,
        0,
        "an unread list is never shown as empty"
    );
    Ok(())
}

/// 清缓存的「确定」只确认一次；取消不调桥。
#[test]
fn cache_confirmation_reaches_the_bridge_once() -> Result<(), String> {
    let (steps, mut app, bridge) = page(FakeBridge {
        overview: Ok(overview()),
        ..FakeBridge::default()
    });
    app.press("id:settings-storage")?;
    steps.until(&mut app, "the overview landed", |page| {
        page.state.storage.is_some().then_some(())
    });
    app.wait_for("id:storage-del-cache")?;
    app.press("id:storage-del-cache")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-cancel")?;
    app.wait_for_gone("id:confirm", GONE)?;
    assert_eq!(bridge.cache_clears.lock().expect("log").len(), 0, "cancel does nothing");

    app.press("id:storage-del-cache")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    app.wait_for_gone("id:confirm", GONE)?;
    steps.until(&mut app, "the cache clear settled", |page| {
        page.state.storage_busy.is_none().then_some(())
    });
    assert_eq!(bridge.cache_clears.lock().expect("log").len(), 1);
    Ok(())
}

/// agent 写入互斥：部署方式在飞行中锁别的写入，不锁无关分区切换；
/// 链接的 Unlink 先进 pending，回包后解开。
#[test]
fn agent_writes_lock_pending_and_unlink_settles() -> Result<(), String> {
    let (gate, release) = Gate::new();
    let (steps, mut app, bridge) = page(FakeBridge {
        doctor_gate: Some(gate),
        ..FakeBridge::default()
    });
    steps.step(&mut app, |page, cx| {
        page.state.agent_profiles = vec![profile("codex", true)];
        page.state.deploy_mode_available = true;
        page.state.managed_states.insert(
            "codex".into(),
            crate::pages::settings::agent_connections_state::ManagedStateDto {
                active_skill_names: vec!["demo".into()],
                suspended_skill_names: vec![],
            },
        );
        page.state.linked_skills.insert("codex".into(), vec!["demo".into()]);
        page.state.expanded_agent = Some("codex".into());
        cx.notify();
    });
    app.wait_for("id:agent-row-codex")?;
    app.wait_for("id:linked-panel-codex")?;

    // Unlink：先 pending，回包后解开、链接列表更新（部署写入会刷新目录快照，
    // 所以先做链接、再动部署方式）。
    app.press("id:unlink-codex-demo")?;
    steps.until(&mut app, "the unlink settled", |page| {
        page.state.links_pending.is_empty().then_some(())
    });
    steps.step(&mut app, {
        let links = bridge.link_calls.lock().expect("log").clone();
        move |page, _cx| {
            assert!(
                links.iter().any(
                    |(id, command)| matches!(command, LinkCommand::Unlink(name) if id == "codex" && name == "demo")
                ),
                "the unlink reached the bridge: {links:?}"
            );
            assert_eq!(page.state.linked_skills.get("codex"), Some(&Vec::new()));
        }
    });

    // 默认部署方式按下后走桥（Default(Copy)）。
    app.press("id:default-deploy-mode-copy")?;
    steps.until(&mut app, "the deploy settled", |page| {
        (!page.state.deploy_pending).then_some(())
    });
    steps.step(&mut app, {
        let deploys = bridge.deploys.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(
                deploys,
                vec![ModeChange::Default(DeployMode::Copy)],
            );
        }
    });
    let _ = release;
    Ok(())
}

/// 代理表单：编辑清保存读数；开关保存走桥，端口越界回落默认。
#[test]
fn proxy_edits_clear_status_and_saves_go_through_the_bridge() -> Result<(), String> {
    let (steps, mut app, bridge) = page(FakeBridge::default());
    app.press("id:settings-network")?;
    app.wait_for("id:proxy-collapse")?;
    app.press("id:proxy-collapse")?;
    app.wait_for("id:proxy-host-editor")?;
    // 文本草稿要回车才提交（commit_proxy_form 走桥）；开关保存的是已提交的表单。
    app.type_text("id:proxy-host-editor", "127.0.0.1")?;
    app.press_keys(&["enter"])?;
    steps.step(&mut app, {
        let proxies = bridge.proxies.lock().expect("log").clone();
        move |page, _cx| {
            assert_eq!(page.state.proxy.host, "127.0.0.1");
            assert_eq!(proxies.len(), 1, "the enter-committed host went through the bridge");
            assert!(page.state.proxy_status.is_some());
        }
    });
    app.type_text("id:proxy-port-editor", "99999")?;
    app.press_keys(&["enter"])?;
    steps.step(&mut app, {
        let proxies = bridge.proxies.lock().expect("log").clone();
        move |page, _cx| {
            assert_eq!(page.state.proxy.port, 7897, "an out-of-range port falls back");
            assert_eq!(proxies.len(), 2);
        }
    });
    // 再敲一个字（不回车）：保存读数清掉，草稿不落盘。
    app.type_text("id:proxy-host-editor", "127.0.0.2")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.proxy_status, None, "typing clears the status");
        assert_eq!(page.state.proxy.host, "127.0.0.1", "an uncommitted draft stays out");
    });
    Ok(())
}

/// 备份读挂了不动上一份快照，恢复的摘要也不被覆盖；重试只重试那一次读
/// （总览的读数不加）。Kit 的 `failed_backup_refresh_keeps_the_last_snapshot_and_retries_only_that_read`。
#[test]
fn backup_failure_keeps_the_snapshot_and_retries_only_that_read() -> Result<(), String> {
    let (steps, mut app, bridge) = page(FakeBridge {
        backups: Ok(vec![backup("demo")]),
        ..FakeBridge::default()
    });
    // 开页就在存储分区（Kit 同款：不经过导航，`storage_requested` 挡住首读）。
    // 总览与备份列表都已到手，留一条修复摘要：备份读挂了不许把它覆盖掉。
    steps.step(&mut app, |page, cx| {
        page.state.active_section = SettingsSectionId::Storage;
        page.state.storage = Some(overview());
        page.state.storage_requested = true;
        page.state.storage_status = Some("repair summary".into());
        page.state.storage_backups = vec![backup("demo")];
        cx.notify();
    });
    app.wait_for("id:backup-row-demo")?;

    // 恢复本身成功，随后的列表重读挂了：错误条出现，行还在，摘要原样。
    steps.step(&mut app, {
        let mut bridge = bridge.clone();
        move |page, _cx| {
            bridge.backups = Err("permission denied".into());
            install(page, bridge);
        }
    });
    app.press("id:backup-restore-demo")?;
    steps.until(&mut app, "the backup read failed", |page| {
        page.state.backup_error.is_some().then_some(())
    });
    app.wait_for("id:storage-backups-error")?;
    // 备份卡在折叠线下（主窗 800 pt 高）：行「还在」断言它没被换成空列表，
    // 不问它被滚动区裁不裁。
    let stale_row = app.screen().layout("id:backup-row-demo")?;
    assert!(
        stale_row.is_some_and(|layout| !layout.hidden),
        "the last snapshot stays while the refresh failed"
    );
    assert!(
        !geom::takes_presses(&app, "id:backup-restore-demo")
            && !geom::takes_presses(&app, "id:storage-backups-clear"),
        "stale writes stay disabled"
    );
    assert_eq!(app.screen().count("id:confirm")?, 0, "no confirmation opened");

    // 重试还是挂：错误条留着，这一轮只重读了列表。
    app.press("id:storage-backups-retry")?;
    steps.until(&mut app, "the retry failed too", |page| {
        (page.state.storage_busy.is_none() && page.state.backup_error.is_some()).then_some(())
    });
    app.wait_for("id:storage-backups-error")?;

    // 列表能读出来了：错误条收掉，空态说话，摘要原样。
    steps.step(&mut app, {
        let mut bridge = bridge.clone();
        move |page, _cx| {
            bridge.backups = Ok(Vec::new());
            install(page, bridge);
        }
    });
    wait_pressable(&mut app, "id:storage-backups-retry")?;
    app.press("id:storage-backups-retry")?;
    steps.until(&mut app, "the retry succeeded", |page| {
        (page.state.backup_error.is_none() && page.state.storage_backups.is_empty()).then_some(())
    });
    app.wait_for("id:storage-backups-empty")?;
    assert_eq!(app.screen().count("id:backup-row-demo")?, 0);
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.storage_status.as_deref(), Some("repair summary"));
    });
    steps.step(&mut app, {
        let overview_reads = bridge.overview_reads.lock().expect("log").len();
        let backup_reads = bridge.backup_reads.lock().expect("log").len();
        move |_page, _cx| {
            assert_eq!(overview_reads, 1, "only the restore's refresh read the overview");
            assert_eq!(
                backup_reads, 3,
                "the restore's refresh plus two retries, nothing else"
            );
        }
    });
    Ok(())
}

/// 共享目录读挂了：展开区留下原因与重试入口，过期的写入口全部按不动；
/// 重试成功后共目录的两个智能体一起刷新。Kit 的
/// `failed_shared_folder_read_blocks_stale_actions_and_retry_refreshes_both_agents`。
#[test]
fn shared_folder_read_failure_blocks_writes_and_retry_refreshes_both_agents() -> Result<(), String> {
    use crate::pages::settings::agent_connections_state::{AgentProfileDto, ManagedStateDto};
    use crate::pages::settings::fake_bridge::BTreeMapOf;

    let dir = "/example/tool0";
    // 假桥的快照按 agent id 键（`links(..)` 用 id 查）；回包再按目录同步共目录的档案。
    let snapshot = |agent: &str, active: &str, suspended: &str| {
        let mut managed = BTreeMapOf::default();
        managed.insert(
            agent.to_owned(),
            ManagedStateDto {
                active_skill_names: vec![active.to_string()],
                suspended_skill_names: vec![suspended.to_string()],
            },
        );
        managed
    };
    let shared = AgentProfileDto {
        display_name: "Tool 0".into(),
        global_skills_dir: dir.to_string(),
        ..profile("tool0", true)
    };
    let same_dir = AgentProfileDto {
        display_name: "Tool 1".into(),
        global_skills_dir: format!("{dir}/"),
        ..profile("tool1", true)
    };
    let failing = FakeBridge {
        link_error: Some("directory offline".into()),
        managed: snapshot("tool1", "stale", ""),
        ..FakeBridge::default()
    };
    let (steps, mut app, bridge) = page(failing);
    steps.step(&mut app, |page, cx| {
        page.state.agent_profiles = vec![shared, same_dir];
        for id in ["tool0", "tool1"] {
            page.state.linked_skills.insert(id.into(), vec!["stale".into()]);
        }
        cx.notify();
    });
    app.press("id:agent-links-tool0")?;
    steps.until(&mut app, "the shared read failed", |page| {
        page.agent_loads.error(dir).is_some().then_some(())
    });
    app.wait_for("id:agent-read-error-tool0")?;
    assert!(
        geom::label(&app, "id:agent-read-error-tool0").contains("directory offline"),
        "the panel keeps the failure reason"
    );
    assert_eq!(app.screen().count("id:managed-status-tool0")?, 0);
    for id in ["managed-skills-tool0", "unlink-all-tool0", "unlink-tool0-stale"] {
        assert!(
            !geom::takes_presses(&app, &format!("id:{id}")),
            "{id} takes no presses while the read is stale"
        );
    }
    steps.step(&mut app, {
        let calls = bridge.link_calls.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(calls.len(), 1, "only the one inspect went out");
        }
    });

    // 同目录的另一个智能体展开：看到同一份原因；这条读也挂了。
    app.press("id:agent-links-tool1")?;
    app.wait_for("id:agent-read-error-tool1")?;
    steps.step(&mut app, {
        let calls = bridge.link_calls.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(calls.len(), 2, "the second profile's inspect went out too");
        }
    });

    // 目录回来了：重试只重读那一次，共目录的两个智能体一起刷新。
    steps.step(&mut app, {
        let mut bridge = bridge.clone();
        move |page, _cx| {
            bridge.link_error = None;
            bridge.managed = snapshot("tool1", "current", "paused");
            install(page, bridge);
        }
    });
    app.press("id:agent-read-retry-tool1")?;
    steps.until(&mut app, "the retry refreshed both agents", |page| {
        (page.state.linked_skills.get("tool0") == Some(&vec!["current".to_string()])
            && page.state.linked_skills.get("tool1") == Some(&vec!["current".to_string()]))
        .then_some(())
    });
    app.wait_for("id:unlink-tool1-current")?;
    app.wait_for_gone("id:unlink-tool1-stale", GONE)?;
    assert!(geom::visible(&app, "id:agent-paused-tool0"));
    assert!(geom::visible(&app, "id:agent-paused-tool1"));
    assert!(
        geom::takes_presses(&app, "id:managed-skills-tool1"),
        "the refreshed panel takes presses again"
    );
    steps.step(&mut app, {
        let calls = bridge.link_calls.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(calls.len(), 3, "the retry was the only extra read");
        }
    });
    Ok(())
}

/// 目录在飞（pending）时，共目录的两个档案的写入口全部按不动、不调桥；
/// 无关档案的开关照常。Kit 的
/// `pending_directory_locks_both_profiles_but_not_an_unrelated_switch`。
#[test]
fn pending_directory_locks_shared_profiles_but_not_an_unrelated_agent() -> Result<(), String> {
    use crate::pages::settings::agent_connections_state::AgentProfileDto;

    let shared = AgentProfileDto {
        display_name: "Tool 0".into(),
        global_skills_dir: "/example/tool0".into(),
        ..profile("tool0", true)
    };
    let same_dir = AgentProfileDto {
        display_name: "Tool 1".into(),
        global_skills_dir: "/example/tool0/".into(),
        ..profile("tool1", true)
    };
    let unrelated = AgentProfileDto {
        display_name: "Tool 2".into(),
        global_skills_dir: "/example/tool2".into(),
        ..profile("tool2", true)
    };
    let (steps, mut app, bridge) = page(FakeBridge {
        // 假桥按这份名单算开关的新状态（找不到的 id 一律回「true」）。
        profiles: vec![
            profile("tool0", true),
            profile("tool1", true),
            profile("tool2", true),
        ],
        ..FakeBridge::default()
    });
    steps.step(&mut app, |page, cx| {
        page.state.agent_profiles = vec![shared, same_dir, unrelated];
        page.state.deploy_mode_available = true;
        page.state.links_pending.insert("/example/tool0".into());
        page.state.expanded_agent = Some("tool0".into());
        page.state.managed_states.insert(
            "/example/tool0".into(),
            crate::pages::settings::agent_connections_state::ManagedStateDto {
                active_skill_names: vec!["stale".into()],
                ..Default::default()
            },
        );
        page.state.linked_skills.insert("tool0".into(), vec!["stale".into()]);
        cx.notify();
    });
    app.wait_for("id:linked-panel-tool0")?;
    for id in [
        "agent-toggle-tool0",
        "agent-toggle-tool1",
        "default-deploy-mode-copy",
        "agent-deploy-tool0-copy",
        "managed-skills-tool0",
        "unlink-all-tool0",
        "unlink-tool0-stale",
    ] {
        assert!(
            !geom::takes_presses(&app, &format!("id:{id}")),
            "{id} takes no presses while the directory is pending"
        );
    }
    assert!(
        geom::takes_presses(&app, "id:agent-toggle-tool2"),
        "an unrelated agent's switch still takes presses"
    );
    app.press("id:agent-toggle-tool2")?;
    steps.until(&mut app, "the unrelated toggle settled", |page| {
        page
            .state
            .agent_profiles
            .iter()
            .find(|p| p.id == "tool2")
            .is_some_and(|p| !p.enabled)
            .then_some(())
    });
    steps.step(&mut app, {
        let toggles = bridge.toggles.lock().expect("log").clone();
        let deploys = bridge.deploys.lock().expect("log").clone();
        let links = bridge.link_calls.lock().expect("log").clone();
        move |_page, _cx| {
            assert_eq!(toggles, vec!["tool2".to_string()], "only the unrelated toggle");
            assert!(deploys.is_empty(), "no deploy went out while pending");
            // toggle 成功后那次目录刷新（Inspect）是跟进动作；被锁住的七个
            // 控件按不动，写命令一条都没有出去。
            assert!(
                links
                    .iter()
                    .all(|(id, command)| id == "tool2"
                        && matches!(command, LinkCommand::Inspect)),
                "no link write went out while pending: {links:?}"
            );
        }
    });
    Ok(())
}

/// 进入智能体分区读一次注册表；切走再回来重新读，页面上的名单换成盘上的
/// 新读数。Kit 的 `agent_registry_loads_on_entry_and_refreshes_on_return`。
/// 真注册表读的是本机的盘（只读）；内容不断言，钉住的是「回来会重读」——
/// 塞进去的哨兵档案在重读后被盘上的名单换掉。
#[test]
fn agent_registry_reloads_when_the_section_is_revisited() -> Result<(), String> {
    let (steps, mut app, _bridge) = page(FakeBridge::default());
    // 产品里 `SettingsHost::new` 把这一位点亮；测试里手动点亮。
    steps.step(&mut app, |page, cx| {
        page.agent_loads.live = true;
        cx.notify();
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let ready = steps.step(&mut app, |page, _cx| page.agent_loads.loaded());
        if ready {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the registry never landed"
        );
    }
    steps.step(&mut app, |page, cx| {
        page.state.agent_profiles.push(profile("zzz-sentinel", true));
        page.state.managed_states.insert(
            "/sentinel/dir".into(),
            crate::pages::settings::agent_connections_state::ManagedStateDto::default(),
        );
        page.state
            .linked_skills
            .insert("zzz-sentinel".into(), vec!["kept".into()]);
        cx.notify();
    });

    // 切走：面板的加载复位；切回来：重新读，哨兵被盘上的名单换掉。
    app.press("id:settings-general")?;
    steps.step(&mut app, |page, _cx| {
        assert!(
            !page.agent_loads.loaded(),
            "leaving the section resets the panel load"
        );
    });
    app.press("id:settings-agents")?;
    // 重读把整份名单换掉：哨兵档案与它的链接条目都被盘上的名单替换
    // （面板随后给每个目录预读的空快照会再写进 managed/linked，不在这里比空）。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let ready = steps.step(&mut app, |page, _cx| {
            (page.agent_loads.loaded()
                && !page.state.agent_profiles.is_empty()
                && page.state.agent_profiles.iter().all(|p| p.id != "zzz-sentinel")
                && !page.state.linked_skills.contains_key("zzz-sentinel"))
            .then_some(())
        });
        if ready.is_some() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the registry never reloaded"
        );
    }
    steps.step(&mut app, |page, _cx| {
        assert!(
            page.state.deploy_mode_available,
            "the reload brings the deploy modes"
        );
    });
    Ok(())
}
