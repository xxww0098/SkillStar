//! my_skills 余项接线（task-13）：导入链 / 发布 / 阅读器走 `MySkillsResidualActions` 假桥。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::my_skills::filters::{SkillRecord, SkillType};
use ss_gui_kit::pages::my_skills::import_job::ImportJob;
use ss_gui_kit::pages::my_skills::import_modal_state::{
    Phase, ScanView, ShareOutcome, ShareSkill, ShareView, SkillRow,
};
use ss_gui_kit::pages::my_skills::residual_actions::{
    DrawerTranslationReport, FavoriteToggleOutcome, ImportBundleOutcome, MySkillsResidualActions,
    PublishOutcomeInfo, PublishPreflightInfo,
};
use ss_gui_kit::pages::my_skills::skill_reader_state::ReaderPhase;
use ss_gui_kit::pages::my_skills::state::MySkillsState;
use ss_gui_kit::pages::my_skills::view::MySkillsPage;

#[derive(Default)]
struct FakeResidual {
    log: Rc<RefCell<Vec<String>>>,
    scan: RefCell<Option<Result<ScanView, String>>>,
    install: RefCell<Option<Result<Vec<String>, String>>>,
    share: RefCell<Option<Result<ShareOutcome, String>>>,
    pack: RefCell<Option<Result<(), String>>>,
    adopt: RefCell<Option<Result<Vec<String>, String>>>,
    bundle: RefCell<Option<Result<ImportBundleOutcome, String>>>,
    preflight: RefCell<Option<Result<PublishPreflightInfo, String>>>,
    publish: RefCell<Option<Result<PublishOutcomeInfo, String>>>,
    markdown: RefCell<Option<Result<String, String>>>,
    favorite: RefCell<Option<Result<FavoriteToggleOutcome, String>>>,
    reinstall: RefCell<Option<Result<usize, String>>>,
    lookup_value: RefCell<Option<String>>,
    fill: RefCell<Option<Result<DrawerTranslationReport, String>>>,
}

impl FakeResidual {
    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
}

impl MySkillsResidualActions for FakeResidual {
    fn import_scan(
        &self,
        _job: &ImportJob,
        input: &str,
        full_depth: bool,
        refresh: bool,
    ) -> Result<ScanView, String> {
        self.log
            .borrow_mut()
            .push(format!("scan:{input}:{full_depth}"));
        if refresh {
            self.log.borrow_mut().push("refresh-upstream".into());
        }
        match self.scan.borrow().clone() {
            Some(result) => result,
            None => Ok(ScanView::default()),
        }
    }

    fn import_install(
        &self,
        _job: &ImportJob,
        repo_url: &str,
        names: &[String],
    ) -> Result<Vec<String>, String> {
        self.log
            .borrow_mut()
            .push(format!("install:{repo_url}:{}", names.join(",")));
        match self.install.borrow().clone() {
            Some(result) => result,
            None => Ok(names.to_vec()),
        }
    }

    fn import_share_install(&self, share: &ShareView) -> Result<ShareOutcome, String> {
        self.log.borrow_mut().push(format!("share:{}", share.name));
        match self.share.borrow().clone() {
            Some(result) => result,
            None => Ok(ShareOutcome::default()),
        }
    }

    fn import_create_pack(&self, name: &str, members: &[String]) -> Result<(), String> {
        self.log
            .borrow_mut()
            .push(format!("pack:{name}:{}", members.join(",")));
        match self.pack.borrow().clone() {
            Some(result) => result,
            None => Ok(()),
        }
    }

    fn import_adopt_folder(&self, path: &str) -> Result<Vec<String>, String> {
        self.log.borrow_mut().push(format!("adopt:{path}"));
        match self.adopt.borrow().clone() {
            Some(result) => result,
            None => Ok(Vec::new()),
        }
    }

    fn import_bundle(&self, path: &str) -> Result<ImportBundleOutcome, String> {
        self.log.borrow_mut().push(format!("bundle:{path}"));
        match self.bundle.borrow().clone() {
            Some(result) => result,
            None => Ok(ImportBundleOutcome::default()),
        }
    }

    fn publish_preflight(&self, skill_name: &str) -> Result<PublishPreflightInfo, String> {
        self.log
            .borrow_mut()
            .push(format!("preflight:{skill_name}"));
        match self.preflight.borrow().clone() {
            Some(result) => result,
            None => Ok(PublishPreflightInfo {
                status: "ready".into(),
                username: Some("alice".into()),
                suggested_repo: "alpha-repo".into(),
                suggested_description: "desc".into(),
                git_download_url: None,
                git_install_instructions: Vec::new(),
            }),
        }
    }

    fn publish_skill(
        &self,
        skill_name: &str,
        repo_name: &str,
        is_private: bool,
        description: &str,
    ) -> Result<PublishOutcomeInfo, String> {
        self.log.borrow_mut().push(format!(
            "publish:{skill_name}:{repo_name}:{is_private}:{description}"
        ));
        match self.publish.borrow().clone() {
            Some(result) => result,
            None => Ok(PublishOutcomeInfo {
                url: "https://github.com/alice/alpha-repo".into(),
                source_folder: "skills/alpha".into(),
            }),
        }
    }

    fn read_skill_markdown(&self, name: &str) -> Result<String, String> {
        self.log.borrow_mut().push(format!("read:{name}"));
        match self.markdown.borrow().clone() {
            Some(result) => result,
            None => Ok("# Hello".into()),
        }
    }

    fn repo_favorite_toggle(&self, source: &str) -> Result<FavoriteToggleOutcome, String> {
        self.log.borrow_mut().push(format!("favorite:{source}"));
        match self.favorite.borrow().clone() {
            Some(result) => result,
            None => Ok(FavoriteToggleOutcome {
                favorites: vec![source.to_string()],
                locked: false,
                stored: true,
            }),
        }
    }

    fn repo_reinstall_source(&self, url: &str) -> Result<usize, String> {
        self.log.borrow_mut().push(format!("reinstall:{url}"));
        match self.reinstall.borrow().clone() {
            Some(result) => result,
            None => Ok(1),
        }
    }

    fn descriptions_enabled(&self) -> bool {
        true
    }

    fn needs_translation(&self, text: &str) -> bool {
        text.chars().any(|ch| ch.is_ascii_alphabetic())
    }

    fn description_lookup(&self, _source: &str) -> Option<String> {
        self.lookup_value.borrow().clone()
    }

    fn descriptions_blocked(&self) -> bool {
        false
    }

    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String> {
        self.log
            .borrow_mut()
            .push(format!("choice:{name}:{translated}"));
        Ok(())
    }

    fn fill_descriptions(&self, sources: &[String]) -> Result<DrawerTranslationReport, String> {
        self.log
            .borrow_mut()
            .push(format!("fill:{}", sources.join(",")));
        match self.fill.borrow().clone() {
            Some(result) => result,
            None => Ok(DrawerTranslationReport::default()),
        }
    }
}

fn scan_view() -> ScanView {
    ScanView {
        short: "repo".into(),
        repo_url: "https://github.com/o/repo".into(),
        skills: vec![
            SkillRow {
                id: "s1".into(),
                folder_path: "skills/s1".into(),
                installable: true,
                ..Default::default()
            },
            SkillRow {
                id: "s2".into(),
                folder_path: "skills/s2".into(),
                installable: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

#[gpui_kit::test]
fn my_skills_import_scan_select_install_wiring(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.scan.borrow_mut() = Some(Ok(scan_view()));
    *fake.install.borrow_mut() = Some(Ok(vec!["s1".into(), "s2".into()]));
    let page = MySkillsPage {
        import_modal: Some(Phase::Input),
        import_url: "o/repo".into(),
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("import-scan", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.import_modal, Some(Phase::Select));
        assert_eq!(page.import_selected.len(), 2);
        assert!(page.import_error.is_none());
    });
    assert_eq!(fake.log(), vec!["scan:o/repo:false".to_string()]);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("import-install", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.import_modal, Some(Phase::Completed));
        assert_eq!(page.import_installed_count, 2);
    });
    assert_eq!(
        fake.log(),
        vec![
            "scan:o/repo:false".to_string(),
            "install:https://github.com/o/repo:s1,s2".to_string(),
        ]
    );
}

#[gpui_kit::test]
fn my_skills_import_deep_scan_failure_and_reinstall_all(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.scan.borrow_mut() = Some(Err("network: timeout".into()));
    let page = MySkillsPage {
        import_modal: Some(Phase::Input),
        import_url: "o/repo".into(),
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("import-deep-scan-start", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.import_modal, Some(Phase::Failed));
        assert!(page.import_error.as_deref().unwrap().contains("网络"));
    });
    assert_eq!(fake.log(), vec!["scan:o/repo:true".to_string()]);

    let page = MySkillsPage {
        import_modal: Some(Phase::Select),
        import_scan: Some({
            let mut scan = scan_view();
            for item in &mut scan.skills {
                item.already_installed = true;
            }
            scan
        }),
        import_selected: Default::default(),
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("import-reinstall-all", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).import_selected.len(), 2));
}

#[gpui_kit::test]
fn my_skills_import_share_pack_adopt_bundle_wiring(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.share.borrow_mut() = Some(Ok(ShareOutcome {
        requested: 1,
        installed: vec!["skill-a".into()],
        ..Default::default()
    }));
    let share = ShareView {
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
    };
    let page = MySkillsPage {
        import_modal: Some(Phase::SharePreview),
        import_share: Some(share),
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("import-share-install", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).import_modal, Some(Phase::Completed));
        assert_eq!(view.read(cx).import_installed_count, 1);
    });
    assert_eq!(fake.log(), vec!["share:deck".to_string()]);

    let page = MySkillsPage {
        import_modal: Some(Phase::Pack),
        import_pack_name: "pack-a".into(),
        import_pack_members: vec!["s1".into(), "s2".into()],
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("import-pack-create", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal.is_none()));
    assert_eq!(fake.log().last().unwrap(), "pack:pack-a:s1,s2");

    view.update(cx, |page, cx| {
        page.run_import_adopt_folder("/tmp/adopt", cx)
    });
    cx.update(|cx| assert_eq!(view.read(cx).import_modal, Some(Phase::Completed)));
    view.update(cx, |page, cx| page.run_import_bundle("/tmp/x.ags", cx));
    cx.update(|cx| assert_eq!(view.read(cx).import_modal, Some(Phase::Completed)));
    assert_eq!(fake.log().last().unwrap(), "bundle:/tmp/x.ags");
}

#[gpui_kit::test]
fn my_skills_publish_flow_wiring(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            skill_type: SkillType::Local,
            ..Default::default()
        }],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("drawer-publish-btn").visible());
        window.click("drawer-publish-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.publish_open);
        assert_eq!(page.publish_phase, "ready");
        assert!(page.publish_private);
        assert_eq!(page.publish_ready_user, "alice");
        assert_eq!(page.publish_repo_input, "alpha-repo");
        assert_eq!(page.publish_desc, "desc");
    });
    assert_eq!(fake.log(), vec!["preflight:alpha".to_string()]);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("publish-submit", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.publish_phase, "done");
        assert_eq!(page.publish_source_folder, "skills/alpha");
        assert_eq!(page.publish_done_url, "https://github.com/alice/alpha-repo");
    });
    assert_eq!(
        fake.log().last().unwrap(),
        "publish:alpha:alpha-repo:true:desc"
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-done-folder").visible());
        window.click("publish-done-close", cx);
        window.render_frame(cx);
        window.click("drawer-publish-btn", cx);
        window.render_frame(cx);
        window.click("publish-private-switch", cx);
        window.render_frame(cx);
        window.click("publish-submit", cx);
    })
    .unwrap();
    assert_eq!(
        fake.log().last().unwrap(),
        "publish:alpha:alpha-repo:false:desc"
    );
}

#[gpui_kit::test]
fn my_skills_publish_invalid_repo_and_error_paths(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.preflight.borrow_mut() = Some(Err("boom".into()));
    let page = MySkillsPage {
        publish_open: true,
        publish_phase: "checking".into(),
        publish_skill_name: "alpha".into(),
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    view.update(cx, |page, cx| page.run_publish_preflight(cx));
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.publish_phase, "error");
        assert!(page.publish_error.contains("boom"));
    });

    view.update(cx, |page, _| {
        page.publish_phase = "ready".into();
        page.publish_repo_input = ".bad".into();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("publish-submit", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.publish_phase, "ready");
        assert!(!page.publish_repo_error.is_empty());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-repo-error").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn my_skills_reader_open_wiring(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-view-skill-md", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.reader_open.as_deref(), Some("alpha"));
        assert_eq!(
            page.reader_phase,
            ReaderPhase::Ready {
                markdown: "# Hello".into()
            }
        );
        assert!(page.reader_revealed);
    });
    assert_eq!(fake.log(), vec!["read:alpha".to_string()]);
    view.update(cx, |page, _| {
        page.reader_phase = ReaderPhase::Failed {
            error: "boom".into(),
        };
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skill-md-retry", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).reader_phase,
            ReaderPhase::Ready {
                markdown: "# Hello".into()
            }
        );
    });
    assert_eq!(
        fake.log(),
        vec!["read:alpha".to_string(), "read:alpha".to_string()]
    );
}
#[gpui_kit::test]
fn my_skills_origin_repo_actions_wiring(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.favorite.borrow_mut() = Some(Ok(FavoriteToggleOutcome {
        favorites: vec!["owner/repo".into()],
        locked: false,
        stored: true,
    }));
    *fake.reinstall.borrow_mut() = Some(Ok(1));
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
    let page = MySkillsPage {
        state,
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-origin-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("origin-repo-favorite-owner/repo", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.favorite_repos.contains("owner/repo")));
    assert_eq!(fake.log(), vec!["favorite:owner/repo".to_string()]);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("origin-repo-reinstall-owner/repo", cx);
    })
    .unwrap();
    assert_eq!(
        fake.log().last().unwrap(),
        "reinstall:https://github.com/owner/repo.git"
    );
    cx.update(|cx| assert!(view.read(cx).state.reinstalling_repo.is_none()));
}
#[gpui_kit::test]
fn my_skills_drawer_translate_wiring(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.fill.borrow_mut() = Some(Ok(DrawerTranslationReport {
        done: vec![("hello world".into(), "你好世界".into())],
        rejection: None,
    }));
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            description: "hello world".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-translate", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.drawer_show_translation);
        assert_eq!(
            page.drawer_lookup.get("hello world").map(String::as_str),
            Some("你好世界")
        );
    });
    assert_eq!(
        fake.log(),
        vec![
            "choice:alpha:true".to_string(),
            "fill:hello world".to_string()
        ]
    );
}

#[gpui_kit::test]
fn selected_descriptions_share_requests_and_keep_selection(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.fill.borrow_mut() = Some(Ok(DrawerTranslationReport {
        done: vec![("hello".into(), "你好".into())],
        rejection: None,
    }));
    let state = MySkillsState {
        loading: false,
        selected_batch: ["a".into(), "b".into(), "c".into()].into(),
        skills: [
            ("a", " hello "),
            ("b", "hello"),
            ("c", "中文"),
            ("d", "ignored"),
        ]
        .into_iter()
        .map(|(name, text)| SkillRecord {
            name: name.into(),
            description: text.into(),
            ..Default::default()
        })
        .collect(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage {
            state,
            residual_actions: Some(fake.clone()),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        for _ in 0..2 {
            window.render_frame(cx);
            window.click("batch-translate-btn", cx);
        }
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.selected_batch.len(), 3);
        assert_eq!(page.state.description_choices.len(), 2);
        assert_eq!(
            page.drawer_lookup.get("hello").map(String::as_str),
            Some("你好")
        );
        assert!(!page.batch_translating);
    });
    assert_eq!(fake.log(), ["choice:a:true", "choice:b:true", "fill:hello"]);
}

#[gpui_kit::test]
fn reader_batches_only_distinct_prose_and_retries_failed_paragraphs(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    fake.markdown.replace(Some(Ok(
        "---\nname: skip\n---\nHello\n\nHello\n\n```rust\nlet skip=1;\n```".into(),
    )));
    fake.fill.replace(Some(Err("offline".into())));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|cx| {
            let mut page = MySkillsPage {
                residual_actions: Some(fake.clone()),
                ..Default::default()
            };
            page.run_open_skill_reader("alpha", cx);
            page
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skill-md-translate", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(fake.log(), vec!["read:alpha", "fill:Hello"]);
    fake.fill.replace(Some(Ok(DrawerTranslationReport {
        done: vec![("Hello".into(), "你好".into())],
        rejection: None,
    })));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window
            .within("skill-md-prose-1")
            .click("skill-md-paragraph-retry", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.reader_lookup["Hello"], "你好");
        assert!(page.reader_failed.is_empty());
        assert!(page.reader_inflight.is_empty());
    });
}

#[gpui_kit::test]
fn retry_failed_push_restores_edits_and_waits_for_explicit_submission(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeResidual::default());
    *fake.publish.borrow_mut() = Some(Err("offline".into()));
    let page = MySkillsPage {
        residual_actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) =
        common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| cx.new(|_| page));
    view.update(cx, |page, cx| {
        page.run_open_publish("alpha", cx);
        page.publish_repo_input = "repo with spaces".into();
        page.publish_desc = "  updated description  ".into();
        page.publish_private = false;
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("publish-repo-error").visible());
        w.click("publish-submit", cx);
        assert_eq!(fake.log(), ["preflight:alpha"]);
        view.update(cx, |page, cx| {
            page.publish_repo_input = "edited".into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("publish-repo-error").is_none());
        w.click("publish-submit", cx);
        w.render_frame(cx);
        assert!(w.find("publish-error-msg").visible());
        w.click("publish-retry", cx);
        w.render_frame(cx);
        assert!(w.find("publish-phase-ready").visible());
        let page = view.read(cx);
        assert_eq!(page.publish_repo_input, "edited");
        assert_eq!(page.publish_desc, "  updated description  ");
        assert!(!page.publish_private);
        assert_eq!(
            fake.log(),
            [
                "preflight:alpha",
                "publish:alpha:edited:false:updated description"
            ]
        );
    })
    .unwrap();
}
