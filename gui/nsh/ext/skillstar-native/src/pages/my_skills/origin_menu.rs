//! 来源/仓库菜单的标签、计数、
//! 可见性与滚动阈值。

use crate::i18n::{t, Locale};
use crate::pages::my_skills::filters::SourceFilter;

/// 含「全部仓库」一行在内，菜单最多能装 8 行，多则固定 280px 视口内滚。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub const ORIGIN_REPOS_VISIBLE: usize = 8;
pub const ORIGIN_REPOS_VIEW_H: f32 = 280.0;

/// `originCount`：计数口径 = toolbar 的 filtered_count（当前 scoped 数）。
pub fn origin_count(scoped_len: usize) -> usize {
    scoped_len
}

/// `repoLabel`：来源标签 + 可选 repo 后缀（` · repo`）。
pub fn repo_label(locale: Locale, filter: SourceFilter, repo: Option<&str>) -> String {
    let label = match filter {
        SourceFilter::All => t(locale, "toolbar.all"),
        SourceFilter::Hub => t(locale, "toolbar.hub"),
        SourceFilter::Local => t(locale, "toolbar.local"),
    };
    match repo {
        Some(repo) => format!("{label} · {repo}"),
        None => label.to_string(),
    }
}

/// 触发器激活态：来源筛选非 all 或 repo 筛选非空。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn origin_active(filter: SourceFilter, repo: Option<&str>) -> bool {
    filter != SourceFilter::All || repo.is_some()
}

/// `showRepos`：Local 时收起仓库区；无仓库且未筛选 repo 时也收起。
pub fn show_repos(filter: SourceFilter, repo_count: usize, repo: Option<&str>) -> bool {
    filter != SourceFilter::Local && !(repo_count == 0 && repo.is_none())
}

/// `scrollable`：仓库数 + 「全部仓库」行 > 8 才出固定视口滚动框。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn repos_scrollable(repo_count: usize) -> bool {
    repo_count + 1 > ORIGIN_REPOS_VISIBLE
}

/// `toggleFavoriteRepo`：favorites_locked 时不动；否则在集合里翻面。
pub fn toggle_favorite(favorites: &mut std::collections::BTreeSet<String>, locked: bool, repo: &str) {
    if locked {
        return;
    }
    if !favorites.remove(repo) {
        favorites.insert(repo.to_string());
    }
}

/// 重装一仓一跑：reinstalling_repo 非空时锁定其他行（自己行仍可转）。
pub fn reinstall_locked(reinstalling: Option<&str>, repo: &str) -> bool {
    reinstalling.is_some_and(|active| active != repo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_label_and_active_state() {
        assert_eq!(repo_label(Locale::En, SourceFilter::All, None), t(Locale::En, "toolbar.all"));
        assert_eq!(
            repo_label(Locale::En, SourceFilter::Hub, Some("owner/repo")),
            format!("{} · owner/repo", t(Locale::En, "toolbar.hub"))
        );
        assert!(!origin_active(SourceFilter::All, None));
        assert!(origin_active(SourceFilter::Local, None));
        assert!(origin_active(SourceFilter::All, Some("r")));
    }

    #[test]
    fn show_repos_and_scroll_threshold() {
        assert!(show_repos(SourceFilter::All, 1, None));
        assert!(!show_repos(SourceFilter::Local, 1, None));
        assert!(!show_repos(SourceFilter::All, 0, None));
        assert!(show_repos(SourceFilter::All, 0, Some("r")));
        assert!(!repos_scrollable(7));
        assert!(repos_scrollable(8));
        assert_eq!(ORIGIN_REPOS_VIEW_H, 280.0);
    }

    #[test]
    fn favorite_toggle_respects_lock_and_reinstall_lock() {
        let mut favorites = std::collections::BTreeSet::new();
        toggle_favorite(&mut favorites, false, "o/r");
        assert!(favorites.contains("o/r"));
        toggle_favorite(&mut favorites, true, "o/r");
        assert!(favorites.contains("o/r"));
        toggle_favorite(&mut favorites, false, "o/r");
        assert!(!favorites.contains("o/r"));
        assert!(reinstall_locked(Some("o/r"), "o/other"));
        assert!(!reinstall_locked(Some("o/r"), "o/r"));
        assert!(!reinstall_locked(None, "o/r"));
    }
}
