//! A preview and its install share one Git cancellation handle. The domain
//! snapshot stays here, so selecting a row never re-resolves the repository.
use super::{
    import_modal_state::{ScanView, ShareOutcome, progress_key},
    residual_actions::skill_row,
};
use ss_skills::{
    git::{
        repo_history,
        transport::{GitOperationPhase, GitOperationProgress, GitProgressSink, InstallStage},
    },
    git_skill::GitSkillFacade,
    repo_scanner::{ScanResult, SkillInstallTarget},
    source_resolver::parse_install_input,
};
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
struct Latest(Mutex<Option<&'static str>>);
impl GitProgressSink for Latest {
    fn emit(&self, event: GitOperationProgress) {
        let phase = match event.phase {
            GitOperationPhase::Preparing => "preparing",
            GitOperationPhase::Running => "running",
            GitOperationPhase::Cancelled => "cancelled",
            GitOperationPhase::Completed | GitOperationPhase::Failed => return,
        };
        let stage = match event.stage {
            Some(InstallStage::Discovering) => Some("discovering"),
            Some(InstallStage::Materializing | InstallStage::Deploying) => Some("materializing"),
            _ => None,
        };
        *self.0.lock().unwrap_or_else(|err| err.into_inner()) = Some(progress_key(phase, stage));
    }
}

#[derive(Default)]
pub struct ImportJob {
    cancelled: AtomicBool,
    git: OnceLock<GitSkillFacade>,
    latest: Arc<Latest>,
    preview: Mutex<Option<ScanResult>>,
}

impl ImportJob {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(git) = self.git.get() {
            git.cancel();
        }
    }

    pub(super) fn progress(&self) -> Option<&'static str> {
        self.latest
            .0
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
    }

    fn git(&self) -> Result<&GitSkillFacade, String> {
        let git = self
            .git
            .get_or_init(|| GitSkillFacade::from_file_store_with_progress(self.latest.clone()));
        if self.cancelled.load(Ordering::Acquire) {
            git.cancel();
            return Err("cancelled:".into());
        }
        Ok(git)
    }

    pub(super) fn scan(&self, input: &str, depth: bool, refresh: bool) -> Result<ScanView, String> {
        let command = parse_install_input(input).map_err(|e| format!("{e:#}"))?;
        let scan = self
            .git()?
            .scan_repo_with_refresh(&command.source, depth, refresh)
            .map_err(|e| format!("{e:#}"))?;
        if self.cancelled.load(Ordering::Acquire) {
            return Err("cancelled:".into());
        }
        if let Err(error) = repo_history::upsert_entry(&scan.spec.short, &scan.spec.repo_url) {
            eprintln!("Saving repository history failed: {error}");
        }
        let preselected_skills = scan
            .skills
            .iter()
            .filter(|row| {
                row.installable
                    && if command.all {
                        !row.internal
                    } else {
                        command
                            .skills
                            .iter()
                            .any(|name| row.id.eq_ignore_ascii_case(name))
                    }
            })
            .map(|row| row.id.clone())
            .collect();
        let view = ScanView {
            short: scan.spec.short.clone(),
            repo_url: scan.spec.repo_url.clone(),
            skills: scan.skills.iter().map(skill_row).collect(),
            plugin: scan.plugin.is_some(),
            cache_hit: scan.cache_hit,
            cached_at: scan.cached_at.clone(),
            preselected_skills,
        };
        *self.preview.lock().unwrap_or_else(|err| err.into_inner()) = Some(scan);
        Ok(view)
    }

    pub(super) fn install(&self, url: &str, names: &[String]) -> Result<Vec<String>, String> {
        let scan = self
            .preview
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
            .filter(|scan| scan.spec.repo_url == url)
            .ok_or_else(|| "no-scan:".to_string())?;
        let targets: Vec<_> = scan
            .skills
            .iter()
            .filter(|row| row.installable && names.contains(&row.id))
            .map(|row| SkillInstallTarget {
                id: row.id.clone(),
                folder_path: row.folder_path.clone(),
                pinned: false,
            })
            .collect();
        if targets.is_empty() || targets.len() != names.len() {
            return Err("no-scan:".into());
        }
        self.git()?
            .install_from_scan(&scan, &targets)
            .map_err(|e| format!("{e:#}"))
    }
}

#[derive(Default)]
pub struct ImportFlow {
    pub(super) run: Arc<ImportJob>,
    pub(super) epoch: u64,
    pub(super) full_depth: bool,
    pub parked: bool,
    pub(super) slow: bool,
    pub(super) focus_input: std::cell::Cell<bool>,
    pub(super) audit_pending: bool,
    pub(super) pack_busy: bool,
    pub summary: Option<ShareOutcome>,
}

impl Drop for ImportFlow {
    fn drop(&mut self) {
        self.run.cancel();
    }
}
