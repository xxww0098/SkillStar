//! Import lifetime is independent of the visible modal. A late result can
//! refresh the library after writes, but must never replace a newer preview.
use super::{
    import_job::{ImportFlow, ImportJob},
    import_modal_state::{
        Phase, ShareOutcome, ShareSkill, ShareView, deck_name_from_source, git_error_message,
        installable_picked, preset_selection, select_all_installable,
    },
    import_modal_view::is_loading_phase,
    residual_actions::MySkillsResidualActions,
    view::MySkillsPage,
};
use crate::{
    events::{ShellEvent, ToastTone, toast},
    i18n::{t, tf},
};
use gpui_kit::Context;
use std::{sync::Arc, time::Duration};

impl MySkillsPage {
    fn reset_import(&mut self) {
        let epoch = self.import_flow.epoch + 1;
        self.import_flow = ImportFlow::default();
        self.import_flow.epoch = epoch;
        self.import_url.clear();
        self.import_scan = None;
        self.import_share = None;
        self.import_share_detected = false;
        self.import_filter.clear();
        self.import_progress_label.clear();
        self.import_selected.clear();
        self.import_audits.clear();
        self.import_error = None;
        self.import_installed_count = 0;
        self.import_pack_name.clear();
        self.import_pack_members.clear();
    }

    pub(crate) fn import_job(&self) -> Option<crate::desktop_shell::Job> {
        (self.import_flow.parked && self.import_modal.is_some_and(is_loading_phase)).then(|| {
            crate::desktop_shell::Job {
                id: "skills-import".into(),
                title: t(self.locale, "wait.importing").into(),
                detail: (!self.import_progress_label.is_empty())
                    .then(|| self.import_progress_label.clone()),
                cancellable: true,
                ..Default::default()
            }
        })
    }

    pub(crate) fn close_import(&mut self, cx: &mut Context<Self>) {
        self.reset_import();
        self.import_modal = None;
        cx.notify();
    }

    pub(crate) fn open_import(&mut self, input: Option<&str>, scan: bool, cx: &mut Context<Self>) {
        if self.import_flow.parked && input.is_none() {
            self.import_flow.parked = false;
            cx.notify();
            return;
        }
        self.reset_import();
        self.import_modal = Some(Phase::Input);
        self.import_flow.focus_input.set(true);
        self.dispatch_import(
            cx,
            false,
            |worker| Ok(worker.import_history()),
            |page, result, _| {
                if let Ok(recent) = result {
                    page.import_history = recent;
                }
            },
        );
        if let Some(value) = input {
            self.import_changed(value.trim().to_string());
            if scan && self.import_modal == Some(Phase::Input) {
                self.run_import_scan(false, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn import_changed(&mut self, value: String) {
        use ss_skills::share_install::{self, ShareCodeKind};
        self.import_url = value;
        self.import_share_detected = share_install::looks_like_share_code(&self.import_url);
        if !self.import_share_detected {
            return;
        }
        self.import_error = None;
        self.import_share = None;
        self.import_modal = Some(Phase::SharePreview);
        match share_install::parse_share_code(&self.import_url) {
            Ok(parsed) => {
                let payload = parsed.payload;
                self.import_share = Some(ShareView {
                    kind: if parsed.kind == ShareCodeKind::Deck {
                        "deck"
                    } else {
                        "skills"
                    }
                    .into(),
                    name: payload.n,
                    description: payload.d,
                    icon: payload.i,
                    skills: payload
                        .s
                        .into_iter()
                        .map(|s| ShareSkill {
                            n: s.n,
                            u: s.u,
                            c: s.c,
                            p: s.p,
                        })
                        .collect(),
                });
            }
            Err(error) => self.import_error = Some(error),
        }
    }

    fn dispatch_import<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        writes: bool,
        work: impl FnOnce(&dyn MySkillsResidualActions) -> Result<T, String> + Send + 'static,
        apply: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
    ) {
        let Some(actions) = self.residual_actions.clone() else {
            cx.notify();
            return;
        };
        let epoch = self.import_flow.epoch;
        let finish = move |page: &mut Self, result: Result<T, String>, cx: &mut Context<Self>| {
            if writes && result.is_ok() {
                if let Some(bus) = &page.bus {
                    bus.update(cx, |_, cx| cx.emit(ShellEvent::SkillsChanged));
                } else {
                    page.reload_after_import(cx);
                }
            }
            if page.import_flow.epoch != epoch {
                return;
            }
            apply(page, result, cx);
            if page.import_flow.parked && !page.import_modal.is_some_and(is_loading_phase) {
                page.import_flow.parked = false;
                if page.import_modal == Some(Phase::Completed) {
                    toast(page.import_result_label(), ToastTone::Success);
                    page.close_import(cx);
                }
            }
            cx.notify();
        };
        if let Some(worker) = actions.worker() {
            crate::domain_task::run(cx, move || work(worker.as_ref()), finish);
        } else {
            finish(self, work(actions.as_ref()), cx);
        }
    }

    fn begin_import(&mut self, phase: Phase, progress: String, cx: &mut Context<Self>) {
        self.import_flow.epoch += 1;
        self.import_flow.audit_pending = false;
        self.import_flow.summary = None;
        self.import_modal = Some(phase);
        self.import_progress_label = progress;
        self.import_error = None;
        self.import_flow.slow = false;
        let epoch = self.import_flow.epoch;
        cx.spawn(async move |owner, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(crate::delayed_flag::SLOW_MS))
                .await;
            // 导入完成、已取消或页面已销毁时，不再提供后台运行入口。
            owner
                .update(cx, |page, cx| {
                    if page.import_flow.epoch == epoch
                        && page.import_modal.is_some_and(is_loading_phase)
                    {
                        page.import_flow.slow = true;
                        cx.notify();
                    }
                })
                .ok();
        })
        .detach();
        cx.spawn(async move |owner, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let running = owner.update(cx, |page, cx| {
                    if page.import_flow.epoch != epoch
                        || !page.import_modal.is_some_and(is_loading_phase)
                    {
                        return false;
                    }
                    if let Some(key) = page.import_flow.run.progress() {
                        page.import_progress_label = t(page.locale, key).to_string();
                        cx.notify();
                    }
                    true
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn run_import_scan(&mut self, depth: bool, cx: &mut Context<Self>) {
        self.scan_source(depth, false, cx);
    }
    pub fn run_import_deep_scan(&mut self, cx: &mut Context<Self>) {
        self.scan_source(true, false, cx);
    }
    pub(super) fn refresh_import(&mut self, cx: &mut Context<Self>) {
        self.scan_source(self.import_flow.full_depth, true, cx);
    }
    fn scan_source(&mut self, depth: bool, refresh: bool, cx: &mut Context<Self>) {
        let input = self.import_url.trim().to_string();
        if input.is_empty() {
            return;
        }
        if ss_skills::share_install::looks_like_share_code(&input) {
            self.import_changed(input);
            cx.notify();
            return;
        }
        self.import_flow.run.cancel();
        let run = Arc::new(ImportJob::default());
        self.import_flow.run = run.clone();
        self.import_flow.full_depth = depth;
        self.import_audits.clear();
        self.import_scan = None;
        self.import_filter.clear();
        self.begin_import(
            Phase::Scanning,
            t(self.locale, "githubImportModal.cloning").to_string(),
            cx,
        );
        self.dispatch_import(
            cx,
            false,
            move |worker| worker.import_scan(&run, &input, depth, refresh),
            |page, result, cx| match result {
                Ok(scan) => {
                    page.import_selected = preset_selection(&scan);
                    let url = scan.repo_url.clone();
                    let names: Vec<_> = scan
                        .skills
                        .iter()
                        .filter(|row| row.installable)
                        .map(|r| r.id.clone())
                        .collect();
                    page.import_scan = Some(scan);
                    page.import_modal = Some(Phase::Select);
                    if !names.is_empty() {
                        page.import_flow.audit_pending = true;
                        page.dispatch_import(
                            cx,
                            false,
                            move |worker| Ok(worker.import_audits(&url, &names)),
                            |page, result, _| {
                                page.import_flow.audit_pending = false;
                                if let Ok(audits) = result {
                                    page.import_audits = audits;
                                }
                            },
                        );
                    }
                }
                Err(error) => page.fail_import(error),
            },
        );
    }

    pub fn run_import_reinstall_all(&mut self, cx: &mut Context<Self>) {
        if let Some(scan) = &self.import_scan {
            self.import_selected = select_all_installable(scan);
        }
        cx.notify();
    }

    fn fail_import(&mut self, error: String) {
        self.import_error = Some(git_error_message(self.locale, &error));
        self.import_modal = Some(Phase::Failed);
    }

    fn finish_install(&mut self, result: Result<Vec<String>, String>, pack: Option<String>) {
        match result {
            Ok(installed) => {
                self.import_installed_count = installed.len();
                if let Some(source) = pack {
                    self.import_pack_name = deck_name_from_source(&source);
                    self.import_pack_members = installed;
                    self.import_flow.focus_input.set(true);
                    self.import_modal = Some(Phase::Pack);
                } else {
                    self.import_modal = Some(Phase::Completed);
                }
            }
            Err(error) => self.fail_import(error),
        }
    }

    pub fn run_import_install(&mut self, pack: bool, cx: &mut Context<Self>) {
        if self.import_modal != Some(Phase::Select) {
            return;
        }
        let Some(scan) = &self.import_scan else {
            return;
        };
        let names: Vec<_> = installable_picked(scan, &self.import_selected)
            .iter()
            .map(|s| s.id.clone())
            .collect();
        if names.is_empty() {
            return;
        }
        let repo = scan.repo_url.clone();
        let source = pack.then(|| scan.short.clone());
        let run = self.import_flow.run.clone();
        self.begin_import(
            Phase::Installing,
            tf(
                self.locale,
                "githubImportModal.installing",
                &[("count", &names.len().to_string())],
            ),
            cx,
        );
        self.dispatch_import(
            cx,
            true,
            move |worker| worker.import_install(&run, &repo, &names),
            move |page, result, _| page.finish_install(result, source),
        );
    }

    pub fn run_import_share_install(&mut self, cx: &mut Context<Self>) {
        if self.import_modal != Some(Phase::SharePreview) {
            return;
        }
        let Some(share) = self.import_share.clone() else {
            return;
        };
        self.begin_import(
            Phase::ShareInstalling,
            t(self.locale, "shareCodeImport.installing").to_string(),
            cx,
        );
        self.dispatch_import(
            cx,
            true,
            move |worker| worker.import_share_install(&share),
            |page, result, _| match result {
                Ok(outcome) => {
                    page.import_installed_count = outcome.installed.len();
                    page.import_flow.summary = Some(outcome);
                    page.import_modal = Some(Phase::Completed);
                }
                Err(error) => page.fail_import(error),
            },
        );
    }
    pub(super) fn import_result_label(&self) -> String {
        if let Some(ShareOutcome {
            requested,
            existing,
            installed,
            skipped,
            ..
        }) = &self.import_flow.summary
        {
            tf(
                self.locale,
                "shareCodeImport.resultSummary",
                &[
                    ("total", &requested.to_string()),
                    ("existing", &existing.len().to_string()),
                    ("installed", &installed.len().to_string()),
                    ("skipped", &skipped.len().to_string()),
                ],
            )
        } else {
            tf(
                self.locale,
                "githubImportModal.descComplete",
                &[("count", &self.import_installed_count.to_string())],
            )
        }
    }

    pub fn run_import_pack_create(&mut self, cx: &mut Context<Self>) {
        if self.residual_actions.is_none() {
            self.close_import(cx);
            return;
        }
        if self.import_flow.pack_busy {
            return;
        }
        let name = self.import_pack_name.trim().to_string();
        if name.is_empty() {
            self.import_error = Some(t(self.locale, "createGroupModal.groupName").to_string());
            cx.notify();
            return;
        }
        self.import_flow.pack_busy = true;
        let members = self.import_pack_members.clone();
        self.dispatch_import(
            cx,
            true,
            move |worker| worker.import_create_pack(&name, &members),
            |page, result, cx| {
                page.import_flow.pack_busy = false;
                match result {
                    Ok(()) => page.close_import(cx),
                    Err(error) => page.import_error = Some(error),
                }
            },
        );
    }

    pub fn run_import_adopt_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        let path = path.to_string();
        self.begin_import(
            Phase::Installing,
            t(self.locale, "importModal.adoptingFolder").to_string(),
            cx,
        );
        self.dispatch_import(
            cx,
            true,
            move |worker| worker.import_adopt_folder(&path),
            |page, result, _| page.finish_install(result, None),
        );
    }
    pub fn run_import_bundle(&mut self, path: &str, cx: &mut Context<Self>) {
        let path = path.to_string();
        self.begin_import(
            Phase::Installing,
            t(self.locale, "importBundleModal.importing").to_string(),
            cx,
        );
        self.dispatch_import(
            cx,
            true,
            move |worker| worker.import_bundle(&path).map(|outcome| outcome.installed),
            |page, result, _| page.finish_install(result, None),
        );
    }
    pub fn run_import_pick_folder(&mut self, cx: &mut Context<Self>) {
        self.prompt_import_path(true, cx);
    }
    pub fn run_import_pick_file(&mut self, cx: &mut Context<Self>) {
        self.prompt_import_path(false, cx);
    }
    fn prompt_import_path(&self, folder: bool, cx: &mut Context<Self>) {
        let epoch = self.import_flow.epoch;
        let prompt = t(
            self.locale,
            if folder {
                "importModal.adoptFolderTitle"
            } else {
                "importBundleModal.pickFile"
            },
        );
        crate::chrome::picker::pick_with_prompt(
            cx,
            folder,
            Some(prompt.to_owned().into()),
            move |page, path, cx| {
                if page.import_flow.epoch != epoch || page.import_modal != Some(Phase::Input) {
                    return;
                }
                if folder {
                    page.run_import_adopt_folder(&path, cx);
                } else {
                    page.run_import_bundle(&path, cx);
                }
            },
        );
    }
}
