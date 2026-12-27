//! my_skills 的余项动作桥：导入链（scan / install / share / pack）与发布 / 阅读器。
//!
//! task-7 的 [`crate::pages::my_skills::actions::MySkillsActions`] 覆盖了抽屉、
//! 工具栏与选择条；这里补齐 `import_modal_sections.rs` 与 `publish_modal_view.rs`
//! 的域动作，同由 `actions::wire_real_actions` 挂真实实现。

use super::import_job::ImportJob;
use std::collections::BTreeSet;
use std::rc::Rc;

use crate::pages::my_skills::import_modal_state::{
    ScanView, ShareOutcome, ShareSkipped, ShareView, SkillRow,
};
use crate::pages::my_skills::publish_strings::pt;

/// 发布预检的页面形状。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishPreflightInfo {
    pub status: String,
    pub username: Option<String>,
    pub suggested_repo: String,
    pub suggested_description: String,
    pub git_download_url: Option<String>,
    pub git_install_instructions: Vec<(String, String)>,
}

/// 发布成功的回包。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishOutcomeInfo {
    pub url: String,
    pub source_folder: String,
}

/// 导入 .ags/.agd 的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportBundleOutcome {
    pub installed: Vec<String>,
    pub deck_created: bool,
}

/// my_skills 余项动作桥（导入链 / 发布 / 阅读器）。
pub trait MySkillsResidualActions {
    /// 扫描历史，按使用时间降序。
    fn import_history(&self) -> Vec<String> {
        Vec::new()
    }
    fn import_audits(
        &self,
        _url: &str,
        _names: &[String],
    ) -> Vec<super::import_modal_state::AuditRow> {
        Vec::new()
    }
    /// 保留本次预览，以供安装使用。
    fn import_scan(
        &self,
        job: &ImportJob,
        input: &str,
        full_depth: bool,
        refresh: bool,
    ) -> Result<ScanView, String>;

    /// 仅安装上一步预览的勾选项。
    fn import_install(
        &self,
        job: &ImportJob,
        repo_url: &str,
        names: &[String],
    ) -> Result<Vec<String>, String>;

    /// 分享码安装：`install_share_and_deck`。
    fn import_share_install(&self, share: &ShareView) -> Result<ShareOutcome, String>;

    /// Quick Pack：`skill_group::create_group`。
    fn import_create_pack(&self, name: &str, members: &[String]) -> Result<(), String>;

    /// 收编本地目录：`local_skill::adopt_folder`。
    fn import_adopt_folder(&self, path: &str) -> Result<Vec<String>, String>;

    /// 导入 .ags/.agd：`skill_bundle::import_bundle_and_deck`。
    fn import_bundle(&self, path: &str) -> Result<ImportBundleOutcome, String>;

    /// 发布预检：`gh_manager::check_status` / `check_git_status` + 建议描述。
    fn publish_preflight(&self, skill_name: &str) -> Result<PublishPreflightInfo, String>;

    /// 发布：`gh_manager::publish_skill`。
    fn publish_skill(
        &self,
        skill_name: &str,
        repo_name: &str,
        is_private: bool,
        description: &str,
    ) -> Result<PublishOutcomeInfo, String>;

    fn reader_prefs(&self) -> Result<ReaderPrefs, String> {
        Ok(ReaderPrefs::default())
    }
    fn save_reader_theme(&self, _id: &str) -> Result<(), String> {
        Ok(())
    }
    fn save_reader_display_mode(
        &self,
        _mode: ss_core::translation::ReaderDisplayMode,
    ) -> Result<(), String> {
        Ok(())
    }
    /// 阅读器：`ss_skills::content::read_raw`。
    fn read_skill_markdown(&self, name: &str) -> Result<String, String>;

    /// 描述翻译：`ss_core::translation` 的读侧 + fill / 选择写入。
    fn descriptions_enabled(&self) -> bool;
    fn needs_translation(&self, text: &str) -> bool;
    fn description_lookup(&self, source: &str) -> Option<String>;
    fn descriptions_blocked(&self) -> bool;
    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String>;
    fn set_description_choices(&self, names: &[String]) -> Result<(), String> {
        names
            .iter()
            .try_for_each(|name| self.set_description_choice(name, true))
    }
    fn worker(&self) -> Option<Box<dyn MySkillsResidualActions + Send>> {
        None
    }
    fn fill_descriptions(&self, sources: &[String]) -> Result<DrawerTranslationReport, String>;

    /// 来源收藏：`repo_favorites::load` + `save` 的原子翻面。
    fn repo_favorite_toggle(&self, source: &str) -> Result<FavoriteToggleOutcome, String>;

    /// 按来源重装一仓：`GitSkillFacade::scan_repo`（full depth）+ `install_from_scan`。
    fn repo_reinstall_source(&self, url: &str) -> Result<usize, String>;
}

/// 阅读器译文偏好。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderPrefs {
    pub enabled: bool,
    pub theme: String,
    pub display_mode: ss_core::translation::ReaderDisplayMode,
}

impl Default for ReaderPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            theme: "quote".into(),
            display_mode: ss_core::translation::ReaderDisplayMode::Replace,
        }
    }
}

/// 切换来源收藏后的列表、锁定状态和保存结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FavoriteToggleOutcome {
    pub favorites: Vec<String>,
    pub locked: bool,
    pub stored: bool,
}

/// 描述翻译 fill 的页面形状。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawerTranslationReport {
    pub done: Vec<(String, String)>,
    pub rejection: Option<crate::pages::my_skills::drawer_translate::ModelRejection>,
}

/// 真实实现：直接调 ss-skills / ss-core 的域接口。
pub struct RealMySkillsResidualActions;

static FAVORITES_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 真实动作桥实例（产品入口用）。
pub fn real_residual_actions() -> Rc<dyn MySkillsResidualActions> {
    Rc::new(RealMySkillsResidualActions)
}

pub(super) fn skill_row(skill: &ss_skills::repo_scanner::DiscoveredSkill) -> SkillRow {
    SkillRow {
        id: skill.id.clone(),
        folder_path: skill.folder_path.clone(),
        description: skill.description.clone(),
        already_installed: skill.already_installed,
        installable: skill.installable,
        internal: skill.internal,
        frontmatter_issues: skill.frontmatter_issues.clone(),
        yaml_error: skill.yaml_error.clone(),
    }
}

fn share_skill(
    skill: &crate::pages::my_skills::import_modal_state::ShareSkill,
) -> ss_skills::share_install::ShareCodeSkill {
    ss_skills::share_install::ShareCodeSkill {
        n: skill.n.clone(),
        u: skill.u.clone(),
        c: skill.c.clone(),
        p: skill.p,
    }
}

/// `sanitizeRepoName`：建议的仓库名。
pub fn sanitize_repo_name(skill_name: &str) -> String {
    let sanitized: String = skill_name
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches(['.', '-']);
    if trimmed.is_empty() {
        "my-skills".to_owned()
    } else {
        trimmed.chars().take(100).collect()
    }
}

/// 发布前校验仓库名称。
pub fn valid_repo_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 100 || trimmed.starts_with('.') {
        return false;
    }
    trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
}

impl MySkillsResidualActions for RealMySkillsResidualActions {
    fn worker(&self) -> Option<Box<dyn MySkillsResidualActions + Send>> {
        Some(Box::new(Self))
    }

    fn set_description_choices(&self, names: &[String]) -> Result<(), String> {
        ss_core::translation::set_description_choices(
            names.iter().map(|name| (name.as_str(), true)),
        )
        .map_err(|error| format!("{error:#}"))
    }

    fn import_history(&self) -> Vec<String> {
        ss_skills::git::repo_history::list_entries()
            .into_iter()
            .map(|entry| entry.source)
            .collect()
    }

    fn import_audits(
        &self,
        url: &str,
        names: &[String],
    ) -> Vec<super::import_modal_state::AuditRow> {
        use super::import_modal_state::{AuditEntry, AuditRow};
        if names.is_empty() || !ss_marketplace::may_query_install_audits(url) {
            return vec![];
        }
        futures::executor::block_on(ss_marketplace::fetch_public_github_skill_audits(url, names))
            .into_iter()
            .map(|row| AuditRow {
                skill: row.skill,
                audits: row
                    .audits
                    .into_iter()
                    .map(|item| AuditEntry {
                        name: item.name,
                        result: item.result,
                    })
                    .collect(),
            })
            .collect()
    }

    fn import_scan(
        &self,
        job: &ImportJob,
        input: &str,
        full_depth: bool,
        refresh: bool,
    ) -> Result<ScanView, String> {
        job.scan(input, full_depth, refresh)
    }

    fn import_install(
        &self,
        job: &ImportJob,
        repo_url: &str,
        names: &[String],
    ) -> Result<Vec<String>, String> {
        job.install(repo_url, names)
    }

    fn import_share_install(&self, share: &ShareView) -> Result<ShareOutcome, String> {
        let skills: Vec<ss_skills::share_install::ShareCodeSkill> =
            share.skills.iter().map(share_skill).collect();
        let imported = ss_skills::share_install::install_share_and_deck(
            share.kind == "deck",
            &share.name,
            share.description.clone(),
            share.icon.clone(),
            skills,
        )
        .map_err(|error| format!("{error:#}"))?;
        let summary = imported.summary;
        let mut installed = summary.installed_names;
        installed.extend(summary.embedded_names);
        Ok(ShareOutcome {
            requested: summary.requested_count as u32,
            existing: summary.existing_names,
            installed,
            skipped: summary
                .skipped
                .into_iter()
                .map(|entry| ShareSkipped {
                    name: entry.name,
                    reason: entry.reason,
                })
                .collect(),
            deck_created: imported.deck == ss_skills::skill_group::DeckAttach::Created,
        })
    }

    fn import_create_pack(&self, name: &str, members: &[String]) -> Result<(), String> {
        ss_skills::skill_group::create_group(
            name.to_string(),
            String::new(),
            "💻".to_string(),
            members.to_vec(),
            std::collections::HashMap::new(),
        )
        .map(|_| ())
        .map_err(|error| format!("{error:#}"))
    }

    fn import_adopt_folder(&self, path: &str) -> Result<Vec<String>, String> {
        let outcome = ss_skills::local_skill::adopt_folder(path, None)
            .map_err(|error| format!("{error:#}"))?;
        Ok(outcome
            .adopted
            .into_iter()
            .map(|skill| skill.name)
            .collect())
    }

    fn import_bundle(&self, path: &str) -> Result<ImportBundleOutcome, String> {
        let outcome =
            ss_skills::skill_bundle::import_bundle_and_deck(path, "deck bundle", |count| {
                format!("{count} skills")
            })
            .map_err(|error| format!("{error:#}"))?;
        let installed = match outcome.import {
            ss_skills::skill_bundle::AnyBundleImport::Single(result) => vec![result.name],
            ss_skills::skill_bundle::AnyBundleImport::Multi(result) => result.skill_names,
        };
        Ok(ImportBundleOutcome {
            installed,
            deck_created: outcome.deck == ss_skills::skill_group::DeckAttach::Created,
        })
    }

    fn publish_preflight(&self, skill_name: &str) -> Result<PublishPreflightInfo, String> {
        let trimmed = skill_name.trim();
        ss_skills::content::validate_skill_name(trimmed).map_err(|error| format!("{error:#}"))?;
        let (status, username) = match ss_skills::git::gh_manager::check_status() {
            ss_skills::git::gh_manager::GhStatus::NotInstalled => {
                ("not_installed".to_string(), None)
            }
            ss_skills::git::gh_manager::GhStatus::NotAuthenticated => {
                ("not_authenticated".to_string(), None)
            }
            ss_skills::git::gh_manager::GhStatus::Ready { username } => {
                ("ready".to_string(), Some(username))
            }
        };
        let (git_download_url, git_install_instructions) =
            match ss_skills::git::gh_manager::check_git_status() {
                ss_skills::git::gh_manager::GitStatus::NotInstalled {
                    download_url,
                    install_instructions,
                    ..
                } => (
                    Some(download_url),
                    install_instructions
                        .into_iter()
                        .map(|item| (item.label, item.command))
                        .collect(),
                ),
                ss_skills::git::gh_manager::GitStatus::Installed { .. } => (None, Vec::new()),
            };
        let description = ss_skills::content::resolve_content_dir(trimmed)
            .map(|dir| {
                ss_skills::validation::inspect_skill_frontmatter(&dir)
                    .description
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        Ok(PublishPreflightInfo {
            status,
            username,
            suggested_repo: sanitize_repo_name(trimmed),
            suggested_description: description,
            git_download_url,
            git_install_instructions,
        })
    }

    fn publish_skill(
        &self,
        skill_name: &str,
        repo_name: &str,
        is_private: bool,
        description: &str,
    ) -> Result<PublishOutcomeInfo, String> {
        let skill = skill_name.trim();
        let repo = repo_name.trim();
        if !valid_repo_name(repo) {
            return Err(pt(crate::i18n::Locale::En, "publish.repoNameError"));
        }
        let result = ss_skills::git::gh_manager::publish_skill(
            skill,
            repo,
            description.trim(),
            !is_private,
            None,
            skill,
            &ss_skills::skill_lock::lock_path(),
        )
        .map_err(|error| format!("{error:#}"))?;
        Ok(PublishOutcomeInfo {
            url: result.url,
            source_folder: result.source_folder,
        })
    }

    fn reader_prefs(&self) -> Result<ReaderPrefs, String> {
        ss_core::translation::load_config()
            .map(|cfg| ReaderPrefs {
                enabled: cfg.translate_skill_md,
                theme: cfg.reader_theme,
                display_mode: cfg.reader_display_mode,
            })
            .map_err(|error| error.to_string())
    }
    fn save_reader_theme(&self, id: &str) -> Result<(), String> {
        let mut cfg = ss_core::translation::load_config().map_err(|error| error.to_string())?;
        cfg.reader_theme = id.into();
        ss_core::translation::save_config(&cfg).map_err(|error| error.to_string())
    }
    fn save_reader_display_mode(
        &self,
        mode: ss_core::translation::ReaderDisplayMode,
    ) -> Result<(), String> {
        let mut cfg = ss_core::translation::load_config().map_err(|error| error.to_string())?;
        cfg.reader_display_mode = mode;
        ss_core::translation::save_config(&cfg).map_err(|error| error.to_string())
    }
    fn read_skill_markdown(&self, name: &str) -> Result<String, String> {
        ss_skills::content::read_raw(name).map_err(|error| format!("{error:#}"))
    }

    fn descriptions_enabled(&self) -> bool {
        ss_core::translation::descriptions_enabled()
    }

    fn needs_translation(&self, text: &str) -> bool {
        ss_core::translation::needs_translation(text, ss_core::translation::active_target())
    }

    fn description_lookup(&self, source: &str) -> Option<String> {
        ss_core::translation::lookup(source, ss_core::translation::active_target())
    }

    fn descriptions_blocked(&self) -> bool {
        ss_core::translation::descriptions_blocked()
    }

    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String> {
        ss_core::translation::set_description_choice(name, translated)
            .map_err(|error| format!("{error:#}"))
    }

    fn fill_descriptions(&self, sources: &[String]) -> Result<DrawerTranslationReport, String> {
        let config = ss_core::translation::load_config().map_err(|error| format!("{error:#}"))?;
        let target = ss_core::translation::active_target().to_owned();
        let auth = ss_core::translation::LlmAuth {
            base_url: config.llm_base(),
            api_key: ss_core::translation::load_api_key(),
        };
        let report = futures::executor::block_on(ss_core::translation::fill(
            sources.to_vec(),
            &target,
            auth,
        ));
        Ok(DrawerTranslationReport {
            done: report
                .done
                .into_iter()
                .map(|item| (item.source, item.text))
                .collect(),
            rejection: report.rejection.map(|rejection| {
                crate::pages::my_skills::drawer_translate::ModelRejection {
                    model: rejection.model,
                    detail: rejection.detail,
                }
            }),
        })
    }

    fn repo_favorite_toggle(&self, source: &str) -> Result<FavoriteToggleOutcome, String> {
        let (previous, locked) = match ss_skills::repo_favorites::load() {
            ss_skills::repo_favorites::LoadedFavorites::NewerVersion => (BTreeSet::new(), true),
            ss_skills::repo_favorites::LoadedFavorites::Ready(sources) => (sources, false),
        };
        if locked {
            return Ok(FavoriteToggleOutcome {
                favorites: previous.into_iter().collect(),
                locked: true,
                stored: false,
            });
        }
        if source.is_empty() {
            return Err("empty source".to_string());
        }
        let mut next = previous.clone();
        if !next.remove(source) {
            next.insert(source.to_string());
        }
        let generation = FAVORITES_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let write = ss_skills::repo_favorites::save(generation, next.clone())?;
        let (kept, locked_now) = match write {
            ss_skills::repo_favorites::FavoriteWrite::Stored
            | ss_skills::repo_favorites::FavoriteWrite::Stale => (next, false),
            ss_skills::repo_favorites::FavoriteWrite::NewerVersion => (previous, true),
        };
        Ok(FavoriteToggleOutcome {
            favorites: kept.into_iter().collect(),
            locked: locked_now,
            stored: matches!(write, ss_skills::repo_favorites::FavoriteWrite::Stored),
        })
    }

    fn repo_reinstall_source(&self, url: &str) -> Result<usize, String> {
        let facade = ss_skills::git_skill::GitSkillFacade::from_file_store();
        let scan = facade
            .scan_repo(url, true)
            .map_err(|error| format!("{error:#}"))?;
        if scan.skills.is_empty() {
            return Err("no skills found in repository".to_string());
        }
        let targets: Vec<ss_skills::repo_scanner::SkillInstallTarget> = scan
            .skills
            .iter()
            .map(|skill| ss_skills::repo_scanner::SkillInstallTarget {
                id: skill.id.clone(),
                folder_path: skill.folder_path.clone(),
                pinned: false,
            })
            .collect();
        let installed = facade
            .install_from_scan(&scan, &targets)
            .map_err(|error| format!("{error:#}"))?;
        Ok(installed.len())
    }
}
