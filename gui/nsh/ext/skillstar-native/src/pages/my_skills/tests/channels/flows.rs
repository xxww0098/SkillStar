//! 共享频道的读侧流程：刷新、自动升级与检查更新、收件箱、评审订阅、
//! 评审过滤与未订阅提示（Kit 的 channels_wiring 用例的读侧一组）。


use std::sync::{Arc, Mutex};

use crate::{
    events::{ToastTone, },
    pages::my_skills::{
        channels_state::ChannelsState,
        channels_types::{
            ChannelReleaseTarget, ChannelReview, ChannelReviewSkill, ChannelUpdateSnapshot,
            InboxInvitation, LocalChannelsSnapshot, LocalSubscriptionRecord,
        },
    },
    test_support::Steps,
};

use super::fixtures::*;

/// 「刷新」读快照与收件箱，选中最上面的频道（Kit 的
/// `channels_refresh_click_reads_snapshot_and_inbox`）。
#[test]
fn channels_refresh_click_reads_the_snapshot_and_inbox() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, ChannelsState::default(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, |log| RecordingBridge {
        snapshot: LocalChannelsSnapshot {
            channels: vec![descriptor(42)],
            subscriptions: vec![subscription(42)],
        },
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-refresh")?;
    app.press("id:channels-refresh")?;
    assert_eq!(
        log_lines(&log),
        ["snapshot".to_string(), "list_inbox".to_string()]
    );
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.channels.snapshot.channels[0].repository_id,
            page.channels.selected_repo_id,
        )
    });
    assert_eq!(state, (42, Some(42)));
    Ok(())
}

/// 自动升级与检查更新直达桥（Kit 的 `channels_auto_update_click_calls_the_bridge`
/// 与 `channels_check_update_click_calls_the_bridge`）。
#[test]
fn channel_auto_update_and_check_update_click_the_bridge() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    let snapshot = ChannelUpdateSnapshot {
        status: "update_available".into(),
        ..Default::default()
    };
    let stored = snapshot.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        snapshot: LocalChannelsSnapshot {
            channels: vec![descriptor(42)],
            subscriptions: vec![LocalSubscriptionRecord {
                view: subscription(42).view,
                update_snapshot: Some(stored),
                ..Default::default()
            }],
        },
        update_snapshot: snapshot,
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-auto-update-toggle")?;
    app.press("id:channels-auto-update-toggle")?;
    assert!(
        log_lines(&log).contains(&"set_auto_update:42:true".to_string()),
        "{:?}",
        log_lines(&log)
    );
    let enabled = steps.step(&mut app, |page, _cx| {
        page.channels.snapshot.subscriptions[0]
            .view
            .auto_update
            .enabled
    });
    assert!(enabled);
    app.press("id:channels-check-update-btn")?;
    assert!(log_lines(&log).iter().any(|line| line == "check_update:42"));
    let status = steps.step(&mut app, |page, _cx| {
        page.channels.snapshot.subscriptions[0]
            .update_snapshot
            .clone()
            .map(|snapshot| snapshot.status)
    });
    assert_eq!(status.as_deref(), Some("update_available"));
    Ok(())
}

/// 收件箱的「接受」直达桥（Kit 的 `channels_inbox_accept_and_decline_click_the_bridge`
/// 的接受段；拒绝同一条路）。
#[test]
fn inbox_accept_calls_the_bridge() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.inbox = vec![InboxInvitation {
        id: 7,
        repository_name: "team".into(),
        ..Default::default()
    }];
    let mut app = open_channels(&steps, channels, true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        accept_descriptor: Some(descriptor(42)),
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-inbox-accept-7")?;
    app.press("id:channels-inbox-accept-7")?;
    assert!(log_lines(&log).iter().any(|line| line == "accept_invitation:7"));
    Ok(())
}

/// 未订阅 → 评审弹窗 → 确认订阅（Kit 的 `channels_review_then_subscribe_click_the_bridge`）。
#[test]
fn review_then_subscribe_click_the_bridge() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.snapshot.subscriptions.clear();
    let mut app = open_channels(&steps, channels, true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        review: ChannelReview {
            repository_id: 42,
            target: ChannelReleaseTarget {
                revision: 1,
                tag_name: "channel-v000001".into(),
                commit_sha: "abc".into(),
            },
            title: "v1".into(),
            skills: vec![ChannelReviewSkill {
                id: "a".into(),
                status: "active".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-review-subscribe-btn")?;
    app.press("id:channels-review-subscribe-btn")?;
    assert!(log_lines(&log).iter().any(|line| line == "review_channel:42"));
    app.wait_for("id:channels-review-modal")?;
    app.press("id:channels-review-confirm")?;
    assert!(
        log_lines(&log)
            .iter()
            .any(|line| line == "subscribe_channel:42:1:a"),
        "{:?}",
        log_lines(&log)
    );
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None);
    Ok(())
}

/// 评审弹窗滤掉已移除的技能，不勾也能订阅（Kit 的
/// `review_allows_subscription_without_installing_and_filters_removed_skills`）。
#[test]
fn review_allows_subscription_without_installing_and_filters_removed() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.snapshot.subscriptions.clear();
    let mut app = open_channels(&steps, channels, true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, move |log| RecordingBridge {
        review: ChannelReview {
            repository_id: 42,
            skills: ["added", "removed"]
                .into_iter()
                .map(|status| ChannelReviewSkill {
                    id: status.into(),
                    status: status.into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        },
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-review-subscribe-btn")?;
    app.press("id:channels-review-subscribe-btn")?;
    app.wait_for("id:channels-review-skill-added")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:channels-review-skill-removed"), Ok(0));
    app.press("id:channels-review-skill-added")?;
    app.press("id:channels-review-confirm")?;
    assert!(
        log_lines(&log).iter().any(|v| v == "subscribe_channel:42:0:"),
        "{:?}",
        log_lines(&log)
    );
    Ok(())
}

/// 未订阅的频道只给评审提示，apply-update 不碰桥；订阅后只剩检查更新
/// （Kit 的 `unsubscribed_channels_show_the_review_hint_without_attempting_an_update`）。
#[test]
fn unsubscribed_channels_show_the_review_hint_without_an_update() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.snapshot.subscriptions.clear();
    let mut app = open_channels(&steps, channels, true);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, |log| RecordingBridge {
        log,
        ..Default::default()
    });
    let hint = crate::pages::my_skills::channels_strings::ct(
        crate::i18n::Locale::ZhCn,
        "ch.notSubscribedHint",
    );
    let (seen, toast_handle) = watch_toasts(&steps, &mut app);
    for (status, action) in [
        ("awaiting_app_installation", "channels-resume-pending-btn"),
        (
            "awaiting_invitation_acceptance",
            "channels-resume-accepted-btn",
        ),
        ("active", "channels-review-subscribe-btn"),
    ] {
        steps.step(&mut app, {
            let status = status.to_string();
            move |page, cx| {
                page.channels.snapshot.channels[0].status = status;
                cx.notify();
            }
        });
        app.wait_for(&format!("id:{action}"))?;
        let screen = app.screen();
        assert_eq!(screen.count("id:channels-check-update-btn"), Ok(0));
        app.press("id:channels-apply-update-btn")?;
        let busy = steps.step(&mut app, |page, _cx| page.channels.busy_key.clone());
        assert_eq!(busy, None);
    }
    stop_watching_toasts(&steps, &mut app, &toast_handle);
    let messages = seen.lock().unwrap().clone();
    assert_eq!(
        messages,
        vec![(ToastTone::Info, hint.clone()); 3],
        "{messages:?}"
    );
    assert!(log_lines(&log).is_empty(), "{:?}", log_lines(&log));
    steps.step(&mut app, |page, cx| {
        page.channels
            .snapshot
            .subscriptions
            .push(subscription(42));
        cx.notify();
    });
    app.wait_for("id:channels-check-update-btn")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:channels-apply-update-btn"), Ok(0));
    Ok(())
}
