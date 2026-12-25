//! channels 工作区真实动作桥 —— 把本地 on_click 主链接到 ss-app::channel_ops。
//!
//! `channels_workspace_view.rs` 原先把 21 个 on_click 全部只改 `this.channels.*`
//! 本地 state。本模块提供 [`ChannelsBridge`]（页面只依赖 trait，测试可注入假桥）
//! 与 [`RealChannelsBridge`]（走 `ss_app::channel_ops` 的 ss-channels production
//! facade）；`channels_wiring_actions.rs` 的 `run_channels_*` 是页面动作。
//! 产品入口由 `actions::wire_real_actions` 调 [`wire_channels`] 注入。

use std::rc::Rc;

use crate::pages::my_skills::channels_types::{
    ChannelAutoUpdateState, ChannelInvitationRecord, ChannelMarketplaceExportResult,
    ChannelMemberRecord, ChannelMembershipSnapshot, ChannelReleaseTarget, ChannelReview,
    ChannelReviewSkill, ChannelSkillPin, ChannelSubscriptionRemoteState, ChannelSubscriptionView,
    ChannelUpdateItem, ChannelUpdateSnapshot, DivergenceChoice, GitHubOrgSummary, GithubUserRef,
    InboxInvitation, LocalChannelsSnapshot, LocalSubscriptionRecord, PublishPreview,
    PublishPreviewSkill, RegistrationCandidateRepo, RegistrationScanPreview,
    RegistrationScanRepository, RegistrationScanSkill, RollbackTargetItem, SharedChannelDescriptor,
    SkillUpdateResolutionInput,
};
use crate::pages::my_skills::view::MySkillsPage;
use crate::pages::my_skills::sidebar_github::SidebarGitHubBridge as _;
use ss_app::channel_ops as channels_api;

/// `apply_update` 的回包（页面只用 snapshot 与应用计数）。
macro_rules! enum_text {
    ($value:expr) => {
        serde_json::to_value($value)
            .ok()
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default()
    };
}

mod conversions;
mod real;

pub use real::RealChannelsBridge;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelApplyUpdateOutcome {
    pub snapshot: ChannelUpdateSnapshot,
    pub applied_skill_ids: Vec<String>,
}

/// `rollback_skill` 的回包。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelSkillRollbackOutcome {
    pub snapshot: ChannelUpdateSnapshot,
    pub pin: ChannelSkillPin,
}

/// channels 工作区的域桥：本地快照 + 主链动作。
///
/// `Err` 都是页面要显示
/// 的文本（`AUTH_REQUIRED:` 前缀由 `ChannelsState::handle_error_message` 剥出
/// auth 过期态）。测试可注入假桥；`not_wired` 给未接能力一个统一兜底文本。
pub trait ChannelsBridge {
    /// Production calls use the application runtime. Test bridges can stay on the UI thread.
    fn worker(&self) -> Option<Box<dyn ChannelsBridge + Send>> {
        None
    }
    /// 本地频道/订阅只读快照（离线可用）。
    fn snapshot(&self) -> Result<LocalChannelsSnapshot, String>;
    /// 收件箱邀请列表。
    fn list_inbox(&self) -> Result<Vec<InboxInvitation>, String>;
    /// 逐频道自动升级开关：`set_channel_auto_update_enabled`。
    fn set_auto_update(
        &self,
        repository_id: u64,
        enabled: bool,
    ) -> Result<ChannelAutoUpdateState, String>;
    /// 检查更新：`ChannelSubscriptionFacade::check_update`。
    fn check_update(&self, repository_id: u64) -> Result<ChannelUpdateSnapshot, String>;
    /// 评审最新发布版：`ChannelSubscriptionFacade::review`。
    fn review_channel(&self, repository_id: u64) -> Result<ChannelReview, String>;
    /// 订阅已评审的 release：`ChannelSubscriptionFacade::subscribe`。
    fn subscribe_channel(
        &self,
        repository_id: u64,
        target: &ChannelReleaseTarget,
        selected_skill_ids: &[String],
    ) -> Result<ChannelReleaseTarget, String>;
    /// 接受邀请并导入频道：`ChannelMembershipFacade::accept`。
    fn accept_invitation(&self, invitation_id: u64) -> Result<SharedChannelDescriptor, String>;
    /// 拒绝邀请：`ChannelMembershipFacade::decline`。
    fn decline_invitation(&self, invitation_id: u64) -> Result<(), String>;
    /// 回滚目标列表：`list_skill_rollback_targets`。
    fn list_rollback_targets(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<Vec<RollbackTargetItem>, String>;
    /// 回滚：`rollback_skill`。
    fn rollback_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        target: &ChannelReleaseTarget,
        resolution: Option<DivergenceChoice>,
    ) -> Result<ChannelSkillRollbackOutcome, String>;
    /// 发布预览：`ChannelPublicationFacade::preview`。
    fn publish_preview(
        &self,
        repository_id: u64,
        session_id: &str,
    ) -> Result<PublishPreview, String>;
    /// 发布：`ChannelPublicationFacade::publish` → tag_name。
    fn publish_release(&self, session_id: &str, title: &str, notes: &str)
    -> Result<String, String>;
    /// 取消发布 session：`ChannelPublicationFacade::cancel`。
    fn cancel_publish(&self, session_id: &str) -> bool;
    /// 导出 Claude Code 插件市场：`export_channel_marketplace`。
    fn export_marketplace(
        &self,
        repository_id: u64,
        out_dir: &str,
    ) -> Result<ChannelMarketplaceExportResult, String>;
    /// 应用更新：`ChannelSubscriptionFacade::apply_update`。
    fn apply_update(
        &self,
        repository_id: u64,
        target: &ChannelReleaseTarget,
        resolutions: &[SkillUpdateResolutionInput],
    ) -> Result<ChannelApplyUpdateOutcome, String>;
    /// 安装频道技能：`install_channel_skill`。
    fn install_channel_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String>;
    /// 解除 skill 锁定并恢复跟随：`resume_following_skill`。
    fn resume_following_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String>;
    /// 卸载已移除 skill：`uninstall_removed_skill`。
    fn uninstall_removed_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        revoked: bool,
    ) -> Result<(), String>;
    /// 已移除/已撤权 skill 转为本地：`convert_removed_skill_to_local`。
    fn convert_removed_skill_to_local(
        &self,
        repository_id: u64,
        skill_id: &str,
        local_name: &str,
        revoked: bool,
    ) -> Result<Option<String>, String>;
    /// 成员与邀请快照：`ChannelMembershipFacade::list_membership`。
    fn list_membership(&self, repository_id: u64) -> Result<ChannelMembershipSnapshot, String>;
    /// 邀请成员：`ChannelMembershipFacade::invite`。
    fn invite_member(
        &self,
        repository_id: u64,
        username: &str,
        role: &str,
    ) -> Result<InvitationOutcome, String>;
    /// 取消待处理邀请。
    fn cancel_invitation(&self, repository_id: u64, invitation_id: u64) -> Result<(), String>;
    /// 重发待处理邀请。
    fn resend_invitation(
        &self,
        repository_id: u64,
        invitation_id: u64,
    ) -> Result<InvitationOutcome, String>;
    /// 撤销成员 direct collaborator。
    fn revoke_member(&self, repository_id: u64, username: &str) -> Result<Revocation, String>;
    /// 组织列表：`SharedChannelFacade::list_organizations`。
    fn list_organizations(&self) -> Result<Vec<GitHubOrgSummary>, String>;
    /// 创建频道。
    fn create_channel(
        &self,
        organization: &str,
        repository_name: &str,
        description: &str,
    ) -> Result<SharedChannelDescriptor, String>;
    /// 待完成的频道检查 App 安装并继续：`resume_channel`。
    fn resume_channel(&self, repository_id: u64) -> Result<SharedChannelDescriptor, String>;
    /// 已接受但待导入的频道重试：`resume_accepted_channel`。
    fn resume_accepted_channel(
        &self,
        repository_id: u64,
    ) -> Result<SharedChannelDescriptor, String>;
    /// 注册候选仓库列表。
    fn list_registration_candidates(
        &self,
        organization_id: u64,
    ) -> Result<Vec<RegistrationCandidateRepo>, String>;
    /// 扫描已有仓库。
    fn scan_existing_repo(
        &self,
        organization_id: u64,
        repository_id: u64,
        session_id: &str,
    ) -> Result<RegistrationScanPreview, String>;
    /// 确认注册。
    fn confirm_registration(&self, session_id: &str) -> Result<SharedChannelDescriptor, String>;
    /// 取消注册 session。
    fn cancel_registration(&self, session_id: &str) -> bool;

    /// 未接线能力的兜底：测试假桥只需覆写自己用到的方法。
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/channels_wiring.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
    fn not_wired(&self) -> Result<(), String> {
        Err("channels bridge: this action is not wired yet".to_string())
    }
}


pub struct InvitationOutcome {
    pub username: String,
    pub status: String,
}

impl From<channels_api::ChannelInvitationAction> for InvitationOutcome {
    fn from(action: channels_api::ChannelInvitationAction) -> Self {
        Self {
            username: action.username,
            status: enum_text!(action.status),
        }
    }
}

#[derive(Default)]
pub struct Revocation {
    pub username: String,
    pub status: String,
    pub role: Option<String>,
    pub source: Option<String>,
}

/// `actions::wire_real_actions` 的 channels 接线：装真桥、对齐 GitHub 登录态并读一次本地快照。
pub fn wire_channels(page: &mut MySkillsPage) {
    let bridge: Rc<dyn ChannelsBridge> = Rc::new(RealChannelsBridge);
    page.set_channels_bridge(bridge.clone());
    let summary = crate::pages::my_skills::sidebar_github::RealSidebarGitHubBridge.summary();
    page.channels_connected = summary.state == "connected" && !summary.polling;
    page.channels_auth_expired = summary.state == "expired";
    match bridge.snapshot() {
        Ok(snapshot) => page.channels.apply_local_snapshot(snapshot, page.locale),
        Err(error) => page.channels.error_message = Some(error),
    }
}
