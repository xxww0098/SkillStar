//! 同一窗口的市场和发布者共用安装锁与慢任务提示。
use super::market_strings::mt;
use crate::{
    i18n::{Locale, tf},
    theme::{ThemeMode, Token},
};
use gpui_kit::{TestSupportExt as _, *};
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Job {
    Install(String),
    Snapshot,
    Publisher,
}
#[derive(Default)]
struct Pending {
    epoch: u64,
    phase: bool,
    slow: bool,
    uninstall: bool,
}
#[derive(Default)]
pub(crate) struct Jobs {
    serial: u64,
    entries: BTreeMap<Job, Pending>,
}

pub(super) struct Ticket {
    jobs: Entity<Jobs>,
    job: Job,
    epoch: u64,
}

impl Jobs {
    pub(super) fn begin(
        &mut self,
        job: Job,
        uninstall: bool,
        cx: &mut Context<Self>,
    ) -> Option<Ticket> {
        if self.entries.contains_key(&job) {
            return None;
        }
        self.serial = self.serial.wrapping_add(1);
        let epoch = self.serial;
        let show_phase = !uninstall && matches!(job, Job::Install(_));
        self.entries.insert(
            job.clone(),
            Pending {
                epoch,
                uninstall,
                ..Default::default()
            },
        );
        let key = job.clone();
        cx.spawn(async move |jobs, cx| {
            for (delay, slow) in [(3, false), (7, true)] {
                cx.background_executor()
                    .timer(Duration::from_secs(delay))
                    .await;
                if !slow && !show_phase {
                    continue;
                }
                let Some(owner) = jobs.upgrade() else { return };
                if !owner.update(cx, |jobs, cx| {
                    let Some(item) = jobs
                        .entries
                        .get_mut(&key)
                        .filter(|item| item.epoch == epoch)
                    else {
                        return false;
                    };
                    if slow {
                        item.slow = true
                    } else {
                        item.phase = true
                    }
                    cx.notify();
                    true
                }) {
                    return;
                }
            }
        })
        .detach();
        cx.notify();
        Some(Ticket {
            jobs: cx.entity(),
            job,
            epoch,
        })
    }
    pub(super) fn active(&self, name: &str) -> bool {
        self.entries.contains_key(&Job::Install(name.to_owned()))
    }
    pub(super) fn phase(&self, name: &str) -> bool {
        self.entries
            .get(&Job::Install(name.to_owned()))
            .is_some_and(|j| j.phase)
    }
    pub(crate) fn has_slow_job(&self) -> bool {
        self.entries.values().any(|job| job.slow && !job.uninstall)
    }

    pub(crate) fn corner(&self, m: ThemeMode, l: Locale, cx: &App) -> Option<AnyElement> {
        if !self.has_slow_job() {
            return None;
        }
        let mut rows = div()
            .id("market-jobs")
            .w(px(320.))
            .max_h(px(162.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .occlude()
            .rounded(px(16.))
            .p(px(12.))
            .gap(px(8.))
            .shadow_lg()
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .text_color(Token::Fg.color(m))
            .text_size(px(12.));
        for (job, pending) in &self.entries {
            if !pending.slow || pending.uninstall {
                continue;
            }
            let title = match job {
                Job::Install(name) => tf(l, "wait.installing", &[("name", name)]),
                Job::Snapshot | Job::Publisher => mt(l, "marketplace.refreshingSnapshot"),
            };
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(crate::icons::spin(
                        format!("market-slow-{}", pending.epoch),
                        "loader",
                        15.,
                        Token::Accent.color(m),
                        cx,
                    ))
                    .child(div().flex_1().min_w(px(0.)).truncate().child(title)),
            );
        }
        Some(rows.test_support().into_any_element())
    }
}
impl Ticket {
    pub(super) fn finish(self, cx: &mut App) {
        self.jobs.update(cx, |jobs, cx| {
            if jobs
                .entries
                .get(&self.job)
                .is_some_and(|entry| entry.epoch == self.epoch)
            {
                jobs.entries.remove(&self.job);
                cx.notify();
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Job, Jobs, Locale, ThemeMode};
    use gpui_kit::{AppContext, TestAppContext};
    fn tick(cx: &mut TestAppContext, ms: u64) {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }
    #[gpui_kit::test]
    fn retry_uses_its_own_deadline_and_clears_the_corner(cx: &mut TestAppContext) {
        let jobs = cx.new(|_| Jobs::default());
        let install = Job::Install("sample".to_owned());
        let begin =
            |cx: &mut TestAppContext| jobs.update(cx, |j, cx| j.begin(install.clone(), false, cx));
        let first = begin(cx).unwrap();
        assert!(begin(cx).is_none());
        tick(cx, 2000);
        cx.update(|cx| first.finish(cx));
        let next = begin(cx).unwrap();
        tick(cx, 2999);
        cx.update(|cx| assert!(!jobs.read(cx).phase("sample")));
        tick(cx, 1);
        cx.update(|cx| assert!(jobs.read(cx).phase("sample")));
        let corner = |cx: &mut TestAppContext| {
            cx.update(|cx| {
                jobs.read(cx)
                    .corner(ThemeMode::Current, Locale::ZhCn, cx)
                    .is_some()
            })
        };
        tick(cx, 6999);
        assert!(!corner(cx));
        tick(cx, 1);
        assert!(corner(cx));
        cx.update(|cx| next.finish(cx));
        assert!(!corner(cx));
        cx.update(|cx| assert!(!jobs.read(cx).active("sample")));
    }
    #[gpui_kit::test]
    fn slow_snapshot_is_independent_of_uninstall(cx: &mut TestAppContext) {
        let jobs = cx.new(|_| Jobs::default());
        let snapshot = jobs
            .update(cx, |j, cx| j.begin(Job::Publisher, false, cx))
            .unwrap();
        let update = jobs
            .update(cx, |j, cx| j.begin(Job::Install("sample".into()), true, cx))
            .unwrap();
        tick(cx, 3000);
        tick(cx, 7000);
        cx.update(|cx| {
            assert!(!jobs.read(cx).phase("sample"));
            assert!(
                jobs.read(cx)
                    .corner(ThemeMode::Paper, Locale::En, cx)
                    .is_some()
            );
            snapshot.finish(cx);
            assert!(
                jobs.read(cx)
                    .corner(ThemeMode::Paper, Locale::En, cx)
                    .is_none()
            );
            update.finish(cx);
        });
    }
}
