//! Only cards intersecting the board's clip rectangle need a cache lookup or a fill.
use super::super::translate_queue::{
    BATCH_SIZE, MarketTranslateState, QueueDescriptionInput, QueueOutcome,
};
use super::*;
use std::collections::BTreeMap;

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
    pub(crate) fn reset_translations(&mut self, cx: &mut Context<Self>) {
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
            if let Some(text) = skill_blurb(skill) {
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

    pub(super) fn observe_description(
        &self,
        skill: &MarketSkill,
        cx: &Context<Self>,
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
        let page = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    if !bounds.intersects(&window.content_mask().bounds) {
                        return;
                    }
                    cx.defer(move |cx| {
                        // The repository view may be gone by the end of this frame.
                        page.update(cx, |page, cx| {
                            if page.cards.queue.prefs_epoch == epoch {
                                page.queue_card(name, source, localized, cx);
                            }
                        })
                        .ok();
                    });
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }

    fn queue_card(
        &mut self,
        name: String,
        source: String,
        localized: Option<String>,
        cx: &mut Context<Self>,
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

    fn schedule_cards(&mut self, cx: &mut Context<Self>) {
        if self.cards.scheduled
            || self.cards.queue.pending.is_empty()
            || self.cards.queue.session_rejected
        {
            return;
        }
        self.cards.scheduled = true;
        let epoch = self.cards.queue.prefs_epoch;
        cx.spawn(async move |page, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(24))
                .await;
            // Dropping a publisher repository also drops its translation queue.
            page.update(cx, |page, cx| {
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
                super::super::bridge::dispatch(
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
            })
            .ok();
        })
        .detach();
    }
}

use super::super::bridge::TranslationFillReport;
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
