//! my_skills 余项接线的无头用例（Kit 的 tests/my_skills_residual_wiring.rs 与
//! tests/github_auth_wiring.rs 的页面级四条）：导入链 / 发布 / 阅读器 / 描述翻译
//! 走 `MySkillsResidualActions` 假桥，GitHub 登录走 `GitHubSignInBridge` 假桥。
//!
//! 假桥的动作同步完成（没有 worker）：按压之后桥的日志和页面状态都已落定。

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use nsh_testing::Headless;

use crate::{
    pages::my_skills::{
        import_job::ImportJob,
        import_modal_state::{ScanView, ShareOutcome, ShareView, SkillRow},
        residual_actions::{
            DrawerTranslationReport, FavoriteToggleOutcome, ImportBundleOutcome,
            MySkillsResidualActions, PublishOutcomeInfo, PublishPreflightInfo, ReaderPrefs,
        },
    },
    test_support::Steps,
};



/// 槽位的通用形状：`Arc<Mutex<Option<Result<T, String>>>>`（过 `Steps` 的 Send 边界）。
pub(in crate::pages::my_skills::tests) type Slot<T> = Arc<Mutex<Option<Result<T, String>>>>;

/// 假桥的槽位：日志和各回包都是 `Arc<Mutex<..>>`（过 `Steps` 的 Send 边界），
/// 假桥本身在引擎线程的那一步里装（页面字段持 `Rc`）。
#[derive(Default, Clone)]
pub(in crate::pages::my_skills::tests) struct Slots {
    pub(in crate::pages::my_skills::tests) log: Arc<Mutex<Vec<String>>>,
    pub(in crate::pages::my_skills::tests) scan: Slot<ScanView>,
    pub(in crate::pages::my_skills::tests) install: Slot<Vec<String>>,
    pub(in crate::pages::my_skills::tests) share: Slot<ShareOutcome>,
    pub(in crate::pages::my_skills::tests) pack: Slot<()>,
    pub(in crate::pages::my_skills::tests) adopt: Slot<Vec<String>>,
    pub(in crate::pages::my_skills::tests) bundle: Slot<ImportBundleOutcome>,
    pub(in crate::pages::my_skills::tests) preflight: Slot<PublishPreflightInfo>,
    pub(in crate::pages::my_skills::tests) publish: Slot<PublishOutcomeInfo>,
    pub(in crate::pages::my_skills::tests) markdown: Slot<String>,
    pub(in crate::pages::my_skills::tests) favorite: Slot<FavoriteToggleOutcome>,
    pub(in crate::pages::my_skills::tests) reinstall: Slot<usize>,
    pub(in crate::pages::my_skills::tests) lookup_value: Arc<Mutex<Option<String>>>,
    pub(in crate::pages::my_skills::tests) fill: Slot<DrawerTranslationReport>,
    pub(in crate::pages::my_skills::tests) reader_prefs: Arc<Mutex<ReaderPrefs>>,
}

#[derive(Default)]
pub(in crate::pages::my_skills::tests) struct FakeResidual {
    pub(in crate::pages::my_skills::tests) slots: Slots,
}


pub(in crate::pages::my_skills::tests) fn lines(log: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    log.lock().unwrap().clone()
}

pub(in crate::pages::my_skills::tests) fn set_slot<T: Clone>(slot: &Slot<T>, value: Result<T, String>) {
    *slot.lock().unwrap() = Some(value);
}

impl MySkillsResidualActions for FakeResidual {
    fn import_scan(
        &self,
        _job: &ImportJob,
        input: &str,
        full_depth: bool,
        refresh: bool,
    ) -> Result<ScanView, String> {
        self.slots.log
            .lock()
            .unwrap()
            .push(format!("scan:{input}:{full_depth}"));
        if refresh {
            self.slots.log.lock().unwrap().push("refresh-upstream".into());
        }
        match self.slots.scan.lock().unwrap().clone() {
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
        self.slots.log
            .lock()
            .unwrap()
            .push(format!("install:{repo_url}:{}", names.join(",")));
        match self.slots.install.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(names.to_vec()),
        }
    }

    fn import_share_install(&self, share: &ShareView) -> Result<ShareOutcome, String> {
        self.slots.log.lock().unwrap().push(format!("share:{}", share.name));
        match self.slots.share.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(ShareOutcome::default()),
        }
    }

    fn import_create_pack(&self, name: &str, members: &[String]) -> Result<(), String> {
        self.slots.log
            .lock()
            .unwrap()
            .push(format!("pack:{name}:{}", members.join(",")));
        match self.slots.pack.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(()),
        }
    }

    fn import_adopt_folder(&self, path: &str) -> Result<Vec<String>, String> {
        self.slots.log.lock().unwrap().push(format!("adopt:{path}"));
        match self.slots.adopt.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(Vec::new()),
        }
    }

    fn import_bundle(&self, path: &str) -> Result<ImportBundleOutcome, String> {
        self.slots.log.lock().unwrap().push(format!("bundle:{path}"));
        match self.slots.bundle.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(ImportBundleOutcome::default()),
        }
    }

    fn publish_preflight(&self, skill_name: &str) -> Result<PublishPreflightInfo, String> {
        self.slots.log
            .lock()
            .unwrap()
            .push(format!("preflight:{skill_name}"));
        match self.slots.preflight.lock().unwrap().clone() {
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
        self.slots.log.lock().unwrap().push(format!(
            "publish:{skill_name}:{repo_name}:{is_private}:{description}"
        ));
        match self.slots.publish.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(PublishOutcomeInfo {
                url: "https://github.com/alice/alpha-repo".into(),
                source_folder: "skills/alpha".into(),
            }),
        }
    }

    fn reader_prefs(&self) -> Result<ReaderPrefs, String> {
        Ok(self.slots.reader_prefs.lock().unwrap().clone())
    }

    fn save_reader_display_mode(
        &self,
        mode: ss_core::translation::ReaderDisplayMode,
    ) -> Result<(), String> {
        let label = match mode {
            ss_core::translation::ReaderDisplayMode::Bilingual => "bilingual",
            ss_core::translation::ReaderDisplayMode::Replace => "replace",
        };
        self.slots
            .log
            .lock()
            .unwrap()
            .push(format!("display_mode:{label}"));
        self.slots.reader_prefs.lock().unwrap().display_mode = mode;
        Ok(())
    }

    fn read_skill_markdown(&self, name: &str) -> Result<String, String> {
        self.slots.log.lock().unwrap().push(format!("read:{name}"));
        match self.slots.markdown.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok("# Hello".into()),
        }
    }

    fn repo_favorite_toggle(&self, source: &str) -> Result<FavoriteToggleOutcome, String> {
        self.slots.log.lock().unwrap().push(format!("favorite:{source}"));
        match self.slots.favorite.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(FavoriteToggleOutcome {
                favorites: vec![source.to_string()],
                locked: false,
                stored: true,
            }),
        }
    }

    fn repo_reinstall_source(&self, url: &str) -> Result<usize, String> {
        self.slots.log.lock().unwrap().push(format!("reinstall:{url}"));
        match self.slots.reinstall.lock().unwrap().clone() {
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
        self.slots.lookup_value.lock().unwrap().clone()
    }

    fn descriptions_blocked(&self) -> bool {
        false
    }

    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String> {
        self.slots.log
            .lock()
            .unwrap()
            .push(format!("choice:{name}:{translated}"));
        Ok(())
    }

    fn fill_descriptions(&self, sources: &[String]) -> Result<DrawerTranslationReport, String> {
        self.slots.log
            .lock()
            .unwrap()
            .push(format!("fill:{}", sources.join(",")));
        match self.slots.fill.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(DrawerTranslationReport::default()),
        }
    }
}

/// 在引擎线程的一步里装上假桥（页面字段持 `Rc`，槽位全是 `Arc` 过 Send 边界）。
pub(in crate::pages::my_skills::tests) fn install_residual(
    steps: &Arc<Steps<crate::pages::my_skills::MySkillsPage>>,
    app: &mut Headless,
    slots: Slots,
) {
    steps.step(app, move |page, cx| {
        let fake = Rc::new(FakeResidual { slots });
        page.residual_actions = Some(fake as Rc<dyn MySkillsResidualActions>);
        cx.notify();
    });
}

pub(in crate::pages::my_skills::tests) fn scan_view() -> ScanView {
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
