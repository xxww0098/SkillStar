//! 卡组编辑器的窗口测试：字段 / 行 / pill / 错误行可见。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::skill_cards::{
    create_group_logic::DeckSkillRow, create_group_state::CreateGroupState, view::SkillCardsPage,
};
fn editor(state: CreateGroupState, cx: &mut gpui_kit::Context<SkillCardsPage>) -> SkillCardsPage {
    let mut page = SkillCardsPage::default();
    page.open_create_group(cx);
    *page.create_group_state_mut().unwrap() = state;
    page
}

fn rows() -> Vec<DeckSkillRow> {
    vec![
        DeckSkillRow {
            name: "alpha".into(),
            description: "A".into(),
        },
        DeckSkillRow {
            name: "beta".into(),
            description: "B".into(),
        },
    ]
}

#[gpui_kit::test]
fn create_group_dialog_shows_fields_rows_and_pills(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = CreateGroupState::new(Some("My Pack"), Some(&["alpha".to_string()]), None);
    state.set_rows(rows());
    let (handle, _view) = common::open_window(cx, Some(size(px(800.), px(700.))), |_, cx| {
        cx.new(|cx| editor(state, cx))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pack-dialog").visible());
        assert_eq!(window.find("pack-dialog").bounds().size.width, px(512.0));
        assert!(window.find("pack-icon").visible());
        assert!(window.find("pack-name").visible());
        assert!(window.find("pack-picker-viewport").visible());
        assert!(window.find("pack-picker").visible());
        assert!(window.find("pack-row-beta").visible());
        assert!(window.find("pack-pills-viewport").visible());
        assert!(window.find("pack-pills").visible());
        assert!(window.find("pack-pill-alpha").visible());
        assert!(window.find("pack-create").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn create_group_dialog_shows_the_error_row_and_emoji_grid_when_open(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = CreateGroupState::new(None, None, None);
    state.emoji_open = true;
    state.commit_failed("boom");
    let (handle, _view) = common::open_window(cx, Some(size(px(800.), px(700.))), |_, cx| {
        cx.new(|cx| editor(state, cx))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pack-error").visible());
        assert!(window.find("pack-emoji-0").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn long_picker_limits_the_view_and_selects_only_matches(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = CreateGroupState::new(Some("Tools"), Some(&["gone".into()]), None);
    state.set_existing_names(vec!["Tools".into()]);
    state.set_rows(
        (0..120)
            .map(|n| DeckSkillRow {
                name: format!("tool-{n:03}"),
                description: String::new(),
            })
            .collect(),
    );
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|cx| editor(state, cx))
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pack-duplicate").visible());
        assert_eq!(
            window.find("pack-picker-viewport").bounds().size.height,
            px(160.)
        );
        assert!(window.try_find("pack-row-tool-119").is_none());
        assert!(window.find("pack-create").visible());
        assert_eq!(
            window.find("pack-create").bounds().origin.y,
            window.find("pack-cancel").bounds().origin.y
        );
        window.click("pack-row-tool-001", cx);
        window.render_frame(cx);
        assert!(window.find("pack-pill-tool-001").visible());
        window.click("pack-filter", cx);
        window.render_frame(cx);
        window.input("tool-119", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, window, cx| {
        assert_eq!(
            page.read(cx).create_group_state().unwrap().filter,
            "tool-119"
        );
        window.render_frame(cx);
        assert!(window.find("pack-row-tool-119").visible());
        window.click("pack-select-all", cx);
        window.render_frame(cx);
        window.click("pack-pill-gone", cx);
        window.render_frame(cx);
        window.click("pack-icon", cx);
        window.render_frame(cx);
        window.click("pack-emoji-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("pack-icons").is_none());
    })
    .unwrap();
    cx.update(|cx| {
        let group = page.read(cx).create_group_state().unwrap();
        assert_eq!(group.members, ["tool-001", "tool-119"]);
        assert_eq!(group.icon, "🚀");
        assert!(!group.create_enabled());
    });
}

#[derive(Clone)]
struct EditorWorker {
    ui: std::thread::ThreadId,
    source: &'static str,
    commits: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}
impl ss_gui_kit::pages::skill_cards::bridge::CreateGroupBridge for EditorWorker {
    fn worker(
        &self,
    ) -> Option<Box<dyn ss_gui_kit::pages::skill_cards::bridge::CreateGroupBridge + Send>> {
        Some(Box::new(self.clone()))
    }
    fn installed_skill_rows(&self) -> Result<Vec<DeckSkillRow>, String> {
        assert_ne!(self.ui, std::thread::current().id());
        Ok(vec![DeckSkillRow {
            name: self.source.into(),
            description: String::new(),
        }])
    }
    fn existing_deck_names(&self, _: Option<&str>) -> Result<Vec<String>, String> {
        assert_ne!(self.ui, std::thread::current().id());
        Ok(vec![self.source.to_owned()])
    }
    fn commit_deck(
        &self,
        payload: ss_gui_kit::pages::skill_cards::create_group_state::CommitPayload,
    ) -> Result<(), String> {
        assert_ne!(self.ui, std::thread::current().id());
        assert_eq!(payload.name, "Draft");
        self.commits
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err("write refused".into())
    }
}

#[gpui_kit::test]
fn switching_drafts_discards_old_reads_and_save_failure_preserves_input(cx: &mut TestAppContext) {
    use std::rc::Rc;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let count = Arc::new(AtomicUsize::new(0));
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SkillCardsPage::default())
    });
    page.update(cx, |p, cx| {
        for source in ["old", "current"] {
            p.set_create_bridge(Rc::new(EditorWorker {
                ui: std::thread::current().id(),
                source,
                commits: count.clone(),
            }));
            p.open_create_group(cx);
        }
        let draft = p.create_group_state_mut().unwrap();
        draft.name = "  Draft  ".into();
        draft.members = vec!["current".into()];
    });
    for _ in 0..200 {
        cx.run_until_parked();
        if cx.update(|cx| {
            page.read(cx)
                .create_group_state()
                .is_some_and(|s| !s.all.is_empty() && !s.existing_names.is_empty())
        }) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("pack-create", cx);
        w.click("pack-create", cx);
        w.click("pack-cancel", cx);
        assert!(page.read(cx).create_group_state().unwrap().busy);
    })
    .unwrap();
    for _ in 0..200 {
        cx.run_until_parked();
        if cx.update(|cx| page.read(cx).create_group_state().is_some_and(|s| !s.busy)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let draft = page.read(cx).create_group_state().unwrap();
        assert_eq!(draft.all[0].name, "current");
        assert_eq!(draft.existing_names, ["current"]);
        assert_eq!(draft.members, ["current"]);
        assert_eq!(draft.name, "  Draft  ");
        assert_eq!(draft.error.as_deref(), Some("write refused"));
        assert!(w.find("pack-error").visible());
        assert_eq!(count.load(Ordering::SeqCst), 1);
    })
    .unwrap();
}
