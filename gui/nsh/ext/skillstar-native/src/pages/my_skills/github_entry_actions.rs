//! 侧栏 GitHub 入口的点击处理（Kit 壳 `shell/sidebar.rs` 的 `github_entry_clicked` /
//! `github_refresh_clicked` / `github_logout_clicked` / `apply_github_auth_summary`）。入口
//! 归技能页，连接摘要也由这一页存着（Kit 存在壳上）；壳每次重画时来取。

use std::rc::Rc;

use super::{
    MySkillsPage,
    channels_wiring_actions::open_channels_scope,
    filters::MySkillsScope,
    sidebar_github::{GitHubAuthSummary, SidebarGitHubBridge, sidebar_github_is_connected},
    state::GitHubStatus,
    view::PageCx,
};
use crate::events::{ToastTone, toast};

impl MySkillsPage {
    /// 挂上侧栏 GitHub 入口的域桥，读一次摘要（产品入口在 [`super::actions::wire_real_actions`]
    /// 里挂真桥；测试注入假桥）。
    pub(crate) fn set_github_bridge(&mut self, bridge: Rc<dyn SidebarGitHubBridge>) {
        self.github_bridge = Some(bridge);
        self.reread_github_auth();
    }

    /// 按入口的摘要对一遍连接态（Kit 壳启动时做的两件事）。
    pub(crate) fn reread_github_auth(&mut self) {
        let Some(bridge) = self.github_bridge.clone() else {
            return;
        };
        self.github_auth = bridge.summary();
        self.channels_connected = sidebar_github_is_connected(&self.github_auth);
        self.channels_auth_expired = self.github_auth.state == "expired";
    }

    /// `sidebar-github-entry`：已连接就进共享频道（进之前用摘要覆写一次连接态，Kit 壳的
    /// `open_channels`）；未登录或过期就开这一页的登录弹层，设备授权由它发起（Kit 托管
    /// 登录弹层时走的也是这一条）。
    pub(crate) fn github_entry_clicked(&mut self, cx: &PageCx) {
        if sidebar_github_is_connected(&self.github_auth) {
            self.channels_connected = true;
            open_channels_scope(self, cx);
            return;
        }
        self.open_github_sign_in(cx);
    }

    /// `sidebar-github-refresh`：后台刷新一次令牌；刷新在跑的时候不接第二次。
    pub(crate) fn github_refresh_clicked(&mut self, cx: &PageCx) {
        let Some(bridge) = self.github_bridge.clone() else {
            return;
        };
        if self.github_refresh_busy {
            return;
        }
        if let Some(worker) = bridge.worker() {
            self.github_refresh_busy = true;
            crate::domain_task::run(
                cx,
                move || worker.refresh(),
                |page, result, cx| {
                    page.github_refresh_busy = false;
                    page.apply_github_auth_summary(result, cx);
                },
            );
        } else {
            self.apply_github_auth_summary(bridge.refresh(), cx);
        }
    }

    /// `sidebar-github-logout`：退出登录；刷新在跑的时候先不退。
    pub(crate) fn github_logout_clicked(&mut self, cx: &PageCx) {
        if self.github_refresh_busy {
            return;
        }
        let Some(bridge) = self.github_bridge.clone() else {
            return;
        };
        let result = bridge.logout();
        self.apply_github_auth_summary(result, cx);
    }

    /// 一份新的连接摘要落到页面：连接态、技能库里的 GitHub 状态、发布弹层等着的补提交、
    /// 共享频道的收件箱和当前范围（Kit 壳 `apply_github_auth_summary`）。读失败只提示。
    pub(crate) fn apply_github_auth_summary(
        &mut self,
        result: Result<GitHubAuthSummary, String>,
        cx: &PageCx,
    ) {
        let mut summary = match result {
            Ok(summary) => summary,
            Err(error) => {
                toast(error, ToastTone::Error);
                cx.notify();
                return;
            }
        };
        if summary.polling && summary.user_code.is_none() {
            summary.user_code = self.github_auth.user_code.clone();
        }
        self.github_auth = summary;
        self.channels_connected = sidebar_github_is_connected(&self.github_auth);
        self.channels_auth_expired = self.github_auth.state == "expired";
        self.state.github = Some(GitHubStatus {
            state: self.github_auth.state.clone(),
            login: self.github_auth.login.clone(),
        });
        if self.channels_connected {
            self.resume_publish_after_sign_in(cx);
        } else {
            self.channels.inbox.clear();
            self.channels.orgs.clear();
            self.channels.inbox_epoch = self.channels.inbox_epoch.wrapping_add(1);
            self.channels.loading = false;
            self.close_channels_modal(cx);
        }
        if self.state.scope == MySkillsScope::Channels {
            self.run_channels_refresh(cx);
        }
        cx.notify();
    }

    /// `GitHubExpired`：频道那边报了令牌过期——入口改画「已过期」（Kit 壳）。
    pub(crate) fn github_auth_expired(&mut self) {
        self.github_auth.state = "expired".into();
        self.channels_connected = false;
        self.channels_auth_expired = true;
        if let Some(github) = self.state.github.as_mut() {
            github.state = "expired".into();
        }
    }

    /// `GitHubFlowChanged`：登录弹层的阶段变了——入口的「等待授权」和验证码跟着它走，
    /// 弹层连上了入口就写登录名（Kit 壳）。
    pub(crate) fn github_auth_follows_sign_in(&mut self) {
        self.github_auth.polling =
            matches!(self.github_sign_in_phase.as_str(), "starting" | "waiting");
        self.github_auth.user_code = self
            .github_auth
            .polling
            .then(|| self.github_sign_in_code.clone());
        if self.github_sign_in_phase == "connected" {
            self.github_auth.state = "connected".into();
            self.github_auth.login = self
                .state
                .github
                .as_ref()
                .and_then(|github| github.login.clone());
        }
    }
}
