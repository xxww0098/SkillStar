//! 共享频道的发布侧流程：发布预检与确认、取消、回滚、导出、失败重试保留表单、
//! 失败在工作区与提示带呈现（Kit 的 channels_wiring 用例的发布一组）。


use std::sync::{Arc, Mutex};

use crate::{
    events::{ToastTone, },
    pages::my_skills::{
        channels_types::{
            ChannelReleaseTarget, PublishPreview, PublishPreviewSkill, RollbackTargetItem,
        },
    },
    test_support::Steps,
};

use super::fixtures::*;

/// 发布：预检带 session、确认按 session 发布、层收掉（Kit 的
/// `channels_publish_click_previews_then_confirms`）。
#[test]
fn publish_click_previews_then_confirms() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        preview: PublishPreview {
            repository_id: 42,
            tag_name: "channel-v000002".into(),
            commit_sha: "abc".into(),
            ..Default::default()
        },
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-publish-btn")?;
    app.press("id:channels-publish-btn")?;
    let session = steps.step(&mut app, |page, _cx| {
        page.channels
            .publish_preview_data
            .as_ref()
            .map(|preview| preview.session_id.clone())
    })
    .expect("publish preview session");
    assert!(
        log_lines(&log)
            .iter()
            .any(|line| line.starts_with("publish_preview:42:")),
        "{:?}",
        log_lines(&log)
    );
    let title = steps.step(&mut app, |page, _cx| page.channels.publish_title.clone());
    assert_eq!(title, "channel-v000002");
    app.wait_for("id:channels-publish-confirm")?;
    app.press("id:channels-publish-confirm")?;
    assert!(
        log_lines(&log)
            .iter()
            .any(|line| *line == format!("publish_release:{session}:channel-v000002:")),
        "{:?}",
        log_lines(&log)
    );
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None);
    Ok(())
}

/// 发布取消：按 session 取消预检（Kit 的
/// `channels_publish_cancel_click_cancels_the_preview_session`）。
#[test]
fn publish_cancel_click_cancels_the_preview_session() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        preview: PublishPreview {
            repository_id: 42,
            tag_name: "channel-v000002".into(),
            commit_sha: "abc".into(),
            ..Default::default()
        },
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-publish-btn")?;
    app.press("id:channels-publish-btn")?;
    let session = steps.step(&mut app, |page, _cx| {
        page.channels
            .publish_preview_data
            .as_ref()
            .map(|preview| preview.session_id.clone())
    })
    .expect("publish preview session");
    app.wait_for("id:channels-publish-cancel")?;
    app.press("id:channels-publish-cancel")?;
    assert!(
        log_lines(&log)
            .iter()
            .any(|line| *line == format!("cancel_publish:{session}")),
        "{:?}",
        log_lines(&log)
    );
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None);
    Ok(())
}

/// 回滚：先列目标（默认选中最新），确认按目标回滚（Kit 的
/// `channels_rollback_click_lists_targets_then_confirms`）。
#[test]
fn rollback_click_lists_targets_then_confirms() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.snapshot.subscriptions[0].view.selected_skill_ids = vec!["a".into()];
    let mut app = open_channels(&steps, channels, true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        rollback_targets: vec![RollbackTargetItem {
            target: ChannelReleaseTarget {
                revision: 2,
                tag_name: "channel-v000002".into(),
                commit_sha: "abc".into(),
            },
            title: "v2".into(),
            published_at: "2026-01-01T00:00:00Z".into(),
        }],
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-rollback-a")?;
    app.press("id:channels-rollback-a")?;
    assert!(
        log_lines(&log)
            .iter()
            .any(|line| line == "list_rollback_targets:42:a"),
        "{:?}",
        log_lines(&log)
    );
    let revision = steps.step(&mut app, |page, _cx| page.channels.rollback_revision);
    assert_eq!(revision, Some(2));
    app.wait_for("id:channels-rollback-confirm")?;
    app.press("id:channels-rollback-confirm")?;
    assert!(
        log_lines(&log)
            .iter()
            .any(|line| line == "rollback_skill:42:a:2"),
        "{:?}",
        log_lines(&log)
    );
    Ok(())
}

/// 导出：选目录后确认（Kit 的 `channels_export_confirm_click_calls_the_bridge`；
/// 系统选择器不参与，路径直接写进页面）。
#[test]
fn export_confirm_click_calls_the_bridge() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, |log| RecordingBridge {
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-export-btn")?;
    app.press("id:channels-export-btn")?;
    steps.step(&mut app, |page, cx| {
        page.channels.export_out_dir = "/tmp/out".into();
        cx.notify();
    });
    app.wait_for("id:channels-export-confirm")?;
    app.press("id:channels-export-confirm")?;
    assert!(
        log_lines(&log)
            .iter()
            .any(|line| line == "export_marketplace:42:/tmp/out"),
        "{:?}",
        log_lines(&log)
    );
    Ok(())
}

/// 发布失败保留预检与已填的表单，重试成功（Kit 的
/// `failed_publication_preserves_the_preview_and_edited_form_for_retry`）。
#[test]
fn failed_publication_preserves_the_preview_and_form_for_retry() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let publish_error = Arc::new(Mutex::new(Some("try again".to_string())));
    let outside = log.clone();
    let fail_slot = publish_error.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        preview: PublishPreview {
            repository_id: 42,
            tag_name: "channel-v000002".into(),
            commit_sha: "0123456789abcdef".into(),
            skills: vec![PublishPreviewSkill {
                id: "demo".into(),
                status: "added".into(),
            }],
            ..Default::default()
        },
        publish_error: fail_slot,
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-publish-btn")?;
    app.press("id:channels-publish-btn")?;
    let session = steps.step(&mut app, |page, _cx| {
        page.channels
            .publish_preview_data
            .as_ref()
            .map(|preview| preview.session_id.clone())
    })
    .expect("publish preview session");
    app.wait_for("id:channels-publish-skill-demo")?;
    let screen = app.screen();
    let skill_row = screen
        .layout("id:channels-publish-skill-demo")
        .map_err(|error| error.to_string())?
        .expect("the preview row is on screen");
    assert_eq!(skill_row.bounds.size.height.0, 20.);
    for key in ["channels-publish-title-input", "channels-publish-notes-input"] {
        let frame = screen
            .layout(&format!("id:{key}"))
            .map_err(|error| error.to_string())?
            .unwrap_or_else(|| panic!("{key} is on screen"));
        assert_eq!(frame.bounds.size.height.0, 32., "{key}");
    }
    app.type_text("id:channels-publish-notes-editor", "  Release notes  ")?;
    app.press("id:channels-publish-confirm")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.channels.modal_error.clone(),
            page.channels.publish_notes.clone(),
            page.channels
                .publish_preview_data
                .as_ref()
                .map(|preview| preview.session_id.clone()),
            page.channels.modal_busy,
        )
    });
    assert_eq!(state.0.as_deref(), Some("try again"));
    assert_eq!(state.1, "  Release notes  ");
    assert_eq!(state.2.as_deref(), Some(session.as_str()));
    assert!(!state.3);
    let screen = app.screen();
    let error = screen
        .layout("id:channels-modal-error")
        .map_err(|error| error.to_string())?
        .expect("the modal error is on screen");
    assert_eq!(error.bounds.size.height.0, 36.);
    app.press("id:channels-publish-confirm")?;
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None);
    let screen = app.screen();
    assert_eq!(screen.count("id:channels-modal-error"), Ok(0));
    let call = format!("publish_release:{session}:channel-v000002:Release notes");
    assert_eq!(
        log_lines(&log).iter().filter(|l| *l == &call).count(),
        2,
        "{:?}",
        log_lines(&log)
    );
    assert_eq!(
        log_lines(&log)
            .iter()
            .filter(|l| l.starts_with("publish_preview:"))
            .count(),
        1,
        "{:?}",
        log_lines(&log)
    );
    Ok(())
}

/// 动作失败画在工作区的提示条带，也发一条错误 toast（Kit 的
/// `channel_action_failure_is_visible_in_the_workspace_and_notice_band`）。
#[test]
fn channel_action_failure_is_visible_in_the_workspace() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        check_error: Some("unavailable".into()),
        log,
        ..Default::default()
    });
    let (seen, toast_handle) = watch_toasts(&steps, &mut app);
    app.wait_for("id:channels-check-update-btn")?;
    app.press("id:channels-check-update-btn")?;
    app.wait_for("id:channels-error")?;
    let busy = steps.step(&mut app, |page, _cx| page.channels.busy_key.clone());
    assert_eq!(busy, None);
    stop_watching_toasts(&steps, &mut app, &toast_handle);
    let messages = seen.lock().unwrap().clone();
    assert_eq!(
        messages,
        vec![(ToastTone::Error, "unavailable".to_string())],
        "{messages:?}"
    );
    Ok(())
}
