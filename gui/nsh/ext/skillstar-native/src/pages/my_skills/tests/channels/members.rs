//! 共享频道的注册与成员流程：注册（换组织取消旧扫描）、邀请与撤权、冲突选择、
//! 成员刷新失败保留名单（Kit 的 channels_wiring/workflows.rs 用例）。


use std::sync::{Arc, Mutex};

use crate::{
    events::{ToastTone, },
    pages::my_skills::{
        channels_types::{
            ChannelUpdateItem, ChannelUpdateSnapshot,
        },
    },
    test_support::Steps,
};

use super::fixtures::*;

/// 注册流程：已注册的候选不给扫、换组织取消旧 session 的扫描，按当前
/// session 确认（Kit 的
/// `register_switches_org_cancels_stale_scan_and_confirms_current_session`；
/// nsh 的假桥同步完成，「点扫 41 后无扫描」钉的是禁用按钮，动作次序照旧）。
#[test]
fn register_switches_org_cancels_a_stale_scan_and_confirms() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, |log| RecordingBridge {
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-register-btn")?;
    app.press("id:channels-register-btn")?;
    app.wait_for("id:channels-register-scan-41")?;
    // 41 已注册：扫描按钮禁用，点了也不扫。
    app.press("id:channels-register-scan-41")?;
    assert!(
        !log_lines(&log)
            .iter()
            .any(|line| line.starts_with("scan_existing_repo:")),
        "an already-registered candidate scans nothing: {:?}",
        log_lines(&log)
    );
    app.press("id:channels-register-scan-42")?;
    let first = steps.step(&mut app, |page, _cx| {
        page.channels
            .register_preview
            .as_ref()
            .map(|scan| scan.session_id.clone())
    })
    .expect("first scan session");
    assert!(
        log_lines(&log)
            .contains(&format!("scan_existing_repo:1:42:{first}")),
        "{:?}",
        log_lines(&log)
    );
    // 换组织：旧 session 的扫描取消，预览清掉。
    app.press("id:channels-register-org-2")?;
    assert!(
        log_lines(&log)
            .contains(&format!("cancel_registration:{first}")),
        "{:?}",
        log_lines(&log)
    );
    let preview = steps.step(&mut app, |page, _cx| page.channels.register_preview.clone());
    assert!(preview.is_none(), "the stale preview leaves");
    app.press("id:channels-register-scan-42")?;
    let second = steps.step(&mut app, |page, _cx| {
        page.channels
            .register_preview
            .as_ref()
            .map(|scan| scan.session_id.clone())
    })
    .expect("second scan session");
    assert_ne!(first, second);
    app.press("id:channels-register-confirm")?;
    assert!(
        log_lines(&log)
            .contains(&format!("scan_existing_repo:2:42:{second}")),
        "{:?}",
        log_lines(&log)
    );
    assert!(
        log_lines(&log)
            .contains(&format!("confirm_registration:{second}")),
        "{:?}",
        log_lines(&log)
    );
    assert!(
        !log_lines(&log)
            .contains(&format!("cancel_registration:{second}")),
        "{:?}",
        log_lines(&log)
    );
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None);
    Ok(())
}

/// 成员弹窗：邀请、重发、取消、撤权直达桥并各带一条 toast（Kit 的
/// `owner_manages_invitations_and_direct_members`）。
#[test]
fn owner_manages_invitations_and_direct_members() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, |log| RecordingBridge {
        log,
        ..Default::default()
    });
    let (seen, toast_handle) = watch_toasts(&steps, &mut app);
    app.wait_for("id:channels-members-btn")?;
    app.press("id:channels-members-btn")?;
    app.wait_for("id:channels-invite-role-toggle")?;
    let screen = app.screen();
    // owner 自己没有撤权按钮。
    assert_eq!(screen.count("id:channels-revoke-owner"), Ok(0));
    app.press("id:channels-invite-role-toggle")?;
    steps.step(&mut app, |page, cx| {
        page.channels.invite_username = "  example  ".into();
        cx.notify();
    });
    for id in [
        "channels-invite-submit",
        "channels-resend-invite-9",
        "channels-cancel-invite-9",
        "channels-revoke-subscriber",
    ] {
        app.wait_for(&format!("id:{id}"))?;
        app.press(&format!("id:{id}"))?;
    }
    stop_watching_toasts(&steps, &mut app, &toast_handle);
    let messages = seen.lock().unwrap().clone();
    assert_eq!(messages.len(), 4, "{messages:?}");
    for ((tone, text), (expected, user, status)) in messages.iter().zip([
        (ToastTone::Success, "@Example", "pending"),
        (ToastTone::Info, "@demo", "already_member"),
        (ToastTone::Info, "@subscriber", "revoked"),
        (ToastTone::Warning, "subscriber", "github"),
    ]) {
        assert_eq!(*tone, expected);
        assert!(text.contains(user) && text.contains(status), "{text}");
    }
    for line in [
        "invite_member:42:example:publisher",
        "resend_invitation:42:9",
        "cancel_invitation:42:9",
        "revoke_member:42:subscriber",
    ] {
        assert!(log_lines(&log).iter().any(|v| v == line), "{line}");
    }
    assert_eq!(
        log_lines(&log)
            .iter()
            .filter(|v| *v == "list_membership:42")
            .count(),
        5,
        "{:?}",
        log_lines(&log)
    );
    Ok(())
}

/// 冲突的技能各要一个选择，apply 带着选择走并清掉（Kit 的
/// `conflict_requires_choice_for_each_skill_and_consumes_it`）。
#[test]
fn conflict_requires_a_choice_for_each_skill_and_consumes_it() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.snapshot.subscriptions[0].update_snapshot = Some(ChannelUpdateSnapshot {
        items: ["a", "b"]
            .into_iter()
            .map(|id| ChannelUpdateItem {
                id: id.into(),
                state: "blocked".into(),
                suggested_local_name: Some(format!("{id}-backup")),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    let mut app = open_channels(&steps, channels, true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, |log| RecordingBridge {
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-conflict-preserve-a")?;
    app.press("id:channels-conflict-preserve-a")?;
    app.wait_for("id:channels-conflict-discard-b")?;
    app.press("id:channels-apply-update-btn")?;
    assert!(
        log_lines(&log).is_empty(),
        "a pending conflict blocks the update: {:?}",
        log_lines(&log)
    );
    let error = steps.step(&mut app, |page, _cx| page.channels.error_message.clone());
    assert!(error.is_some(), "the workspace band names the conflict");
    app.press("id:channels-conflict-discard-b")?;
    app.press("id:channels-apply-update-btn")?;
    assert!(log_lines(&log).contains(&"apply_update:42:2".to_owned()));
    assert!(
        log_lines(&log)
            .iter()
            .any(|v| v.starts_with("a:Preserve") && v.contains("a-backup")),
        "{:?}",
        log_lines(&log)
    );
    assert!(log_lines(&log).iter().any(|v| v == "b:Discard"));
    let resolutions = steps.step(&mut app, |page, _cx| page.channels.resolutions.is_empty());
    assert!(resolutions, "the choices are consumed");
    Ok(())
}

/// 成员名单刷新失败保留上一份名单，不发成功 toast（Kit 的
/// `failed_membership_refresh_keeps_the_last_roster_without_a_success_message`）。
#[test]
fn failed_membership_refresh_keeps_the_last_roster() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let membership_error = Arc::new(Mutex::new(None::<String>));
    let outside = log.clone();
    let error_slot = membership_error.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        membership_error: error_slot,
        log,
        ..Default::default()
    });
    let (seen, toast_handle) = watch_toasts(&steps, &mut app);
    app.wait_for("id:channels-members-btn")?;
    app.press("id:channels-members-btn")?;
    app.wait_for("id:channels-resend-invite-9")?;
    steps.step(&mut app, {
        let error_slot = membership_error.clone();
        move |page, _cx| {
            *error_slot.lock().unwrap() = Some("refresh failed".into());
            let _ = page;
        }
    });
    app.press("id:channels-resend-invite-9")?;
    app.wait_for("id:channels-modal-error")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.channels.modal_error.clone(),
            page.channels.membership_data.is_some(),
            page.channels.modal_busy,
        )
    });
    assert_eq!(state.0.as_deref(), Some("refresh failed"));
    assert!(state.1, "the last roster stays");
    assert!(!state.2);
    let screen = app.screen();
    assert_eq!(screen.count("id:channels-revoke-subscriber"), Ok(1));
    stop_watching_toasts(&steps, &mut app, &toast_handle);
    assert!(seen.lock().unwrap().is_empty(), "no success toast");
    Ok(())
}
