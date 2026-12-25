//! 同一窗口的市场和发布者共用安装锁与慢任务提示。
//!
//! 任务簿记是纯状态（[`Jobs`]），两页共享一份 `Rc<RefCell<Jobs>>`：谁开始安装谁拿着票，
//! 3s / 7s 的计时任务起在开始它的那个页面的上下文里（同 [`crate::page::Cx::spawn_with`]），
//! 到点改簿记并让那一页重画。没赶上同页重画的另一个页面（比如发布者详情里的下钻板面），
//! 下一次它自己重画、或 [`crate::shell::PageHost::set_active`] 时读到的是新簿记。

use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};

use nsh_core::prelude::*;

use crate::{
    i18n::{Locale, tf},
    page::Cx,
};

use super::market_strings::mt;

/// 两页共享的任务簿记。
pub(crate) type SharedJobs = Rc<RefCell<Jobs>>;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Job {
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

/// 一张任务票：开始时发给调用方，收尾时按代数销账（旧票收不掉后来重开的同名任务）。
#[derive(Clone)]
pub(crate) struct Ticket {
    pub(crate) job: Job,
    epoch: u64,
}

impl Jobs {
    /// 占住一个任务位；同名任务已在跑时返回 `None`（安装锁）。只改簿记，不起计时——
    /// 计时需要页面上下文，走 [`begin_job`]。
    pub(crate) fn begin(&mut self, job: Job, uninstall: bool) -> Option<Ticket> {
        if self.entries.contains_key(&job) {
            return None;
        }
        self.serial = self.serial.wrapping_add(1);
        let epoch = self.serial;
        self.entries.insert(
            job.clone(),
            Pending {
                epoch,
                uninstall,
                ..Default::default()
            },
        );
        Some(Ticket { job, epoch })
    }

    /// 3s 计时到点：安装类任务亮出阶段句（卸载不亮）。同代才生效；亮过了不重复改。
    fn advance_phase(&mut self, job: &Job, epoch: u64) -> bool {
        if !matches!(job, Job::Install(_)) {
            return false;
        }
        let Some(item) = self
            .entries
            .get_mut(job)
            .filter(|item| item.epoch == epoch && !item.uninstall)
        else {
            return false;
        };
        if item.phase {
            return false;
        }
        item.phase = true;
        true
    }

    /// 7s 计时到点：亮出慢任务卡。
    fn advance_slow(&mut self, job: &Job, epoch: u64) -> bool {
        let Some(item) = self
            .entries
            .get_mut(job)
            .filter(|item| item.epoch == epoch)
        else {
            return false;
        };
        if item.slow {
            return false;
        }
        item.slow = true;
        true
    }

    /// 收尾：同代的票才销账。
    pub(crate) fn finish(&mut self, ticket: &Ticket) {
        if self
            .entries
            .get(&ticket.job)
            .is_some_and(|entry| entry.epoch == ticket.epoch)
        {
            self.entries.remove(&ticket.job);
        }
    }

    pub(super) fn has_installations(&self) -> bool {
        self.entries.keys().any(|job| matches!(job, Job::Install(_)))
    }

    pub(crate) fn active(&self, name: &str) -> bool {
        self.entries.contains_key(&Job::Install(name.to_owned()))
    }
    pub(crate) fn phase(&self, name: &str) -> bool {
        self.entries
            .get(&Job::Install(name.to_owned()))
            .is_some_and(|j| j.phase)
    }
    pub(crate) fn has_slow_job(&self) -> bool {
        self.entries.values().any(|job| job.slow && !job.uninstall)
    }

    /// 慢任务卡的行：(代数, 标题)，按簿记顺序。卸载不进卡。
    pub(crate) fn slow_rows(&self, locale: Locale) -> Vec<(u64, String)> {
        self.entries
            .iter()
            .filter(|(_, pending)| pending.slow && !pending.uninstall)
            .map(|(job, pending)| {
                let epoch = pending.epoch;
                let title = match job {
                    Job::Install(name) => tf(locale, "wait.installing", &[("name", name)]),
                    Job::Snapshot | Job::Publisher => mt(locale, "marketplace.refreshingSnapshot"),
                };
                (epoch, title)
            })
            .collect()
    }

    /// 交给壳的桌面任务（窗口进度条看）：市场任务都量不出进度，也取消不了。
    pub(crate) fn desktop_jobs(&self, locale: Locale) -> Vec<crate::desktop_shell::Job> {
        self.entries
            .keys()
            .map(|job| crate::desktop_shell::Job {
                id: match job {
                    Job::Install(name) => format!("market-install-{name}"),
                    Job::Snapshot => "market-snapshot".into(),
                    Job::Publisher => "market-publisher".into(),
                },
                title: match job {
                    Job::Install(name) => tf(locale, "wait.installing", &[("name", name)]),
                    Job::Snapshot | Job::Publisher => mt(locale, "marketplace.refreshingSnapshot"),
                },
                detail: None,
                fraction: None,
                cancellable: false,
                done: false,
            })
            .collect()
    }
}

/// 在页面上开始一个任务：占位、起 3s / 7s 的计时（阶段句、慢任务卡），然后重画。
/// 任务不可取消：退出确认里不会出现中断它们的问题（和 Kit 一致）。
pub(crate) fn begin_job<P: 'static>(
    jobs: &SharedJobs,
    job: Job,
    uninstall: bool,
    cx: &Cx<P>,
) -> Option<Ticket> {
    let show_phase = !uninstall && matches!(job, Job::Install(_));
    let ticket = jobs.borrow_mut().begin(job, uninstall)?;
    let tracker = jobs.clone();
    let watch = ticket.clone();
    cx.spawn_with(|cx| async move {
        for (delay, slow) in [(3, false), (7, true)] {
            timer(Duration::from_secs(delay)).await;
            if !slow && !show_phase {
                continue;
            }
            let changed = if slow {
                tracker.borrow_mut().advance_slow(&watch.job, watch.epoch)
            } else {
                tracker.borrow_mut().advance_phase(&watch.job, watch.epoch)
            };
            if changed {
                cx.notify();
            }
        }
    });
    cx.notify();
    Some(ticket)
}

/// 在页面上收掉一张票。
pub(crate) fn finish_job<P: 'static>(jobs: &SharedJobs, ticket: &Ticket, cx: &Cx<P>) {
    jobs.borrow_mut().finish(ticket);
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::{Job, Jobs};

    fn install(name: &str) -> Job {
        Job::Install(name.to_owned())
    }

    /// 安装锁：同名任务占住后第二个 begin 失败；收掉才能再开，重开的票收不掉旧的。
    #[test]
    fn the_install_lock_holds_one_job_per_key_and_tickets_expire() {
        let mut jobs = Jobs::default();
        let first = jobs.begin(install("sample"), false).expect("first begin");
        assert!(jobs.begin(install("sample"), false).is_none());
        assert!(jobs.active("sample"));
        assert!(jobs.has_installations());
        assert!(!jobs.phase("sample"));
        assert!(jobs.advance_phase(&install("sample"), first.epoch));
        assert!(jobs.phase("sample"));

        jobs.finish(&first);
        assert!(!jobs.active("sample"));
        assert!(!jobs.has_installations());
        let second = jobs.begin(install("sample"), false).expect("reopened");
        // 旧票的计时到点只影响同代任务。
        assert!(!jobs.advance_phase(&install("sample"), first.epoch));
        assert!(jobs.advance_phase(&install("sample"), second.epoch));
        jobs.finish(&first);
        assert!(jobs.active("sample"), "the stale ticket must not clear the new job");
        jobs.finish(&second);
        assert!(!jobs.active("sample"));
    }

    /// 阶段句只亮给安装（卸载不亮），慢任务卡把卸载排除在外。
    #[test]
    fn phase_belongs_to_installs_and_slow_rows_skip_uninstalls() {
        let mut jobs = Jobs::default();
        let snapshot = jobs.begin(Job::Snapshot, false).expect("snapshot");
        let uninstall = jobs.begin(install("sample"), true).expect("uninstall");
        // 阶段句只属于安装：非安装任务与卸载都不亮。
        assert!(
            !jobs.advance_phase(&Job::Snapshot, snapshot.epoch),
            "non-install jobs skip phase"
        );
        assert!(!jobs.advance_phase(&install("sample"), uninstall.epoch));
        let plain = jobs.begin(install("plain"), false).expect("install");
        assert!(jobs.advance_phase(&install("plain"), plain.epoch));
        assert!(!jobs.has_slow_job());

        assert!(jobs.advance_slow(&Job::Snapshot, snapshot.epoch));
        assert!(jobs.advance_slow(&install("sample"), uninstall.epoch));
        assert!(jobs.has_slow_job());
        // 卸载的慢任务不进卡。
        assert_eq!(
            jobs.slow_rows(crate::i18n::Locale::En),
            [(snapshot.epoch, "Refreshing snapshot...".to_owned())]
        );

        jobs.finish(&uninstall);
        // 快照的慢任务卡不受卸载收尾影响。
        assert!(jobs.has_slow_job());
    }
}
