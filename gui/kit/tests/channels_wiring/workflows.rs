use super::*;
use ss_gui_kit::pages::my_skills::channels_types::{ActiveModal, ChannelUpdateItem};

fn wired_page(bridge: RecordingBridge) -> MySkillsPage {
    let mut page = channels_page();
    page.set_channels_bridge(Rc::new(bridge));
    page
}

#[gpui_kit::test]
fn register_switches_org_cancels_stale_scan_and_confirms_current_session(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = RecordingBridge::default();
    let log = bridge.log.clone();
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| wired_page(bridge))
    });
    let click = |cx: &mut TestAppContext, id: &'static str| {
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
        })
        .unwrap()
    };
    click(cx, "channels-register-btn");
    click(cx, "channels-register-scan-41");
    assert!(
        !log.borrow()
            .iter()
            .any(|v| v.starts_with("scan_existing_repo:"))
    );
    click(cx, "channels-register-scan-42");
    let first = cx.update(|cx| {
        view.read(cx)
            .channels
            .register_preview
            .as_ref()
            .unwrap()
            .session_id
            .clone()
    });
    click(cx, "channels-register-org-2");
    assert!(
        log.borrow()
            .contains(&format!("cancel_registration:{first}"))
    );
    cx.update(|cx| assert!(view.read(cx).channels.register_preview.is_none()));
    click(cx, "channels-register-scan-42");
    let second = cx.update(|cx| {
        view.read(cx)
            .channels
            .register_preview
            .as_ref()
            .unwrap()
            .session_id
            .clone()
    });
    assert_ne!(first, second);
    click(cx, "channels-register-confirm");
    assert!(
        log.borrow()
            .contains(&format!("scan_existing_repo:2:42:{second}"))
    );
    assert!(
        log.borrow()
            .contains(&format!("confirm_registration:{second}"))
    );
    assert!(
        !log.borrow()
            .contains(&format!("cancel_registration:{second}"))
    );
    cx.update(|cx| assert!(view.read(cx).channels.modal.is_none()));
}

#[gpui_kit::test]
fn owner_manages_invitations_and_direct_members(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    use ss_gui_kit::events::{ToastTone, subscribe_notify, unsubscribe_notify};
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let id = subscribe_notify(Rc::new(move |req| {
        sink.borrow_mut().push((req.tone, req.message.clone()))
    }));
    let bridge = RecordingBridge::default();
    let log = bridge.log.clone();
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| wired_page(bridge))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-members-btn", cx);
        w.render_frame(cx);
        assert!(w.try_find("channels-revoke-owner").is_none());
        w.click("channels-invite-role-toggle", cx);
        view.update(cx, |p, cx| {
            p.channels.invite_username = "  example  ".into();
            cx.notify();
        });
        for id in [
            "invite-submit",
            "resend-invite-9",
            "cancel-invite-9",
            "revoke-subscriber",
        ] {
            w.render_frame(cx);
            w.click(format!("channels-{id}"), cx);
        }
    })
    .unwrap();
    unsubscribe_notify(id);
    let messages = seen.borrow();
    assert_eq!(messages.len(), 4);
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
        assert!(log.borrow().iter().any(|v| v == line), "{line}");
    }
    assert_eq!(
        log.borrow()
            .iter()
            .filter(|v| *v == "list_membership:42")
            .count(),
        5
    );
}

#[gpui_kit::test]
fn conflict_requires_choice_for_each_skill_and_consumes_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = RecordingBridge::default();
    let log = bridge.log.clone();
    let mut page = wired_page(bridge);
    page.channels.snapshot.subscriptions[0].update_snapshot = Some(ChannelUpdateSnapshot {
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
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-conflict-preserve-a", cx);
        w.render_frame(cx);
        w.click("channels-apply-update-btn", cx);
        assert!(log.borrow().is_empty());
        assert!(view.read(cx).channels.error_message.is_some());
        w.render_frame(cx);
        w.click("channels-conflict-discard-b", cx);
        w.render_frame(cx);
        w.click("channels-apply-update-btn", cx);
    })
    .unwrap();
    assert!(log.borrow().contains(&"apply_update:42:2".to_owned()));
    assert!(
        log.borrow()
            .iter()
            .any(|v| v.starts_with("a:Preserve") && v.contains("a-backup"))
    );
    assert!(log.borrow().iter().any(|v| v == "b:Discard"));
    cx.update(|cx| assert!(view.read(cx).channels.resolutions.is_empty()));
}

#[gpui_kit::test]
fn gating_local_offline_readonly_and_revoked_actions(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = RecordingBridge::default();
    let log = bridge.log.clone();
    let mut page = wired_page(bridge);
    page.channels.snapshot.channels[0].role = "subscriber".into();
    page.channels.snapshot.subscriptions[0]
        .view
        .selected_skill_ids = vec!["demo".into()];
    page.channels_connected = false;
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        for id in [
            "my-skills-import",
            "my-skills-sort-trigger",
            "my-skills-update-all",
            "channels-check-update-btn",
            "channels-rollback-demo",
        ] {
            assert!(w.try_find(id).is_none(), "{id}");
        }
        assert!(w.find("channels-export-btn").visible());
        assert!(w.find("channels-auto-update-toggle").visible());
        view.update(cx, |p, cx| {
            p.channels_connected = true;
            p.channels.snapshot.subscriptions[0].view.read_only = true;
            cx.notify();
        });
        w.render_frame(cx);
        for id in [
            "channels-export-btn",
            "channels-auto-update-toggle",
            "channels-check-update-btn",
            "channels-rollback-demo",
        ] {
            assert!(w.try_find(id).is_none(), "{id}");
        }
        view.update(cx, |p, cx| {
            let sub = &mut p.channels.snapshot.subscriptions[0].view;
            sub.read_only = false;
            sub.remote_state.status = "revoked".into();
            cx.notify();
        });
        w.render_frame(cx);
        for id in [
            "channels-review-subscribe-btn",
            "channels-publish-btn",
            "channels-members-btn",
            "channels-rollback-demo",
            "channels-check-update-btn",
        ] {
            assert!(w.try_find(id).is_none(), "{id}");
        }
        assert!(w.find("channels-removed-uninstall-demo").visible());
        w.click("channels-removed-to-local-demo", cx);
        w.render_frame(cx);
        assert!(matches!(
            view.read(cx).channels.modal,
            Some(ActiveModal::ConvertLocal { revoked: true, .. })
        ));
        w.click("channels-convert-confirm", cx);
    })
    .unwrap();
    assert!(
        log.borrow()
            .iter()
            .any(|v| v == "convert_removed_skill_to_local:42:demo:demo.local:true")
    );
}

#[gpui_kit::test]
fn review_allows_subscription_without_installing_and_filters_removed_skills(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let bridge = RecordingBridge {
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
        ..Default::default()
    };
    let log = bridge.log.clone();
    let mut page = wired_page(bridge);
    page.channels.snapshot.subscriptions.clear();
    let (handle, _) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-review-subscribe-btn", cx);
        w.render_frame(cx);
        assert!(w.try_find("channels-review-skill-removed").is_none());
        w.click("channels-review-skill-added", cx);
        w.render_frame(cx);
        w.click("channels-review-confirm", cx);
    })
    .unwrap();
    assert!(log.borrow().iter().any(|v| v == "subscribe_channel:42:0:"));
}

#[gpui_kit::test]
fn channel_list_and_skill_detail_scroll_independently(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let mut page = channels_page();
    page.channels
        .snapshot
        .channels
        .extend((43..91).map(descriptor));
    page.channels.snapshot.subscriptions[0]
        .view
        .selected_skill_ids = (0..42).map(|i| format!("item-{i}")).collect();
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let list = w.find("channels-list-pane").bounds();
        let detail = w.find("channels-detail-pane").bounds();
        assert_eq!(detail.left() - list.right(), px(14.));
        let title = w.find("channels-list-title").bounds();
        let top = w.find("channels-item-42").bounds().top();
        let skill = w.find("channels-skill-row-item-0").bounds();
        let scroll = w.find("channels-detail-scroll").bounds();
        assert!(scroll.bottom() <= detail.bottom() - px(14.));
        let delta = ScrollDelta::Pixels(point(px(0.), px(-140.)));
        w.scroll("channels-list-scroll", delta, cx);
        w.render_frame(cx);
        assert_eq!(w.find("channels-list-title").bounds(), title);
        let moved = w.find("channels-item-42").bounds().top();
        assert!(moved < top);
        assert_eq!(w.find("channels-skill-row-item-0").bounds(), skill);
        w.scroll("channels-detail-scroll", delta, cx);
        w.render_frame(cx);
        assert_eq!(w.find("channels-item-42").bounds().top(), moved);
        assert!(w.find("channels-skill-row-item-0").bounds().top() < skill.top());
    })
    .unwrap();
}

#[gpui_kit::test]
fn failed_publication_preserves_the_preview_and_edited_form_for_retry(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::channels_types::PublishPreviewSkill;
    cx.update(gpui_kit::init);
    let bridge = RecordingBridge {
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
        publish_error: RefCell::new(Some("try again".into())),
        ..Default::default()
    };
    let log = bridge.log.clone();
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| wired_page(bridge))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-publish-btn", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("channels-publish-skill-demo").bounds().size.height,
            px(20.)
        );
        for key in [
            "channels-publish-title-input",
            "channels-publish-notes-input",
        ] {
            assert_eq!(w.find(key).bounds().size.height, px(32.));
        }
        w.click("channels-publish-notes-input", cx);
        w.input("  Release notes  ", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let session = cx.update(|cx| {
        view.read(cx)
            .channels
            .publish_preview_data
            .as_ref()
            .unwrap()
            .session_id
            .clone()
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-publish-confirm", cx);
        w.render_frame(cx);
        let ch = &view.read(cx).channels;
        assert_eq!(ch.modal_error.as_deref(), Some("try again"));
        assert_eq!(ch.publish_notes, "  Release notes  ");
        assert_eq!(
            ch.publish_preview_data.as_ref().unwrap().session_id,
            session
        );
        assert_eq!(w.find("channels-modal-error").label(), Some("try again"));
        assert_eq!(w.find("channels-modal-error").bounds().size.height, px(36.));
        assert!(!ch.modal_busy);
        w.click("channels-publish-confirm", cx);
        w.render_frame(cx);
        assert!(view.read(cx).channels.modal.is_none());
        assert!(w.try_find("channels-modal-error").is_none());
    })
    .unwrap();
    let call = format!("publish_release:{session}:channel-v000002:Release notes");
    assert_eq!(log.borrow().iter().filter(|l| *l == &call).count(), 2);
    assert_eq!(
        log.borrow()
            .iter()
            .filter(|l| l.starts_with("publish_preview:"))
            .count(),
        1
    );
}

#[gpui_kit::test]
fn channel_action_failure_is_visible_in_the_workspace_and_notice_band(cx: &mut TestAppContext) {
    use ss_gui_kit::events::{ToastTone, subscribe_notify, unsubscribe_notify};
    cx.update(gpui_kit::init);
    let bridge = RecordingBridge {
        check_error: Some("unavailable".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| wired_page(bridge))
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let id = subscribe_notify(Rc::new(move |req| {
        sink.borrow_mut().push((req.tone, req.message.clone()))
    }));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-check-update-btn", cx);
        w.render_frame(cx);
        assert_eq!(w.find("channels-error").label(), Some("unavailable"));
        assert!(view.read(cx).channels.busy_key.is_none());
    })
    .unwrap();
    unsubscribe_notify(id);
    assert_eq!(
        seen.borrow().as_slice(),
        &[(ToastTone::Error, "unavailable".to_string())]
    );
}

#[gpui_kit::test]
fn unsubscribed_channels_show_the_review_hint_without_attempting_an_update(
    cx: &mut TestAppContext,
) {
    use ss_gui_kit::events::{ToastTone, subscribe_notify, unsubscribe_notify};
    use ss_gui_kit::pages::my_skills::channels_strings::ct;
    cx.update(gpui_kit::init);
    let bridge = RecordingBridge::default();
    let log = bridge.log.clone();
    let mut page = wired_page(bridge);
    page.channels.snapshot.subscriptions.clear();
    let hint = ct(page.locale, "ch.notSubscribedHint");
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let id = subscribe_notify(Rc::new(move |req| {
        sink.borrow_mut().push((req.tone, req.message.clone()))
    }));
    for (status, action) in [
        ("awaiting_app_installation", "channels-resume-pending-btn"),
        (
            "awaiting_invitation_acceptance",
            "channels-resume-accepted-btn",
        ),
        ("active", "channels-review-subscribe-btn"),
    ] {
        view.update(cx, |p, cx| {
            p.channels.snapshot.channels[0].status = status.into();
            cx.notify();
        });
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.find(action).visible());
            assert!(w.try_find("channels-check-update-btn").is_none());
            w.click("channels-apply-update-btn", cx);
            assert!(view.read(cx).channels.busy_key.is_none());
        })
        .unwrap();
    }
    unsubscribe_notify(id);
    assert_eq!(*seen.borrow(), vec![(ToastTone::Info, hint); 3]);
    assert!(log.borrow().is_empty());
    view.update(cx, |p, cx| {
        p.channels.snapshot.subscriptions.push(subscription(42));
        cx.notify();
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("channels-check-update-btn").visible());
        assert!(w.try_find("channels-apply-update-btn").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn failed_membership_refresh_keeps_the_last_roster_without_a_success_message(
    cx: &mut TestAppContext,
) {
    use ss_gui_kit::events::{subscribe_notify, unsubscribe_notify};
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut page = channels_page();
    page.set_channels_bridge(bridge.clone());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let id = subscribe_notify(Rc::new(move |req| {
        sink.borrow_mut().push(req.message.clone())
    }));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-members-btn", cx);
        w.render_frame(cx);
        *bridge.membership_error.borrow_mut() = Some("refresh failed".into());
        w.click("channels-resend-invite-9", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("channels-modal-error").label(),
            Some("refresh failed")
        );
        assert!(w.find("channels-revoke-subscriber").visible());
        assert!(view.read(cx).channels.membership_data.is_some());
        assert!(!view.read(cx).channels.modal_busy);
    })
    .unwrap();
    unsubscribe_notify(id);
    assert!(seen.borrow().is_empty());
}
