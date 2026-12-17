use crate::pages::skill_cards::{
    bridge::SkillCardsBridge,
    deck_query::{AgentRailProfile, DeckRecord, DeckSnapshot, LinkReport},
};
use gpui_kit::{AppContext, TestAppContext, px, size};
use gpui_kit::{base::Root, test::TestWindowExt};
use std::rc::Rc;

use super::ShellView;
use crate::nav::PageId;

#[test]
fn default_view_starts_on_my_skills() {
    let view = ShellView::default();
    assert_eq!(view.state().current_page, PageId::MySkills);
    assert_eq!(view.state().nav_slot, 0);
}

#[gpui_kit::test]
fn escape_closes_the_link_menu_before_the_drawer(cx: &mut gpui_kit::TestAppContext) {
    cx.update(gpui_kit::init);
    let shell = cx.new(ShellView::new);
    shell.update(cx, |shell, cx| {
        let page = shell.my_skills_page.clone().expect("skills page");
        page.update(cx, |page, _| {
            page.state.open_detail("demo");
            page.state.toggle_batch_member("demo");
            page.state.link_menu_open = true;
        });
        assert!(shell.menu_key("escape", false, cx));
        assert!(!page.read(cx).state.link_menu_open);
        assert_eq!(page.read(cx).state.selected_skill.as_deref(), Some("demo"));
        assert!(shell.menu_key("escape", false, cx));
        assert!(page.read(cx).state.selected_skill.is_none());
        assert!(page.read(cx).state.selected_batch.contains("demo"));
    });
}

#[derive(Clone)]
struct DeckWorker(std::thread::ThreadId);

impl SkillCardsBridge for DeckWorker {
    fn worker(&self) -> Option<Box<dyn SkillCardsBridge + Send>> {
        Some(Box::new(self.clone()))
    }
    fn snapshot(&self) -> Result<DeckSnapshot, String> {
        assert_ne!(self.0, std::thread::current().id());
        Ok(DeckSnapshot {
            decks: vec![DeckRecord {
                id: "a".into(),
                name: "Saved".into(),
                skills: vec!["demo".into()],
                agent_links: Some(vec!["codex".into()]),
                ..Default::default()
            }],
            ..Default::default()
        })
    }
    fn toggle_deck_agent(&self, id: &str, agent: &str, enable: bool) -> Result<LinkReport, String> {
        assert_ne!(self.0, std::thread::current().id());
        assert_eq!((id, agent, enable), ("a", "codex", true));
        Ok(LinkReport::default())
    }
    fn link_all(&self, _: &str) -> Result<LinkReport, String> {
        Err("unexpected link-all".into())
    }
    fn duplicate_deck(&self, _: &str) -> Result<(), String> {
        Err("unexpected duplicate".into())
    }
    fn delete_deck(&self, _: &str) -> Result<(), String> {
        Err("unexpected delete".into())
    }
}

#[gpui_kit::test]
fn deck_toggle_reloads_both_views_without_requesting_remote_updates(cx: &mut TestAppContext) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    // 真实 Tokio 工作线程需要从测试调度器以外唤醒 GPUI 任务。
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let shell = cx.new(ShellView::new);
    let (decks, skills) = shell.update(cx, |shell, _| {
        shell.state.set_current_page(PageId::SkillCards);
        (
            shell.skill_cards_page.clone().unwrap(),
            shell.my_skills_page.clone().unwrap(),
        )
    });
    decks.update(cx, |page, _| {
        page.set_skill_bridge(Rc::new(DeckWorker(std::thread::current().id())));
        page.state_mut().apply_snapshot(&DeckSnapshot {
            decks: vec![DeckRecord {
                id: "a".into(),
                name: "Original".into(),
                skills: vec!["demo".into()],
                ..Default::default()
            }],
            agents: vec![AgentRailProfile {
                id: "codex".into(),
                display_name: "Codex".into(),
                icon: None,
            }],
            installed_skills: vec!["demo".into()],
        });
    });
    let win = cx.open_window(size(px(1286.), px(800.)), |window, cx| {
        Root::new(shell, window, cx)
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-rail-a-codex", cx);
        let state = decks.read(cx).state();
        assert!(state.link_pending.contains("a:codex"));
        assert_eq!(state.decks[0].agent_links, Some(vec!["codex".into()]));
    })
    .unwrap();
    for _ in 0..200 {
        cx.run_until_parked();
        if cx.update(|cx| decks.read(cx).state().decks[0].name == "Saved") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cx.update(|cx| {
        assert!(decks.read(cx).state().link_pending.is_empty());
        assert_eq!(decks.read(cx).state().decks[0].name, "Saved");
        assert_eq!(skills.read(cx).library_epoch, 1);
        assert!(!skills.read(cx).check_after_reload);
    });
}

#[gpui_kit::test]
fn escape_keeps_the_parent_open_while_dismissing_a_submenu(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let shell = cx.new(ShellView::new);
    shell.update(cx, |shell, cx| {
        shell.state.set_current_page(PageId::Accounts);
        let page = shell.accounts_page.clone().unwrap();
        page.update(cx, |page, _| page.sort_open = true);
        assert!(shell.menu_key("escape", false, cx));
        assert!(!page.read(cx).sort_open);
        page.update(cx, |page, cx| page.open_quota_popover(cx));
        let tray = page.read(cx).quota_popover.clone().unwrap();
        tray.update(cx, |panel, _| panel.auto_refresh_open = true);
        assert!(shell.menu_key("escape", false, cx));
        assert!(!tray.read(cx).auto_refresh_open);
        assert!(page.read(cx).quota_popover_open);
        for capturing in [true, false] {
            tray.update(cx, |panel, _| {
                panel.sharing = capturing;
                panel.share_picker_open = !capturing;
            });
            assert!(shell.menu_key("escape", false, cx));
            page.update(cx, |page, cx| page.toggle_quota_popover(cx));
            assert!(page.read(cx).quota_popover_open);
        }
        page.update(cx, |page, cx| page.close_quota_popover(cx));
        assert!(!tray.read(cx).share_picker_open && !tray.read(cx).sharing);
        shell.state.open_settings();
        let settings = shell.settings_page.clone().unwrap();
        settings.update(cx, |page, _| page.state.proxy_type_open = true);
        assert!(shell.menu_key("escape", false, cx));
        assert!(shell.state.settings_open);
        assert!(!settings.read(cx).state.proxy_type_open);
        settings.update(cx, |page, _| page.state.translation_model_menu_open = true);
        assert!(shell.menu_key("escape", false, cx));
        assert!(shell.state.settings_open);
        assert!(!settings.read(cx).state.translation_model_menu_open);
        assert!(shell.menu_key("escape", false, cx));
        assert!(!shell.state.settings_open);
    });
}

#[gpui_kit::test]
fn escape_in_tray_preserves_the_settings_dialog_behind_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let shell = cx.new(ShellView::new);
    shell.update(cx, |shell, cx| {
        shell.state.open_settings();
        let page = shell.accounts_page.clone().unwrap();
        page.update(cx, |page, cx| page.open_quota_popover(cx));
        let panel = page.read(cx).quota_popover.clone().unwrap();
        panel.update(cx, |view, _| view.context_menu_account = Some("a".into()));
        assert!(shell.menu_key("escape", false, cx));
        assert!(panel.read(cx).context_menu_account.is_none());
        assert!(page.read(cx).quota_popover_open);
        assert!(shell.menu_key("escape", false, cx));
        assert!(!page.read(cx).quota_popover_open);
        assert!(shell.state.settings_open);
    });
}

#[gpui_kit::test]
fn creating_a_deck_from_skills_keeps_the_selection_and_uses_the_page_pane(cx: &mut TestAppContext) {
    use crate::events::{CreateGroupRequest, ShellEvent};
    cx.update(gpui_kit::init);
    let shell = cx.new(ShellView::new);
    let (bus, decks, skills) = shell.update(cx, |shell, _| {
        (
            shell.bus().unwrap().clone(),
            shell.skill_cards_page.clone().unwrap(),
            shell.my_skills_page.clone().unwrap(),
        )
    });
    skills.update(cx, |page, _| page.state.toggle_batch_member("demo"));
    let win = cx.open_window(size(px(1286.), px(800.)), |window, cx| {
        Root::new(shell.clone(), window, cx)
    });
    bus.update(cx, |_, cx| {
        cx.emit(ShellEvent::RequestCreateGroup(CreateGroupRequest {
            initial_members: vec!["demo".into()],
        }))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).state().current_page, PageId::MySkills);
        assert_eq!(w.find("group-editor-veil").bounds().origin.x, px(196.));
        assert_eq!(w.find("pack-dialog").bounds().center().x, px(737.));
        assert!(w.find("pack-pill-demo").visible());
        w.click("pack-cancel", cx);
    })
    .unwrap();
    shell.update(cx, |shell, _| shell.state.collapsed = true);
    bus.update(cx, |_, cx| {
        cx.emit(ShellEvent::RequestCreateGroup(CreateGroupRequest {
            initial_members: vec!["demo".into()],
        }))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("pack-dialog").bounds().center().x, px(675.));
        w.click("pack-cancel", cx);
        assert!(decks.read(cx).create_group_state().is_none());
        assert!(skills.read(cx).state.selected_batch.contains("demo"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn member_notification_can_be_dismissed_without_closing_the_dialog(cx: &mut TestAppContext) {
    use crate::events::{ToastTone, toast};
    use crate::pages::my_skills::{channels_types::ActiveModal, filters::MySkillsScope};
    cx.update(gpui_kit::init);
    let shell = cx.new(ShellView::new);
    let page = cx.update(|cx| shell.read(cx).my_skills_page.clone().unwrap());
    page.update(cx, |p, _| {
        p.state.scope = MySkillsScope::Channels;
        p.channels.modal = Some(ActiveModal::Members { repository_id: 42 });
    });
    let win = cx.open_window(size(px(1286.), px(800.)), |window, cx| {
        Root::new(shell.clone(), window, cx)
    });
    toast("Invitation for @demo", ToastTone::Info);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("channels-modal-card").visible());
        assert!(w.find("notice-close").visible());
        w.click("notice-close", cx);
        assert!(page.read(cx).channels.modal.is_some());
        let band = shell.read(cx).notice_band().unwrap().read(cx);
        assert!(band.board.current().unwrap().closing);
    })
    .unwrap();
}
