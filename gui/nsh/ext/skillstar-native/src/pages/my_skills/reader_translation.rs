use nsh_core::prelude::*;

use super::{
    reader_blocks::split_markdown,
    reader_strings::reader_rejection_message,
    residual_actions::DrawerTranslationReport,
    skill_reader_state::{ReaderPhase, ScheduleInputs, prose_sources, schedule_prose_batch},
    view::{MySkillsPage, PageCx},
};

impl MySkillsPage {
    pub(crate) fn prepare_reader(&mut self, cx: &PageCx) {
        if self.reader_open.is_none() || !matches!(self.reader_phase, ReaderPhase::Ready { .. }) {
            return;
        }
        let Some(actions) = self.residual_actions.clone() else {
            return;
        };
        self.reader_epoch += 1;
        self.reader_lookup.clear();
        self.reader_failed.clear();
        self.reader_inflight.clear();
        self.reader_rejection = false;
        self.reader_config_error = false;
        self.reader_notice = None;
        self.reader_blocked = actions.descriptions_blocked();
        match actions.reader_prefs() {
            Ok(prefs) => {
                self.reader_show_translation = prefs.enabled;
                self.reader_display_mode = prefs.display_mode;
                self.reader_style.apply_theme(&prefs.theme);
                if prefs.display_mode == ss_core::translation::ReaderDisplayMode::Replace {
                    self.reader_style.close();
                }
            }
            Err(error) => {
                self.reader_show_translation = false;
                self.reader_display_mode = ss_core::translation::ReaderDisplayMode::default();
                self.reader_notice = Some(error);
            }
        }
        let sources = prose_sources(&split_markdown(self.reader_phase.markdown()));
        self.reader_needs = sources
            .iter()
            .map(|source| {
                let source = source.trim();
                if let Some(hit) = actions
                    .description_lookup(source)
                    .filter(|s| !s.trim().is_empty())
                {
                    self.reader_lookup.insert(source.to_owned(), hit);
                }
                actions.needs_translation(source)
            })
            .collect();
        self.translate_reader(cx);
        cx.notify();
    }

    pub(super) fn translate_reader(&mut self, cx: &PageCx) {
        if !self.reader_show_translation
            || self.reader_open.is_none()
            || !self.reader_inflight.is_empty()
        {
            return;
        }
        let Some(actions) = self.residual_actions.clone() else {
            return;
        };
        let sources = prose_sources(&split_markdown(self.reader_phase.markdown()));
        let batch = schedule_prose_batch(
            &ScheduleInputs {
                sources: &sources,
                needs: Some(&self.reader_needs),
                blocked: self.reader_blocked,
                rejection: self.reader_rejection,
                cached: &self.reader_lookup.keys().cloned().collect(),
                failed: &self.reader_failed,
                inflight: &self.reader_inflight,
            },
            &|text| actions.needs_translation(text),
        );
        if batch.is_empty() {
            return;
        }
        // Absorb entries written to disk cache after `prepare_reader` checked it
        // (e.g., by a concurrent card/epoch task) so retrying never loops.
        let mut absorbed = false;
        let mut to_fetch = Vec::new();
        for source in batch {
            if let Some(hit) = actions
                .description_lookup(&source)
                .filter(|s| !s.trim().is_empty())
            {
                self.reader_failed.remove(&source);
                self.reader_lookup.insert(source, hit);
                absorbed = true;
            } else {
                to_fetch.push(source);
            }
        }
        if to_fetch.is_empty() {
            if absorbed {
                cx.spawn_with(|cx| async move {
                    next_frame().await;
                    cx.with(|page, cx| page.translate_reader(cx));
                });
                cx.notify();
            }
            return;
        }
        let batch = to_fetch;
        self.reader_inflight.extend(batch.iter().cloned());
        let epoch = self.reader_epoch;
        let finish = move |page: &mut Self,
                           result: Result<DrawerTranslationReport, String>,
                           cx: &PageCx| {
            if epoch != page.reader_epoch || page.reader_open.is_none() {
                return;
            }
            let batch = std::mem::take(&mut page.reader_inflight);
            match result {
                Ok(report) => {
                    for (source, text) in report.done {
                        if batch.contains(source.trim()) && !text.trim().is_empty() {
                            page.reader_lookup.insert(source.trim().into(), text);
                        }
                    }
                    if let Some(reason) = report.rejection {
                        page.reader_rejection = true;
                        page.reader_notice = Some(reader_rejection_message(
                            page.locale,
                            &reason.model,
                            &reason.detail,
                        ));
                    }
                }
                Err(error) => {
                    page.reader_notice = Some(error);
                }
            }
            page.reader_failed.extend(
                batch
                    .into_iter()
                    .filter(|source| !page.reader_lookup.contains_key(source)),
            );
            // Defer the next chunk so a synchronous adapter never recurses on a long document
            // (nsh：下一帧再续；页面可能已关——句柄还在，`translate_reader` 自己看 epoch）。
            cx.spawn_with(|cx| async move {
                next_frame().await;
                cx.with(|page, cx| page.translate_reader(cx));
            });
            cx.notify();
        };
        if let Some(worker) = actions.worker() {
            crate::domain_task::run(cx, move || worker.fill_descriptions(&batch), finish);
        } else {
            finish(self, actions.fill_descriptions(&batch), cx);
        }
    }
}
