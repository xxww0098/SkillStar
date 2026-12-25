//! 共享频道的门控与几何：离线 / 只读 / 撤权收起操作、双栏各自滚动、离线头部、
//! 工作区骨架、弹窗盖住工作区、技能行开回滚弹窗（Kit 的门控与几何用例）。


use std::sync::{Arc, Mutex};

use crate::{
    pages::my_skills::{
        channels_state::ChannelsState,
        channels_types::{ActiveModal, InboxInvitation},
    },
    test_support::Steps,
};

use super::fixtures::*;

/// 门控：离线收起操作、只读收起操作、撤权只剩转本地与卸载（Kit 的
/// `gating_local_offline_readonly_and_revoked_actions`）。
#[test]
fn gating_local_offline_readonly_and_revoked_actions() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.snapshot.channels[0].role = "subscriber".into();
    channels.snapshot.subscriptions[0].view.selected_skill_ids = vec!["demo".into()];
    let mut app = open_channels(&steps, channels, false);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    wire(&steps, &mut app, outside, |log| RecordingBridge {
        log,
        ..Default::default()
    });
    app.wait_for("id:channels-skill-row-demo")?;
    let offline_gone = [
        "channels-check-update-btn",
        "channels-rollback-demo",
    ];
    let offline_kept = ["channels-export-btn", "channels-auto-update-toggle"];
    {
        let screen = app.screen();
        for id in offline_gone {
            assert_eq!(screen.count(&format!("id:{id}")), Ok(0), "{id}");
        }
        for id in offline_kept {
            assert_eq!(screen.count(&format!("id:{id}")), Ok(1), "{id}");
        }
    }
    // 只读：导出与自动升级也收起。
    steps.step(&mut app, |page, cx| {
        page.channels_connected = true;
        page.channels.snapshot.subscriptions[0].view.read_only = true;
        cx.notify();
    });
    {
        let screen = app.screen();
        for id in offline_kept.iter().chain(offline_gone.iter()) {
            assert_eq!(screen.count(&format!("id:{id}")), Ok(0), "{id}");
        }
    }
    // 撤权：横幅挂出来，只剩转本地与卸载，转本地打开 revoke 语义的弹窗。
    steps.step(&mut app, |page, cx| {
        let sub = &mut page.channels.snapshot.subscriptions[0].view;
        sub.read_only = false;
        sub.remote_state.status = "revoked".into();
        cx.notify();
    });
    app.wait_for("id:channels-revoked-banner")?;
    for id in [
        "channels-review-subscribe-btn",
        "channels-publish-btn",
        "channels-members-btn",
        "channels-rollback-demo",
        "channels-check-update-btn",
    ] {
        let screen = app.screen();
        assert_eq!(screen.count(&format!("id:{id}")), Ok(0), "{id}");
    }
    app.wait_for("id:channels-removed-uninstall-demo")?;
    app.press("id:channels-removed-to-local-demo")?;
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert!(
        matches!(
            modal,
            Some(ActiveModal::ConvertLocal { revoked: true, .. })
        ),
        "{modal:?}"
    );
    app.wait_for("id:channels-convert-confirm")?;
    app.press("id:channels-convert-confirm")?;
    assert!(
        log_lines(&log)
            .iter()
            .any(|v| v == "convert_removed_skill_to_local:42:demo:demo.local:true"),
        "{:?}",
        log_lines(&log)
    );
    Ok(())
}

/// 频道列表与订阅详情各自滚动（Kit 的
/// `channel_list_and_skill_detail_scroll_independently`；滚轮一跳到位）。
#[test]
fn channel_list_and_skill_detail_scroll_independently() -> Result<(), String> {
    use nsh_core::geometry::{point, Points};
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels
        .snapshot
        .channels
        .extend((43..91).map(descriptor));
    channels.snapshot.subscriptions[0].view.selected_skill_ids =
        (0..42).map(|i| format!("item-{i}")).collect();
    let mut app = open_channels(&steps, channels, true);
    app.wait_for("id:channels-item-42")?;
    app.wait_for("id:channels-skill-row-item-0")?;
    let screen = app.screen();
    let list = screen
        .layout("id:channels-list-pane")
        .map_err(|error| error.to_string())?
        .expect("the list pane is on screen");
    let detail = screen
        .layout("id:channels-detail-pane")
        .map_err(|error| error.to_string())?
        .expect("the detail pane is on screen");
    assert_eq!(
        detail.bounds.origin.x.0 - (list.bounds.origin.x.0 + list.bounds.size.width.0),
        14.,
        "the panes keep one gap"
    );
    let title = screen
        .layout("id:channels-list-title")
        .map_err(|error| error.to_string())?
        .expect("the list title is on screen");
    let top = screen
        .layout("id:channels-item-42")
        .map_err(|error| error.to_string())?
        .expect("the first channel is on screen")
        .bounds
        .origin
        .y;
    let skill = screen
        .layout("id:channels-skill-row-item-0")
        .map_err(|error| error.to_string())?
        .expect("the first skill row is on screen")
        .bounds;
    let scroll = screen
        .layout("id:channels-detail-scroll")
        .map_err(|error| error.to_string())?
        .expect("the detail scroll is on screen");
    assert!(
        scroll.bounds.origin.y.0 + scroll.bounds.size.height.0
            <= detail.bounds.origin.y.0 + detail.bounds.size.height.0 - 14.
    );
    app.wheel(
        "id:channels-list-scroll",
        point(Points(0.0), Points(140.0)),
    )?;
    let screen = app.screen();
    let title_now = screen
        .layout("id:channels-list-title")
        .map_err(|error| error.to_string())?
        .expect("the list title stays");
    assert_eq!(title_now.bounds, title.bounds, "the list title stays put");
    let moved = screen
        .layout("id:channels-item-42")
        .map_err(|error| error.to_string())?
        .expect("the first channel is still listed")
        .bounds
        .origin
        .y;
    assert!(moved < top, "the list scrolled ({moved} < {top})");
    let skill_now = screen
        .layout("id:channels-skill-row-item-0")
        .map_err(|error| error.to_string())?
        .expect("the skill row stays")
        .bounds;
    assert_eq!(skill_now, skill, "the detail pane did not move");
    app.wheel(
        "id:channels-detail-scroll",
        point(Points(0.0), Points(140.0)),
    )?;
    let screen = app.screen();
    let item_now = screen
        .layout("id:channels-item-42")
        .map_err(|error| error.to_string())?
        .expect("the first channel stays")
        .bounds
        .origin
        .y;
    assert_eq!(item_now, moved, "the list pane did not move");
    let skill_moved = screen
        .layout("id:channels-skill-row-item-0")
        .map_err(|error| error.to_string())?
        .expect("the skill row stays")
        .bounds
        .origin
        .y;
    assert!(
        skill_moved.0 < skill.origin.y.0,
        "the detail scrolled ({skill_moved})"
    );
    Ok(())
}

/// 错误条和收件箱从头部和工作区之间进来、再收走（刷新失败带进错误条、点叉或点频道行收走；
/// 读回邀请带进收件箱、接受 / 谢绝后收走）：双栏还是原来那两个节点，滚到的位置还在——
/// 屏上的行只让它们推下去一个身位、收走了回原处。
#[test]
fn the_error_strip_and_the_inbox_push_the_panes_without_remaking_them() -> Result<(), String> {
    use nsh_core::geometry::{Points, point};
    use nsh_testing::Headless;

    use crate::test_support::geom::{near, rect, visible};

    /// `ids` 里头一个用户看得见的（有布局、没被裁）：它从头到尾都得在屏上。
    fn first_showing(
        app: &Headless,
        ids: impl IntoIterator<Item = String>,
    ) -> Result<String, String> {
        ids.into_iter()
            .find(|id| visible(app, &format!("id:{id}")))
            .ok_or_else(|| "none of the rows is on screen".to_string())
    }

    fn panes_stay(app: &Headless, list: u32, detail: u32, what: &str) -> Result<(), String> {
        assert_eq!(
            app.screen().id("id:channels-list-scroll")?,
            list,
            "{what} remade the channel list"
        );
        assert_eq!(
            app.screen().id("id:channels-detail-scroll")?,
            detail,
            "{what} remade the skill detail"
        );
        Ok(())
    }

    let gone = std::time::Duration::from_secs(5);
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels
        .snapshot
        .channels
        .extend((43..91).map(descriptor));
    channels.snapshot.subscriptions[0].view.selected_skill_ids =
        (0..42).map(|i| format!("item-{i}")).collect();
    let mut app = open_channels(&steps, channels, true);
    app.wait_for("id:channels-item-42")?;
    app.wait_for("id:channels-skill-row-item-0")?;
    // 滚到中间（不在底上：贴底的滚动区在视口变矮时跟着底走，量不出「位置没动」）。
    app.wheel("id:channels-list-scroll", point(Points(0.0), Points(240.0)))?;
    app.wheel("id:channels-detail-scroll", point(Points(0.0), Points(240.0)))?;
    app.wait(std::time::Duration::from_millis(64))?;
    let list = app.screen().id("id:channels-list-scroll")?;
    let detail = app.screen().id("id:channels-detail-scroll")?;
    let channel = first_showing(&app, (43..91).map(|n| format!("channels-item-{n}")))?;
    let skill = first_showing(
        &app,
        (0..42).map(|n| format!("channels-skill-row-item-{n}")),
    )?;
    let channel_at = rect(&app, &channel).y;
    let skill_at = rect(&app, &skill).y;

    // 错误条进来：双栏让开一条的高度加一道缝，滚到的位置不变。
    steps.step(&mut app, |page, cx| {
        page.channels.error_message = Some("refresh failed".into());
        cx.notify();
    });
    app.wait_for("id:channels-error")?;
    panes_stay(&app, list, detail, "the error strip")?;
    let strip = rect(&app, "id:channels-error");
    assert!(
        near(rect(&app, &channel).y - channel_at, strip.h + 12.0),
        "{channel} moved by {strip:?}"
    );
    assert!(
        near(rect(&app, &skill).y - skill_at, strip.h + 12.0),
        "{skill} moved by {strip:?}"
    );
    steps.step(&mut app, |page, cx| {
        page.channels.error_message = None;
        cx.notify();
    });
    app.wait_for_gone("id:channels-error", gone)?;
    panes_stay(&app, list, detail, "clearing the error strip")?;
    assert!(near(rect(&app, &channel).y, channel_at), "{channel} did not come back");
    assert!(near(rect(&app, &skill).y, skill_at), "{skill} did not come back");

    // 收件箱进来、再收走，同样的。
    steps.step(&mut app, |page, cx| {
        page.channels.inbox = vec![InboxInvitation {
            id: 7,
            repository_name: "team".into(),
            ..Default::default()
        }];
        cx.notify();
    });
    app.wait_for("id:channels-inbox-row-7")?;
    panes_stay(&app, list, detail, "the inbox")?;
    let inbox = rect(&app, "id:channels-inbox");
    assert!(
        near(rect(&app, &channel).y - channel_at, inbox.h + 12.0),
        "{channel} moved by {inbox:?}"
    );
    assert!(
        near(rect(&app, &skill).y - skill_at, inbox.h + 12.0),
        "{skill} moved by {inbox:?}"
    );
    steps.step(&mut app, |page, cx| {
        page.channels.inbox.clear();
        cx.notify();
    });
    app.wait_for_gone("id:channels-inbox-row-7", gone)?;
    panes_stay(&app, list, detail, "clearing the inbox")?;
    assert!(near(rect(&app, &channel).y, channel_at), "{channel} did not come back");
    assert!(near(rect(&app, &skill).y, skill_at), "{skill} did not come back");
    Ok(())
}

/// 离线头部给「GitHub 登录」入口，点了开页面的登录弹层；过期态先给续期按钮
/// （Kit 的 channels 头部离线分支）。
#[test]
fn the_offline_header_offers_github_sign_in() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_channels(&steps, channels_snapshot(), false);
    app.wait_for("id:channels-github-sign-in")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:channels-refresh-auth"), Ok(0));
    assert_eq!(screen.count("id:channels-create-btn"), Ok(0));
    app.press("id:channels-github-sign-in")?;
    let open = steps.step(&mut app, |page, _cx| page.github_sign_in_open);
    assert!(open, "the header opens the GitHub sign-in layer");
    // 授权过期：先给续期按钮。
    steps.step(&mut app, |page, cx| {
        page.github_sign_in_open = false;
        page.channels_auth_expired = true;
        cx.notify();
    });
    app.wait_for("id:channels-refresh-auth")?;
    // 频道范围收起本地看板的工具栏动作（Kit 的 gating 首段）。
    let screen = app.screen();
    for id in ["my-skills-import", "my-skills-sort-trigger", "my-skills-update-all"] {
        assert_eq!(screen.count(&format!("id:{id}")), Ok(0), "{id}");
    }
    Ok(())
}

/// 工作区的基础骨架：双栏（列表窗 260 宽）、离线时本地空态与 GitHub 入口；连接后有
/// 频道行、详情标题与动作簇、创建按钮、登出，收件箱行挂出、点行选中频道
/// （Kit 的 `my_skills_page_channels_workspace_basics`）。
#[test]
fn the_workspace_mounts_its_panes_and_header() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    // 离线：本地空态与 GitHub 登录入口。
    let mut app = open_channels(&steps, ChannelsState::default(), false);
    app.wait_for("id:channels-workspace")?;
    app.wait_for("id:channels-empty-local")?;
    app.wait_for("id:channels-github-sign-in")?;
    // 连接：频道行、详情、动作簇、收件箱；点行选中。
    let mut channels = channels_snapshot();
    channels.inbox = vec![InboxInvitation {
        id: 7,
        repository_name: "team".into(),
        ..Default::default()
    }];
    steps.step(&mut app, move |page, cx| {
        page.channels = channels;
        page.channels_connected = true;
        cx.notify();
    });
    app.wait_for("id:channels-item-42")?;
    app.wait_for("id:channels-detail-title")?;
    app.wait_for("id:channels-auto-update-toggle")?;
    app.wait_for("id:channels-export-btn")?;
    app.wait_for("id:channels-check-update-btn")?;
    app.wait_for("id:channels-create-btn")?;
    app.wait_for("id:channels-sign-out")?;
    app.wait_for("id:channels-inbox")?;
    app.wait_for("id:channels-inbox-row-7")?;
    let list_pane = crate::test_support::geom::rect(&app, "id:channels-list-pane");
    assert!(
        crate::test_support::geom::near(list_pane.w, 260.0),
        "the list pane keeps its 260 pt width: {list_pane:?}"
    );
    app.press("id:channels-item-42")?;
    let selected = steps.step(&mut app, |page, _cx| page.channels.selected_repo_id);
    assert_eq!(selected, Some(42));
    Ok(())
}

/// 弹窗层盖着工作区（收件箱的按钮按不到），取消与重开都走创建弹窗自己的按钮
/// （Kit 的 `my_skills_page_channels_inbox_and_modal_cancel`）。
#[test]
fn channels_modal_covers_the_workspace_and_cancel_reopens() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.inbox = vec![InboxInvitation {
        id: 7,
        repository_name: "team".into(),
        ..Default::default()
    }];
    channels.modal = Some(ActiveModal::Create);
    let mut app = open_channels(&steps, channels, true);
    app.wait_for("id:channels-create-cancel")?;
    assert!(
        app.press("id:channels-inbox-accept-7").is_err(),
        "the modal covers the workspace"
    );
    app.press("id:channels-create-cancel")?;
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None);
    app.press("id:channels-create-btn")?;
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, Some(ActiveModal::Create));
    app.wait_for("id:channels-create-cancel")?;
    app.press("id:channels-create-cancel")?;
    let modal = steps.step(&mut app, |page, _cx| {
        (page.channels.modal.clone(), page.channels.busy_key.clone())
    });
    assert_eq!(modal.0, None);
    assert_eq!(modal.1, None);
    let inbox = steps.step(&mut app, |page, _cx| page.channels.inbox.first().map(|inv| inv.id));
    assert_eq!(inbox, Some(7), "the invitation stays for later");
    Ok(())
}

/// 技能行挂出区头、行与回滚按钮，点了开回滚弹窗（Kit 的
/// `my_skills_page_channels_skill_rows`）。
#[test]
fn channel_skill_rows_open_the_rollback_modal() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.snapshot.subscriptions[0].view.selected_skill_ids = vec!["s1".into()];
    let mut app = open_channels(&steps, channels, true);
    app.wait_for("id:channels-skills-section")?;
    app.wait_for("id:channels-skill-row-s1")?;
    app.wait_for("id:channels-rollback-s1")?;
    app.press("id:channels-rollback-s1")?;
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(
        modal,
        Some(ActiveModal::Rollback {
            repository_id: 42,
            skill_id: "s1".into()
        })
    );
    Ok(())
}

/// 弹窗的壳与关键控件（Kit 的 `my_skills_page_channels_modal_host`）：创建弹窗
/// 520 宽、标题、组织行、仓库名框与提交条（提交在组织没选时禁用），右上角
/// 「关闭」收层；评审弹窗带头、技能行与确认条，点遮罩（`modal-veil` 的角上，
/// 不碰居中的卡片）同样收层。
#[test]
fn the_channel_modal_mounts_its_bodies_and_closes() -> Result<(), String> {
    use crate::pages::my_skills::channels_types::{ChannelReview, ChannelReviewSkill, GitHubOrgSummary};
    let steps = Arc::new(Steps::new("step"));
    let mut channels = channels_snapshot();
    channels.modal = Some(ActiveModal::Create);
    channels.orgs = vec![GitHubOrgSummary {
        id: 1,
        login: "acme".into(),
        ..Default::default()
    }];
    channels.create_name = "new-channel".into();
    let mut app = open_channels(&steps, channels, true);
    app.wait_for("id:channels-modal-card")?;
    app.wait_until(
        "the create card is 520 wide",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .layout("id:channels-modal-card")
                .ok()
                .flatten()
                .is_some_and(|card| card.bounds.size.width.0 == 520.0)
        },
    )?;
    app.wait_for("id:channels-modal-title")?;
    app.wait_for("id:channels-create-org-acme")?;
    app.wait_for("id:channels-create-name-input")?;
    app.wait_for("id:channels-create-cancel")?;
    // 组织还没选（create_org 为空）：提交禁用（不接按压，opacity 0.55）。
    app.press("id:channels-create-org-acme")?;
    app.wait_for("id:channels-create-submit")?;
    app.press("id:channels-modal-close")?;
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None, "the close button dismisses the create modal");

    // 评审弹窗：头、技能行、确认条；点遮罩收层。
    let mut channels = channels_snapshot();
    channels.modal = Some(ActiveModal::Review { repository_id: 1 });
    channels.review_data = Some(ChannelReview {
        title: "v1 release".into(),
        skills: vec![ChannelReviewSkill {
            id: "a/b".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    steps.step(&mut app, move |page, cx| {
        page.channels = channels;
        cx.notify();
    });
    app.wait_for("id:channels-review-header")?;
    app.wait_for("id:channels-review-skill-a-b")?;
    app.wait_for("id:channels-review-confirm")?;
    app.press_at(
        "id:modal-veil",
        nsh_core::geometry::point(nsh_core::geometry::Points(8.0), nsh_core::geometry::Points(8.0)),
    )?;
    let modal = steps.step(&mut app, |page, _cx| page.channels.modal.clone());
    assert_eq!(modal, None, "a veil press dismisses the review modal");
    Ok(())
}
