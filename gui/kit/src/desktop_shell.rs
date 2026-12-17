//! 桌面任务的窗口进度、取消操作和退出确认。

use std::fmt::Write as _;

use crate::nav::PageId;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub id: String,
    pub title: String,
    pub detail: Option<String>,
    pub fraction: Option<f64>,
    pub cancellable: bool,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowProgress {
    Indeterminate,
    Normal { value: f64 },
}

/// jobBoard → WindowProgress：无活跃任务 null；无任何 fraction → indeterminate；否则均值。
pub fn compute_window_progress(jobs: &[Job]) -> Option<WindowProgress> {
    let active: Vec<&Job> = jobs.iter().filter(|job| !job.done).collect();
    if active.is_empty() {
        return None;
    }
    let fractions: Vec<f64> = active
        .iter()
        .filter_map(|job| job.fraction)
        .filter(|value| value.is_finite())
        .collect();
    if fractions.is_empty() {
        return Some(WindowProgress::Indeterminate);
    }
    let avg = fractions.iter().map(|value| value.clamp(0.0, 1.0)).sum::<f64>()
        / fractions.len() as f64;
    Some(WindowProgress::Normal { value: (avg * 1000.0).round() / 1000.0 })
}

pub fn active_cancellable_jobs(jobs: &[Job]) -> Vec<&Job> {
    jobs.iter().filter(|job| !job.done && job.cancellable).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuitConfirmCopy {
    pub title: String,
    pub body: String,
    pub ok_text: String,
}

/// 退出确认弹窗的双语文案；preview 最多 3 项。
pub fn quit_confirm_copy(jobs: &[Job], lang: &str) -> QuitConfirmCopy {
    interrupt_copy(jobs, lang, &QUIT)
}

/// 「安装并重启」前的同一张确认卡：中断的是同样的任务，之后是重启，不是退出。
pub fn restart_confirm_copy(jobs: &[Job], lang: &str) -> QuitConfirmCopy {
    interrupt_copy(jobs, lang, &RESTART)
}

/// 一张「中断任务」确认卡的说法：正文首行、标题（一项 / 多项，`{}` 是项数）、确认键。
struct InterruptCopy {
    zh: [&'static str; 4],
    en: [&'static str; 4],
}

const QUIT: InterruptCopy = InterruptCopy {
    zh: [
        "立即退出将会中断以下正在执行的任务：",
        "取消进行中的任务并退出？",
        "取消 {} 项进行中的任务并退出？",
        "中止并退出",
    ],
    en: [
        "Quitting now will cancel the ongoing tasks below:",
        "Cancel active task and quit?",
        "Cancel {} active tasks and quit?",
        "Cancel & Quit",
    ],
};

const RESTART: InterruptCopy = InterruptCopy {
    zh: [
        "立即重启将会中断以下正在执行的任务：",
        "取消进行中的任务并重启？",
        "取消 {} 项进行中的任务并重启？",
        "中止并重启",
    ],
    en: [
        "Restarting now will cancel the ongoing tasks below:",
        "Cancel active task and restart?",
        "Cancel {} active tasks and restart?",
        "Cancel & Restart",
    ],
};

fn interrupt_copy(jobs: &[Job], lang: &str, copy: &InterruptCopy) -> QuitConfirmCopy {
    let en = lang == "en";
    let words = if en { copy.en } else { copy.zh };
    let mut preview: Vec<String> = jobs.iter().take(3).map(|job| format!("· {}", job.title)).collect();
    if jobs.len() > 3 {
        if en {
            preview.push(format!("· …and {} more", jobs.len() - 3));
        } else {
            preview.push(format!("· ……等共 {} 项任务", jobs.len()));
        }
    }
    let mut body = format!("{}\n", words[0]);
    for (index, line) in preview.iter().enumerate() {
        if index > 0 {
            body.push('\n');
        }
        let _ = write!(body, "{line}");
    }
    QuitConfirmCopy {
        title: if jobs.len() == 1 {
            words[1].to_string()
        } else {
            words[2].replace("{}", &jobs.len().to_string())
        },
        body,
        ok_text: words[3].to_string(),
    }
}

/// 全局唤起 / 收起账号额度下拉窗的系统级快捷键（macOS: ⌥⇧Q，Windows: Alt+Shift+Q）。
pub const GLOBAL_QUOTA_SHORTCUT: &str = "alt+shift+q";
/// 应用菜单重建的合并延迟。
pub const MENU_REFRESH_DELAY_MS: u64 = 180;
/// 回前台 resume 对账冷却。
pub const RESUME_SYNC_COOLDOWN_MS: u64 = 15_000;

/// 视图菜单的 6 个页快捷键。
pub const VIEW_MENU_SHORTCUTS: [(PageId, &str); 6] = [
    (PageId::MySkills, "mod+1"),
    (PageId::Marketplace, "mod+2"),
    (PageId::SkillCards, "mod+3"),
    (PageId::Projects, "mod+4"),
    (PageId::Mcp, "mod+5"),
    (PageId::Accounts, "mod+6"),
];

pub fn view_menu_target(shortcut: &str) -> Option<PageId> {
    VIEW_MENU_SHORTCUTS.iter().find(|(_, key)| *key == shortcut).map(|(page, _)| *page)
}

/// 菜单 checked：Marketplace 项在 publisher_detail 下仍打勾。
pub fn view_menu_checked(active: PageId, target: PageId) -> bool {
    active == target || (target == PageId::Marketplace && active == PageId::PublisherDetail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(title: &str, fraction: Option<f64>, done: bool, cancellable: bool) -> Job {
        Job { title: title.into(), fraction, done, cancellable, ..Default::default() }
    }

    #[test]
    fn window_progress_averages_fractions_or_is_indeterminate() {
        assert_eq!(compute_window_progress(&[]), None);
        assert_eq!(compute_window_progress(&[job("a", None, false, false)]), Some(WindowProgress::Indeterminate));
        let progress = compute_window_progress(&[
            job("a", Some(0.5), false, false),
            job("b", Some(1.0), false, false),
            job("done", Some(0.0), true, false),
        ]);
        assert_eq!(progress, Some(WindowProgress::Normal { value: 0.75 }));
        let clamped = compute_window_progress(&[job("a", Some(2.0), false, false)]);
        assert_eq!(clamped, Some(WindowProgress::Normal { value: 1.0 }));
    }

    #[test]
    fn active_cancellable_and_quit_copy_match_desktop_shell() {
        let jobs = vec![
            job("甲", None, false, true),
            job("乙", None, false, false),
            job("丙", None, true, true),
        ];
        assert_eq!(active_cancellable_jobs(&jobs).len(), 1);
        let one = quit_confirm_copy(&jobs[0..1], "zh-CN");
        assert_eq!(one.title, "取消进行中的任务并退出？");
        assert_eq!(one.ok_text, "中止并退出");
        assert!(one.body.contains("· 甲"));
        let four: Vec<Job> = (0..4).map(|i| job(&format!("t{i}"), None, false, true)).collect();
        let en = quit_confirm_copy(&four, "en");
        assert_eq!(en.title, "Cancel 4 active tasks and quit?");
        assert!(en.body.contains("· …and 1 more"));
    }
    #[test]
    fn view_menu_shortcuts_and_checked_match_desktop_shell() {
        assert_eq!(GLOBAL_QUOTA_SHORTCUT, "alt+shift+q");
        assert_eq!(view_menu_target("mod+1"), Some(PageId::MySkills));
        assert_eq!(view_menu_target("mod+6"), Some(PageId::Accounts));
        assert_eq!(view_menu_target("mod+7"), None);
        assert!(view_menu_checked(PageId::PublisherDetail, PageId::Marketplace));
        assert!(!view_menu_checked(PageId::Accounts, PageId::Marketplace));
    }

}
