//! skill_cards 的域桥 trait —— 对位 TS 侧的四个 facade：SkillCards / CreateGroupBridge /
//! SkillCardsShare / SkillCardsImport。
//!
//! 页面只依赖这些 trait（测试注入假桥）；真实宿主由 real_bridge 提供可送到后台线程的实现。

use crate::pages::skill_cards::create_group_logic::DeckSkillRow;
use crate::pages::skill_cards::create_group_state::CommitPayload;
use crate::pages::skill_cards::deck_import_state::{ImportDone, ParsedShareCode};
use crate::pages::skill_cards::deck_query::{DeckSnapshot, LinkReport};
use crate::pages::skill_cards::share_sheet_state::{ShareCodeOutcome, ShareDeck};

/// `SkillCards` facade：快照、卡组级 toggle、复制与删除。
pub trait SkillCardsBridge {
    fn worker(&self) -> Option<Box<dyn SkillCardsBridge + Send>> {
        None
    }
    fn snapshot(&self) -> Result<DeckSnapshot, String>;
    fn toggle_deck_agent(
        &self,
        deck_id: &str,
        agent_id: &str,
        enable: bool,
    ) -> Result<LinkReport, String>;
    fn link_all(&self, deck_id: &str) -> Result<LinkReport, String>;
    fn duplicate_deck(&self, deck_id: &str) -> Result<(), String>;
    fn delete_deck(&self, deck_id: &str) -> Result<(), String>;
}

/// `CreateGroupBridge`：候选成员 / 重名表 / 提交。
pub trait CreateGroupBridge {
    fn worker(&self) -> Option<Box<dyn CreateGroupBridge + Send>> {
        None
    }
    fn installed_skill_rows(&self) -> Result<Vec<DeckSkillRow>, String>;
    fn existing_deck_names(&self, exclude_id: Option<&str>) -> Result<Vec<String>, String>;
    fn commit_deck(&self, payload: CommitPayload) -> Result<(), String>;
}

/// `SkillCardsShare`：分享码、导出、在文件管理器里显示。
pub trait DeckShareBridge {
    fn worker(&self) -> Option<Box<dyn DeckShareBridge + Send>> {
        None
    }
    fn build_deck_share_code(&self, deck: &ShareDeck) -> Result<ShareCodeOutcome, String>;
    fn export_deck_bundle(&self, deck: &ShareDeck, out_dir: Option<&str>)
    -> Result<String, String>;
    fn reveal_in_file_manager(&self, folder: &str) -> Result<(), String>;
}

/// `SkillCardsImport`：分享码解析 / 外形判定 / 两种安装 / 选文件。
pub trait DeckImportBridge {
    fn parse_share_code(&self, text: &str) -> Result<ParsedShareCode, String>;
    fn looks_like_share_code(&self, text: &str) -> bool;
    fn looks_like_repo_source(&self, text: &str) -> bool;
    fn install_share_code(&self, parsed: &ParsedShareCode) -> Result<ImportDone, String>;
    fn install_bundle(&self, path: &str) -> Result<ImportDone, String>;
    fn worker(&self, _locale: crate::i18n::Locale) -> Option<Box<dyn DeckImportBridge + Send>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct FakePage {
        toggles: Rc<RefCell<Vec<(String, String, bool)>>>,
    }

    impl SkillCardsBridge for FakePage {
        fn snapshot(&self) -> Result<DeckSnapshot, String> {
            Ok(DeckSnapshot::default())
        }
        fn toggle_deck_agent(
            &self,
            deck_id: &str,
            agent_id: &str,
            enable: bool,
        ) -> Result<LinkReport, String> {
            self.toggles
                .borrow_mut()
                .push((deck_id.to_string(), agent_id.to_string(), enable));
            Ok(LinkReport::default())
        }
        fn link_all(&self, _: &str) -> Result<LinkReport, String> {
            Ok(LinkReport::default())
        }
        fn duplicate_deck(&self, _deck_id: &str) -> Result<(), String> {
            Ok(())
        }
        fn delete_deck(&self, _deck_id: &str) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn the_page_bridge_records_toggle_arguments() {
        let fake = FakePage::default();
        let _ = fake.snapshot();
        fake.toggle_deck_agent("d", "codex", true).unwrap();
        assert_eq!(
            fake.toggles.borrow().as_slice(),
            &[("d".to_string(), "codex".to_string(), true)]
        );
    }

    struct FakeCreate {
        payloads: Rc<RefCell<Vec<CommitPayload>>>,
    }

    impl CreateGroupBridge for FakeCreate {
        fn installed_skill_rows(&self) -> Result<Vec<DeckSkillRow>, String> {
            Ok(Vec::new())
        }
        fn existing_deck_names(&self, _exclude_id: Option<&str>) -> Result<Vec<String>, String> {
            Ok(vec!["taken".into()])
        }
        fn commit_deck(&self, payload: CommitPayload) -> Result<(), String> {
            self.payloads.borrow_mut().push(payload);
            Ok(())
        }
    }

    #[test]
    fn the_create_group_bridge_receives_the_commit_payload() {
        let payloads = Rc::new(RefCell::new(Vec::new()));
        let fake = FakeCreate {
            payloads: payloads.clone(),
        };
        assert_eq!(
            fake.existing_deck_names(None).unwrap(),
            vec!["taken".to_string()]
        );
        fake.commit_deck(CommitPayload {
            name: "n".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(payloads.borrow().len(), 1);
    }
}
