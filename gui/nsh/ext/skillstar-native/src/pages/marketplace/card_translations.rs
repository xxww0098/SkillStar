//! 只有看得见的卡才查缓存或排队补译。
//!
//! Kit 用 canvas + content_mask 判断卡片与视口相交；nsh 的长列表只有视口附近的行
//! 才建元素，卡面的布局回调等价于「这张卡此刻可见」。这里是市场页自己的卡面翻译
//! 簿记（[`CardTranslations`]），与技能库页将来要搬的同名机制可能重复——两边的
//! 数据来源和排队的时机不同，先各放各的。

use std::collections::BTreeMap;

use nsh_core::prelude::*;

use super::bridge::TranslationFillReport;
use super::translate_queue::{
    BATCH_SIZE, MarketTranslateState, QueueDescriptionInput, QueueOutcome,
};
use super::types::MarketSkill;
use super::view::MarketplacePage;
use crate::i18n::Locale;
use crate::page::Cx;
use crate::pages::marketplace::market_strings::mt;

#[derive(Default)]
pub(super) struct CardTranslations {
    pub(super) queue: MarketTranslateState,
    pub(super) choices: BTreeMap<String, bool>,
    observed: BTreeMap<String, String>,
    enabled: Option<bool>,
    blocked: Option<bool>,
    scheduled: bool,
}

impl MarketplacePage {
    pub(crate) fn reset_translations(&mut self, cx: &Cx<Self>) {
        self.cards.queue.on_prefs_changed();
        self.cards.choices.clear();
        self.cards.observed.clear();
        self.cards.enabled = None;
        self.cards.blocked = None;
        self.cards.scheduled = false;
        self.translate.on_prefs_changed();
        cx.notify();
    }

    pub(super) fn card_blurb(&self, skill: &MarketSkill) -> String {
        if self.cards.choices.get(&skill.name).copied().unwrap_or(true) {
            if let Some(text) = self.cards.queue.translated_text(&skill.description) {
                return text;
            }
            if let Some(text) = crate::pages::marketplace::types::skill_blurb(skill) {
                return text;
            }
        }
        let text = skill.description.trim();
        if text.is_empty() {
            mt(self.locale, "skillCard.noDescription")
        } else {
            text.to_string()
        }
    }

    /// 卡面叠一层布局探针：卡被布局到（＝可见行建出来了）就把描述排进补译队列。
    pub(super) fn observe_description(
        &self,
        skill: &MarketSkill,
        cx: &Cx<Self>,
    ) -> Option<AnyElement> {
        let source = skill.description.trim();
        if self.bridge.is_none()
            || source.is_empty()
            || self
                .cards
                .observed
                .get(&skill.name)
                .is_some_and(|seen| seen == source)
        {
            return None;
        }
        let epoch = self.cards.queue.prefs_epoch;
        let name = skill.name.clone();
        let source = source.to_owned();
        let localized = skill.localized_description.clone();
        Some(
            view()
                .absolute()
                .inset_0()
                .on_layout(cx.listener(move |page, cx, _bounds: &Bounds<Points>| {
                    // The repository view may be gone by the end of this frame.
                    if page.cards.queue.prefs_epoch == epoch {
                        page.queue_card(name.clone(), source.clone(), localized.clone(), cx);
                    }
                }))
                .into_element(),
        )
    }

    fn queue_card(
        &mut self,
        name: String,
        source: String,
        localized: Option<String>,
        cx: &Cx<Self>,
    ) {
        let Some(bridge) = self.bridge.as_ref() else {
            return;
        };
        if self
            .cards
            .observed
            .insert(name.clone(), source.clone())
            .as_ref()
            == Some(&source)
        {
            return;
        }
        let enabled = *self
            .cards
            .enabled
            .get_or_insert_with(|| bridge.descriptions_enabled());
        let choice = bridge.description_choice(&name);
        let show = choice.unwrap_or(enabled && self.locale == Locale::ZhCn);
        self.cards.choices.insert(name, show);
        if !show {
            if localized.is_some() || self.cards.queue.cache.contains_key(&source) {
                cx.notify();
            }
            return;
        }
        if localized.as_deref().is_some_and(|s| !s.trim().is_empty())
            || self.translate.inflight.contains(&source)
        {
            return;
        }
        let hit = bridge.translation_lookup(&source);
        let blocked = *self
            .cards
            .blocked
            .get_or_insert_with(|| bridge.descriptions_blocked());
        let outcome = self.cards.queue.queue_description(QueueDescriptionInput {
            description: &source,
            localized_description: None,
            zh_locale: self.locale == Locale::ZhCn || choice == Some(true),
            descriptions_enabled: show,
            blocked,
            lookup_hit: hit.as_deref(),
            needs_translation: bridge.needs_translation(&source),
        });
        match outcome {
            QueueOutcome::WarmHit => cx.notify(),
            QueueOutcome::Queued => self.schedule_cards(cx),
            QueueOutcome::Skipped => {}
        }
    }

    fn schedule_cards(&mut self, cx: &Cx<Self>) {
        if self.cards.scheduled
            || self.cards.queue.pending.is_empty()
            || self.cards.queue.session_rejected
        {
            return;
        }
        self.cards.scheduled = true;
        let epoch = self.cards.queue.prefs_epoch;
        cx.spawn_with(|cx| async move {
            timer(std::time::Duration::from_millis(24)).await;
            // Dropping a publisher repository also drops its translation queue.
            cx.with(|page, cx| {
                if page.cards.queue.prefs_epoch != epoch {
                    return;
                }
                let Some(bridge) = page.bridge.clone() else {
                    return;
                };
                let batch = page.cards.queue.take_batch(BATCH_SIZE);
                if batch.is_empty() {
                    page.cards.scheduled = false;
                    return;
                }
                let request = batch.clone();
                super::bridge::dispatch(
                    page,
                    bridge.as_ref(),
                    cx,
                    move |worker| worker.fill_descriptions(&request),
                    move |page, result, cx| {
                        if page.cards.finish(epoch, &batch, result) {
                            page.schedule_cards(cx);
                        }
                    },
                );
            });
        });
    }
}

impl CardTranslations {
    fn finish(
        &mut self,
        epoch: u64,
        batch: &[String],
        result: Result<TranslationFillReport, String>,
    ) -> bool {
        if self.queue.prefs_epoch != epoch {
            return false;
        }
        self.scheduled = false;
        match result {
            Ok(report) => {
                self.queue
                    .complete_batch(batch, &report.done, report.rejection.is_some());
            }
            Err(error) => {
                self.queue.complete_batch(batch, &[], false);
                eprintln!("Marketplace translation failed: {error}");
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{CardTranslations, TranslationFillReport};

    #[test]
    fn stale_reply_cannot_replace_a_new_translation_or_clear_the_next_job() {
        let mut cards = CardTranslations::default();
        let epoch = cards.queue.prefs_epoch;
        cards.queue.on_prefs_changed();
        cards.queue.cache.insert("source".into(), "new".into());
        cards.scheduled = true;
        let stale = TranslationFillReport {
            done: vec![("source".into(), "old".into())],
            rejection: Some(Default::default()),
        };
        assert!(!cards.finish(epoch, &["source".into()], Ok(stale)));
        assert_eq!(
            cards.queue.translated_text("source").as_deref(),
            Some("new")
        );
        assert!(cards.scheduled);
        assert!(!cards.queue.session_rejected);
    }
}
