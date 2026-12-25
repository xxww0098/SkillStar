//! Sidebar 的 GitHub 登录入口：连接摘要、文案与域桥（视图在 [`super::sidebar_github_view`]，
//! 点击处理在 [`super::github_entry_actions`]）。
//!
//! 原 Kit 把它放在壳的顶层（`sidebar_github.rs`）是因为壳的侧栏直接画它；
//! nsh 的壳只经 [`crate::shell::PageHost::sidebar_entry`] 认页面，这里归技能页自己。
//! 摘要（state / login / polling / userCode）→ 文案与 tip；connected 时出
//! `sidebar-github-refresh` / `sidebar-github-logout` 两个小动作。

use crate::i18n::Locale;
use std::sync::OnceLock;


/// Sidebar 与外部入口共享的 GitHub 连接摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubAuthSummary {
    pub state: String,
    pub login: Option<String>,
    pub polling: bool,
    pub user_code: Option<String>,
}

impl Default for GitHubAuthSummary {
    fn default() -> Self {
        Self {
            state: "unknown".into(),
            login: None,
            polling: false,
            user_code: None,
        }
    }
}

/// 入口的文案与 tip（`labelFor`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubEntryLabel {
    pub text: String,
    pub tip: String,
}

/// `labelFor`：polling / connected / expired / 未登录 四态。
pub fn github_entry_label(summary: &GitHubAuthSummary, locale: Locale) -> GitHubEntryLabel {
    let zh = matches!(locale, Locale::ZhCn);
    if summary.polling {
        let text = if zh { "等待授权" } else { "Authorizing…" }.to_string();
        let tip = match &summary.user_code {
            Some(code) if zh => format!("等待 GitHub 授权 ({code})，点击查看"),
            Some(code) => format!("Waiting for GitHub authorization ({code})"),
            None => text.clone(),
        };
        return GitHubEntryLabel { text, tip };
    }
    if summary.state == "connected" {
        let login = summary.login.as_deref().unwrap_or("").trim();
        let handle = if login.is_empty() {
            "GitHub".to_string()
        } else {
            format!("@{login}")
        };
        let tip = if zh {
            format!("{handle} · 点击打开共享频道")
        } else {
            format!("{handle} · Open shared channels")
        };
        return GitHubEntryLabel { text: handle, tip };
    }
    if summary.state == "expired" {
        let text = if zh { "已过期" } else { "Expired" }.to_string();
        let tip = if zh {
            "GitHub 会话已过期，点击重新登录".to_string()
        } else {
            "GitHub session expired, click to sign in".to_string()
        };
        return GitHubEntryLabel { text, tip };
    }
    let text = if zh { "未登录" } else { "Sign in" }.to_string();
    let tip = if zh {
        "未登录 GitHub，点击授权登录"
    } else {
        "Sign in with GitHub"
    }
    .to_string();
    GitHubEntryLabel { text, tip }
}

/// `showRefresh`：非 polling 且 connected / expired。
pub fn sidebar_github_show_refresh(summary: &GitHubAuthSummary) -> bool {
    !summary.polling && (summary.state == "connected" || summary.state == "expired")
}

/// `isConnected`：非 polling 且 connected。
pub fn sidebar_github_is_connected(summary: &GitHubAuthSummary) -> bool {
    !summary.polling && summary.state == "connected"
}

/// Sidebar GitHub 的域桥：连接摘要 + 刷新 / 登出。真实现走 `ss_skills::github_auth`，
/// 测试注入假桥。设备授权（发起、轮询、中止）不在这里：入口未登录时开的是这一页自己的
/// 登录弹层（[`super::github_sign_in_view::GitHubSignInBridge`]）。
pub trait SidebarGitHubBridge {
    /// 能过到阻塞线程上跑的那一份（真桥有；测试替身没有，就在页面上直接跑）。
    fn worker(&self) -> Option<Box<dyn SidebarGitHubBridge + Send>> {
        None
    }
    fn summary(&self) -> GitHubAuthSummary;
    fn refresh(&self) -> Result<GitHubAuthSummary, String>;
    fn logout(&self) -> Result<GitHubAuthSummary, String>;
}

fn summary_from_status(
    status: ss_skills::github_auth::GitHubConnectionStatus,
) -> GitHubAuthSummary {
    match status {
        ss_skills::github_auth::GitHubConnectionStatus::SignedOut => GitHubAuthSummary {
            state: "signed_out".into(),
            ..Default::default()
        },
        ss_skills::github_auth::GitHubConnectionStatus::Connected { identity, .. } => {
            GitHubAuthSummary {
                state: "connected".into(),
                login: Some(identity.login),
                ..Default::default()
            }
        }
        ss_skills::github_auth::GitHubConnectionStatus::Expired { identity } => GitHubAuthSummary {
            state: "expired".into(),
            login: identity.map(|identity| identity.login),
            ..Default::default()
        },
    }
}

pub type SharedGitHubAuthFacade = ss_skills::github_auth::GitHubAuthFacade<
    ss_skills::github_auth::ProductionGitHubGateway,
    ss_skills::github_auth::FileCredentialStore,
    ss_skills::github_auth::SystemClock,
>;

/// 全进程共享同一份 GitHubAuthFacade。
///
/// 设备授权的 device code 存在 facade 的 runtime.pending 里，每次
/// GitHubAuthFacade::new 都会丢：侧栏、频道工作区与发布弹窗的登录入口必须
/// 共用这一份。
pub fn shared_github_auth_facade() -> &'static SharedGitHubAuthFacade {
    static FACADE: OnceLock<SharedGitHubAuthFacade> = OnceLock::new();
    FACADE.get_or_init(|| {
        ss_skills::github_auth::GitHubAuthFacade::new(
            ss_skills::github_auth::ProductionGitHubGateway::from_environment(),
            ss_skills::github_auth::FileCredentialStore::default(),
            ss_skills::github_auth::SystemClock,
        )
    })
}

/// `ss_skills::github_auth` 的真实桥。
pub struct RealSidebarGitHubBridge;

impl SidebarGitHubBridge for RealSidebarGitHubBridge {
    fn worker(&self) -> Option<Box<dyn SidebarGitHubBridge + Send>> {
        Some(Box::new(Self))
    }
    fn summary(&self) -> GitHubAuthSummary {
        match futures::executor::block_on(shared_github_auth_facade().status()) {
            Ok(status) => summary_from_status(status),
            Err(_) => GitHubAuthSummary::default(),
        }
    }

    fn refresh(&self) -> Result<GitHubAuthSummary, String> {
        futures::executor::block_on(shared_github_auth_facade().refresh())
            .map(summary_from_status)
            .map_err(|error| error.message)
    }

    fn logout(&self) -> Result<GitHubAuthSummary, String> {
        shared_github_auth_facade()
            .logout()
            .map_err(|error| error.message)?;
        Ok(GitHubAuthSummary {
            state: "signed_out".into(),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    /// 入口文案盖住 polling / connected / expired / 未登录 四态（Kit 的
    /// tests/sidebar_github.rs 用例）。
    #[test]
    fn github_entry_label_covers_the_four_states() {
        let polling = GitHubAuthSummary {
            polling: true,
            user_code: Some("ABCD".into()),
            ..Default::default()
        };
        let label = github_entry_label(&polling, Locale::ZhCn);
        assert_eq!(label.text, "等待授权");
        assert!(label.tip.contains("ABCD"));
        let connected = GitHubAuthSummary {
            state: "connected".into(),
            login: Some("octo".into()),
            ..Default::default()
        };
        assert_eq!(github_entry_label(&connected, Locale::ZhCn).text, "@octo");
        assert!(sidebar_github_show_refresh(&connected));
        let expired = GitHubAuthSummary {
            state: "expired".into(),
            ..Default::default()
        };
        assert_eq!(github_entry_label(&expired, Locale::En).text, "Expired");
        assert_eq!(
            github_entry_label(&GitHubAuthSummary::default(), Locale::En).text,
            "Sign in"
        );
        assert!(!sidebar_github_show_refresh(&GitHubAuthSummary::default()));
    }

    /// 全进程共享同一份 facade：两次拿到的指针一致，pending 不会丢（Kit 的
    /// github_auth_wiring 用例）。
    #[test]
    fn shared_github_auth_facade_is_a_process_wide_singleton() {
        let first: *const _ = shared_github_auth_facade();
        let second: *const _ = shared_github_auth_facade();
        assert_eq!(first, second);
    }
}

