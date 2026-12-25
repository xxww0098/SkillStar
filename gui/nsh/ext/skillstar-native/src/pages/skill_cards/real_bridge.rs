//! 将卡组管理、创建、分享和导入操作接到 ss-skills。
//! [`install_skill_cards_bridges`] 在窗口初始化时安装各操作的实现。

use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use ss_skills::share_install::{ShareCodeKind, ShareCodePayload, ShareCodeSkill};
use ss_skills::skill_group::DeckAttach;
use ss_skills::workflows::agent_links::{AgentLinkIssue, AgentLinkReport};

use crate::i18n::{self, Locale};
use crate::pages::skill_cards::bridge::{
    CreateGroupBridge, DeckImportBridge, DeckShareBridge, SkillCardsBridge,
};
use crate::pages::skill_cards::create_group_logic::DeckSkillRow;
use crate::pages::skill_cards::create_group_state::CommitPayload;
use crate::pages::skill_cards::deck_import_state::{
    ImportDone, ParsedShareCode, ShareSkill, SkippedEntry,
};
use crate::pages::skill_cards::deck_query::{DeckSnapshot, LinkIssue, LinkReport};
use crate::pages::skill_cards::share_sheet_state::{ShareCodeOutcome, ShareDeck};
use crate::pages::skill_cards::view::SkillCardsPage;

fn error_text(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

/// `SkillCards` 的真实桥：快照、卡组级 toggle、复制与删除。
pub struct RealSkillCardsBridge;

fn link_issue_from_domain(issue: AgentLinkIssue) -> LinkIssue {
    LinkIssue {
        agent_id: issue.agent_id,
        skill: issue.skill,
        reason: issue.reason,
    }
}

fn link_report_from_domain(report: AgentLinkReport) -> LinkReport {
    LinkReport {
        applied: report.applied,
        skipped: report
            .skipped
            .into_iter()
            .map(link_issue_from_domain)
            .collect(),
        failed: report
            .failed
            .into_iter()
            .map(link_issue_from_domain)
            .collect(),
    }
}

impl SkillCardsBridge for RealSkillCardsBridge {
    fn worker(&self) -> Option<Box<dyn SkillCardsBridge + Send>> {
        Some(Box::new(Self))
    }
    fn snapshot(&self) -> Result<DeckSnapshot, String> {
        Ok(crate::pages::skill_cards::real_data::load_skill_cards_snapshot())
    }

    fn toggle_deck_agent(
        &self,
        deck_id: &str,
        agent_id: &str,
        enable: bool,
    ) -> Result<LinkReport, String> {
        // 更新事务锁零等待，锁住时快速失败而不是卡住 UI。
        let _guard = ss_skills::skill_update::try_acquire_update_transaction_lock(Duration::ZERO)
            .map_err(error_text)?;
        ss_skills::workflows::skill_group_links::set_deck_agent(deck_id, agent_id, enable)
            .map(link_report_from_domain)
            .map_err(error_text)
    }

    fn link_all(&self, deck_id: &str) -> Result<LinkReport, String> {
        let _guard = ss_skills::skill_update::try_acquire_update_transaction_lock(Duration::ZERO)
            .map_err(error_text)?;
        ss_skills::workflows::skill_group_links::link_deck_to_enabled_agents(deck_id)
            .map(link_report_from_domain)
            .map_err(error_text)
    }

    fn duplicate_deck(&self, deck_id: &str) -> Result<(), String> {
        ss_skills::skill_group::duplicate_group(deck_id)
            .map(|_| ())
            .map_err(error_text)
    }

    fn delete_deck(&self, deck_id: &str) -> Result<(), String> {
        ss_skills::skill_group::delete_group(deck_id).map_err(error_text)
    }
}

/// `CreateGroupBridge` 的真实桥：候选成员 / 重名表 / 提交。
pub struct RealCreateGroupBridge;

impl CreateGroupBridge for RealCreateGroupBridge {
    fn worker(&self) -> Option<Box<dyn CreateGroupBridge + Send>> {
        Some(Box::new(Self))
    }
    fn installed_skill_rows(&self) -> Result<Vec<DeckSkillRow>, String> {
        let skills =
            futures::executor::block_on(ss_skills::installed_skill::list_installed_skills())
                .map_err(|error| format!("{error:#}"))?;
        Ok(skills
            .into_iter()
            .map(|skill| DeckSkillRow {
                name: skill.name,
                description: skill.description,
            })
            .collect())
    }

    fn existing_deck_names(&self, exclude_id: Option<&str>) -> Result<Vec<String>, String> {
        Ok(ss_skills::skill_group::list_groups()
            .into_iter()
            .filter(|group| Some(group.id.as_str()) != exclude_id)
            .map(|group| group.name)
            .collect())
    }

    fn commit_deck(&self, payload: CommitPayload) -> Result<(), String> {
        match payload.editing_id {
            Some(id) => ss_skills::skill_group::update_group(
                id,
                Some(payload.name),
                Some(payload.description),
                Some(payload.icon),
                Some(payload.members),
                None,
                None,
            )
            .map(|_| ()),
            None => ss_skills::skill_group::create_group(
                payload.name,
                payload.description,
                payload.icon,
                payload.members,
                Default::default(),
            )
            .map(|_| ()),
        }
        .map_err(error_text)
    }
}

/// `DeckShareBridge` 的真实桥：分享码、导出、在文件管理器里显示。
pub struct RealDeckShareBridge;

/// 共享码的成员分流：`skill_sources` 非空优先，
/// hub 的 git remote 兜底，两者都没有的成员算 local-only（走 bundle）。
fn split_share_members(
    members: &[String],
    skill_sources: &BTreeMap<String, String>,
    hub: &[(String, String)],
) -> (Vec<ShareCodeSkill>, usize) {
    let mut entries = Vec::new();
    let mut local = 0usize;
    for name in members {
        let source = skill_sources
            .get(name)
            .filter(|url| !url.is_empty())
            .cloned()
            .or_else(|| {
                hub.iter()
                    .find(|(hub_name, url)| hub_name == name && !url.is_empty())
                    .map(|(_, url)| url.clone())
            });
        match source {
            Some(url) => entries.push(ShareCodeSkill {
                n: name.clone(),
                u: url,
                c: None,
                p: None,
            }),
            None => local += 1,
        }
    }
    (entries, local)
}

impl DeckShareBridge for RealDeckShareBridge {
    fn worker(&self) -> Option<Box<dyn DeckShareBridge + Send>> {
        Some(Box::new(Self))
    }
    fn build_deck_share_code(&self, deck: &ShareDeck) -> Result<ShareCodeOutcome, String> {
        let hub = futures::executor::block_on(ss_skills::installed_skill::list_installed_skills())
            .unwrap_or_default()
            .into_iter()
            .map(|skill| (skill.name, skill.git_url))
            .collect::<Vec<_>>();
        let (entries, local) = split_share_members(&deck.skills, &deck.skill_sources, &hub);
        let remote = entries.len();
        let code = ss_skills::share_install::encode_share_code(
            ShareCodeKind::Deck,
            &ShareCodePayload {
                n: deck.name.clone(),
                d: deck.description.clone(),
                i: deck.icon.clone(),
                s: entries,
            },
        );
        Ok(ShareCodeOutcome {
            code,
            remote_count: remote,
            local_count: local,
        })
    }

    fn export_deck_bundle(
        &self,
        deck: &ShareDeck,
        out_dir: Option<&str>,
    ) -> Result<String, String> {
        let path = match out_dir {
            Some(dir) => ss_skills::skill_bundle::export_deck_bundle_to(
                Path::new(dir),
                &deck.skills,
                &deck.name,
            ),
            None => ss_skills::skill_bundle::export_deck_bundle(&deck.skills, &deck.name),
        }
        .map_err(error_text)?;
        Ok(path.to_string_lossy().to_string())
    }

    fn reveal_in_file_manager(&self, folder: &str) -> Result<(), String> {
        let path = Path::new(folder);
        // 导出路径是文件：打开它所在的目录；目录则直接打开。
        let target = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        ss_core::infra::fs_ops::open_in_file_manager(target).map_err(error_text)
    }
}

/// `DeckImportBridge` 的真实桥：分享码解析 / 外形判定 / 两种安装 / 选文件。
pub struct RealDeckImportBridge {
    locale: Locale,
}

impl RealDeckImportBridge {
    pub fn new(locale: Locale) -> Self {
        Self { locale }
    }
}

fn import_done_from_summary(
    summary: ss_skills::share_install::ShareCodeInstallSummary,
    name_taken: bool,
) -> ImportDone {
    let installed: Vec<String> = summary
        .installed_names
        .iter()
        .chain(summary.embedded_names.iter())
        .cloned()
        .collect();
    ImportDone {
        flavor: "share".to_string(),
        requested: summary.requested_count,
        existing: summary.existing_names,
        installed,
        skipped: summary
            .skipped
            .into_iter()
            .map(|entry| SkippedEntry {
                name: entry.name,
                reason: entry.reason,
            })
            .collect(),
        name_taken,
    }
}

impl DeckImportBridge for RealDeckImportBridge {
    fn parse_share_code(&self, text: &str) -> Result<ParsedShareCode, String> {
        let parsed = ss_skills::share_install::parse_share_code(text)?;
        let kind = match parsed.kind {
            ShareCodeKind::Skills => "skills",
            ShareCodeKind::Deck => "deck",
        };
        Ok(ParsedShareCode {
            kind: kind.to_string(),
            name: parsed.payload.n,
            description: parsed.payload.d,
            icon: parsed.payload.i,
            skills: parsed
                .payload
                .s
                .into_iter()
                .map(|skill| ShareSkill {
                    name: skill.n,
                    url: skill.u,
                    checksum: skill.c,
                    optional: skill.p,
                })
                .collect(),
        })
    }

    fn looks_like_share_code(&self, text: &str) -> bool {
        ss_skills::share_install::looks_like_share_code(text)
    }

    fn looks_like_repo_source(&self, text: &str) -> bool {
        ss_skills::source_resolver::looks_like_remote_source(text)
    }

    fn install_share_code(&self, parsed: &ParsedShareCode) -> Result<ImportDone, String> {
        let skills: Vec<ShareCodeSkill> = parsed
            .skills
            .iter()
            .map(|skill| ShareCodeSkill {
                n: skill.name.clone(),
                u: skill.url.clone(),
                c: skill.checksum.clone(),
                p: skill.optional,
            })
            .collect();
        let outcome = ss_skills::share_install::install_share_and_deck(
            parsed.kind == "deck",
            &parsed.name,
            parsed.description.clone(),
            parsed.icon.clone(),
            skills,
        )
        .map_err(error_text)?;
        Ok(import_done_from_summary(
            outcome.summary,
            outcome.deck == DeckAttach::NameTaken,
        ))
    }

    fn install_bundle(&self, path: &str) -> Result<ImportDone, String> {
        let fallback_name = i18n::t(self.locale, "importDeckBundleModal.deckBundle").to_string();
        let count_label = i18n::t(self.locale, "importDeckBundleModal.skillsCount").to_string();
        let outcome =
            ss_skills::skill_bundle::import_bundle_and_deck(path, &fallback_name, |count| {
                count_label.replace("{{count}}", &count.to_string())
            })
            .map_err(error_text)?;
        let (names, skipped) = match outcome.import {
            ss_skills::skill_bundle::AnyBundleImport::Single(result) => {
                (vec![result.name], Vec::new())
            }
            ss_skills::skill_bundle::AnyBundleImport::Multi(result) => {
                (result.skill_names, result.skipped)
            }
        };
        Ok(ImportDone {
            flavor: "bundle".to_string(),
            requested: names.len(),
            existing: Vec::new(),
            installed: names,
            skipped: skipped
                .into_iter()
                .map(|entry| SkippedEntry {
                    name: entry.name,
                    reason: entry.reason,
                })
                .collect(),
            name_taken: outcome.deck == DeckAttach::NameTaken,
        })
    }

    fn worker(&self, locale: Locale) -> Option<Box<dyn DeckImportBridge + Send>> {
        Some(Box::new(Self::new(locale)))
    }
}

/// 给一个 `SkillCardsPage` 装齐四个真实域桥。
///
/// `ShellView::new_bootstrapped` 在 `page.update(cx, |page, cx| { ... })` 里调：
/// `crate::pages::skill_cards::real_bridge::install_skill_cards_bridges(page);`
pub fn install_skill_cards_bridges(page: &mut SkillCardsPage) {
    let locale = page.locale();
    page.set_skill_bridge(Rc::new(RealSkillCardsBridge));
    page.set_create_bridge(Rc::new(RealCreateGroupBridge));
    page.set_share_bridge(Rc::new(RealDeckShareBridge));
    page.set_import_bridge(Rc::new(RealDeckImportBridge::new(locale)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_split_prefers_deck_sources_then_hub_remotes() {
        let members = ["alpha", "beta", "gamma", "delta"].map(String::from);
        let mut sources = BTreeMap::new();
        sources.insert(
            "alpha".to_owned(),
            "https://github.com/owner/alpha".to_owned(),
        );
        sources.insert("beta".to_owned(), String::new());
        sources.insert(
            "gamma".to_owned(),
            "https://github.com/deck/gamma".to_owned(),
        );
        let hub = vec![
            ("beta".to_owned(), "https://github.com/hub/beta".to_owned()),
            (
                "gamma".to_owned(),
                "https://github.com/hub/gamma".to_owned(),
            ),
            ("delta".to_owned(), String::new()),
        ];
        let (entries, local) = split_share_members(&members, &sources, &hub);
        let urls = entries
            .iter()
            .map(|entry| (entry.n.as_str(), entry.u.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            urls,
            vec![
                ("alpha", "https://github.com/owner/alpha"),
                ("beta", "https://github.com/hub/beta"),
                ("gamma", "https://github.com/deck/gamma"),
            ]
        );
        assert_eq!(local, 1, "delta stays local-only");
    }

    #[test]
    fn the_deck_code_round_trips_through_the_parser() {
        let payload = ShareCodePayload {
            n: "我的卡组".to_owned(),
            d: "deck description".to_owned(),
            i: "sparkle".to_owned(),
            s: vec![ShareCodeSkill {
                n: "alpha".to_owned(),
                u: "https://github.com/owner/alpha".to_owned(),
                c: None,
                p: None,
            }],
        };
        let code = ss_skills::share_install::encode_share_code(ShareCodeKind::Deck, &payload);
        assert!(code.starts_with("agd-"));
        let bridge = RealDeckImportBridge::new(Locale::ZhCn);
        let parsed = bridge
            .parse_share_code(&code)
            .expect("the paste side reads it back");
        assert_eq!(parsed.kind, "deck");
        assert_eq!(parsed.name, "我的卡组");
        assert_eq!(parsed.skills.len(), 1);
        assert_eq!(parsed.skills[0].url, "https://github.com/owner/alpha");
    }
}
