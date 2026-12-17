//! 共享频道页 page-local 文案表（126 条）。

use crate::i18n::Locale;

pub const CHANNELS_STRINGS: [(&str, &str, &str); 126] = [
    ("ch.subtitle", "组织私有 GitHub 共享技能频道、收件箱邀请、不可变版本发布与安全更新", "Org-private GitHub shared skill channels, inbox invitations, immutable releases & safe updates"),
    ("ch.offlineBadge", "离线可用", "Offline ready"),
    ("ch.readOnlyBadge", "只读（高版本）", "Read-only (newer schema)"),
    ("ch.revokedBadge", "已撤权", "Revoked"),
    ("ch.pendingBadge", "待完成配置", "Pending setup"),
    ("ch.activeBadge", "已激活", "Active"),
    ("ch.pinnedBadge", "已锁定 {{tag}}", "Pinned {{tag}}"),
    ("ch.roleOwner", "所有者", "Owner"),
    ("ch.rolePublisher", "发布者", "Publisher"),
    ("ch.roleSubscriber", "订阅者", "Subscriber"),
    ("ch.authSignedOut", "未登录 GitHub：可查看本地频道、切换自动升级并导出 Claude 市场；远端检查与发布需先登录。", "Signed out: view local channels, toggle auto-update & export Claude Marketplaces offline. Sign in for remote checks or publishing."),
    ("ch.authExpired", "GitHub 会话已过期（{{login}}），请刷新认证或重新登录。", "GitHub session expired ({{login}}). Refresh auth or sign in again."),
    ("ch.authConnected", "已登录 @{{login}}", "Signed in as @{{login}}"),
    ("ch.refreshBtn", "刷新", "Refresh"),
    ("ch.refreshAuthBtn", "刷新认证", "Refresh Auth"),
    ("ch.signOutBtn", "登出", "Sign Out"),
    ("ch.createBtn", "创建频道", "Create Channel"),
    ("ch.registerBtn", "注册已有仓库", "Register Existing Repo"),
    ("ch.inboxTitle", "收件箱邀请 ({{count}})", "Inbox Invitations ({{count}})"),
    ("ch.inboxFrom", "来自 @{{inviter}} · 角色 {{role}}", "From @{{inviter}} · Role {{role}}"),
    ("ch.inboxAccept", "接受并导入", "Accept"),
    ("ch.inboxDecline", "拒绝", "Decline"),
    ("ch.emptyTitle", "暂无共享频道或订阅", "No shared channels or subscriptions yet"),
    ("ch.emptyHint", "可接受组织频道邀请、创建新的私有频道，或将已有的组织私有技能仓库注册为共享频道。", "Accept a channel invitation, create a new private channel, or register an existing org repository."),
    ("ch.listTitle", "频道列表", "Channels"),
    ("ch.selectHint", "从左侧选择一个共享频道以管理订阅、更新或发布。", "Select a shared channel to manage subscriptions, updates, or releases."),
    ("ch.repoId", "仓库 #{{id}}", "Repo #{{id}}"),
    ("ch.autoUpdateLabel", "自动升级", "Auto-update"),
    ("ch.autoUpdateHint", "后台周期检查安全更新（仅更新未锁定且无本地修改冲突的技能）", "Periodically apply safe updates (skips pinned or locally diverged skills)"),
    ("ch.autoUpdateOn", "已开启", "On"),
    ("ch.autoUpdateOff", "已关闭", "Off"),
    ("ch.exportBtn", "导出 Claude Marketplace", "Export Claude Marketplace"),
    ("ch.resumeChannelBtn", "检查 App 安装并继续", "Check App Install & Resume"),
    ("ch.resumeAcceptedBtn", "重试导入频道", "Retry Import"),
    ("ch.reviewSubscribeBtn", "评审并订阅", "Review & Subscribe"),
    ("ch.checkUpdateBtn", "检查更新", "Check Updates"),
    ("ch.applyUpdateBtn", "应用更新", "Apply Updates"),
    ("ch.publishBtn", "发布版本", "Publish Release"),
    ("ch.membersBtn", "成员管理", "Members"),
    ("ch.readOnlyNotice", "当前订阅包含更高版本的本地状态，频道工作区已降级为只读保护模式。", "Subscription uses a newer local schema; workspace actions are read-only."),
    ("ch.revokedNotice", "该频道的 GitHub 访问权限已被撤回：无法继续检查更新或回滚，但可卸载或转为本地技能副本。", "Channel access was revoked on GitHub. Remote checks and rollbacks are disabled, but skills can be uninstalled or converted to local copies."),
    ("ch.releaseInfo", "当前订阅版本 {{tag}} · 技能数 {{count}}", "Subscribed {{tag}} · {{count}} skill(s)"),
    ("ch.notSubscribedHint", "尚未订阅该频道；请先评审最新发布版后再选择安装技能。", "Not subscribed yet. Review the verified release before installing skills."),
    ("ch.skillsSectionTitle", "频道技能", "Channel Skills"),
    ("ch.statusCurrent", "最新", "Current"),
    ("ch.statusAvailable", "可更新", "Update available"),
    ("ch.statusApplied", "已更新", "Updated"),
    ("ch.statusBlocked", "本地分歧阻塞", "Local divergence"),
    ("ch.statusFailed", "失败", "Failed"),
    ("ch.statusNotification", "新增未选", "Available (unselected)"),
    ("ch.statusRemoved", "上游已移除", "Removed upstream"),
    ("ch.conflictNeedsChoice", "检测到本地修改或基线缺失，请选择处理策略后才能应用更新：", "Local edits or missing baseline detected. Choose how to handle this skill:"),
    ("ch.conflictPreserve", "保留为本地副本 ({{name}})", "Preserve as local ({{name}})"),
    ("ch.conflictDiscard", "丢弃本地修改并覆盖", "Discard local edits"),
    ("ch.installSkillBtn", "安装技能", "Install"),
    ("ch.rollbackBtn", "回滚版本", "Rollback"),
    ("ch.unpinBtn", "解除锁定", "Resume Following"),
    ("ch.removedUninstallBtn", "卸载技能", "Uninstall"),
    ("ch.removedToLocalBtn", "转为本地副本", "Save as Local Copy"),
    ("ch.modalClose", "关闭", "Close"),
    ("ch.modalCancel", "取消", "Cancel"),
    ("ch.createModalTitle", "创建共享频道", "Create Shared Channel"),
    ("ch.orgLabel", "所属 GitHub 组织", "GitHub Organization"),
    ("ch.noOrgs", "当前账号下没有可用组织。", "No GitHub organizations available."),
    ("ch.repoNameLabel", "仓库名称", "Repository Name"),
    ("ch.repoNamePlaceholder", "例如 team-skills", "team-skills"),
    ("ch.repoDescLabel", "频道简介（可选）", "Description (optional)"),
    ("ch.repoDescPlaceholder", "团队共享技能仓库", "Shared team skills repository"),
    ("ch.createSubmit", "创建私有仓库频道", "Create Private Channel"),
    ("ch.registerModalTitle", "注册已有组织私有仓库", "Register Existing Organization Repository"),
    ("ch.loadCandidatesBtn", "列出组织仓库", "Load Repositories"),
    ("ch.scanRepoBtn", "扫描预览", "Scan Preview"),
    ("ch.exposureWarning", "注册确认：所有受邀成员均可读取完整 Git 仓库与历史提交。共扫描 {{total}} 个文件，识别到 {{skills}} 个技能，{{unclassified}} 个未归类文件。", "Exposure check: invited members can read the full repository and git history. Scanned {{total}} files: {{skills}} skills, {{unclassified}} unclassified files."),
    ("ch.confirmRegisterBtn", "确认注册为共享频道", "Confirm Registration"),
    ("ch.reviewModalTitle", "订阅前安全评审", "Review Channel Release"),
    ("ch.reviewHeader", "版本 {{tag}} · {{title}} · 发布者 @{{publisher}}", "{{tag}} · {{title}} · by @{{publisher}}"),
    ("ch.reviewSkillsHint", "勾选要安装的技能（可全不选，仅订阅频道动态）：", "Select skills to install (0 skills tracks future releases):"),
    ("ch.confirmSubscribeBtn", "确认订阅 ({{count}})", "Subscribe ({{count}})"),
    ("ch.publishModalTitle", "发布不可变频道版本", "Publish Immutable Channel Release"),
    ("ch.publishPreviewMeta", "目标标签 {{tag}} · HEAD {{commit}}", "Tag {{tag}} · HEAD {{commit}}"),
    ("ch.releaseTitleLabel", "版本标题", "Release Title"),
    ("ch.releaseTitlePlaceholder", "例如 v1.2 常规更新", "Release summary"),
    ("ch.releaseNotesLabel", "发布说明（可选）", "Release Notes (optional)"),
    ("ch.releaseNotesPlaceholder", "简述本版新增与修复内容", "Changelog for subscribers"),
    ("ch.confirmPublishBtn", "确认发布", "Publish Release"),
    ("ch.membersModalTitle", "频道成员与邀请", "Channel Members & Invitations"),
    ("ch.inviteUserLabel", "GitHub 用户名", "GitHub Username"),
    ("ch.inviteUserPlaceholder", "octocat", "octocat"),
    ("ch.inviteRoleLabel", "角色", "Role"),
    ("ch.inviteBtn", "发送邀请", "Invite"),
    ("ch.membersHeading", "当前成员 ({{count}})", "Members ({{count}})"),
    ("ch.invitationsHeading", "待处理邀请 ({{count}})", "Pending Invitations ({{count}})"),
    ("ch.revokeMemberBtn", "撤回直授权限", "Revoke Grant"),
    ("ch.resendInviteBtn", "重发", "Resend"),
    ("ch.cancelInviteBtn", "取消邀请", "Cancel"),
    ("ch.rollbackModalTitle", "回滚技能 {{skill}}", "Rollback {{skill}}"),
    ("ch.rollbackHint", "选择目标历史版本并决定本地冲突处理方式（回滚后将锁定此技能直到解除锁定）：", "Pick an earlier release. Rolling back pins this skill until you resume following:"),
    ("ch.rollbackConflictNone", "严格校验（遇本地修改则提示）", "Fail if locally modified"),
    ("ch.rollbackConfirmBtn", "回滚到此版", "Rollback Skill"),
    ("ch.convertModalTitle", "转为独立本地技能", "Convert to Independent Local Skill"),
    ("ch.convertTargetLabel", "目标本地技能名称", "Target Local Skill Name"),
    ("ch.convertConfirmBtn", "确认转为本地副本", "Convert to Local Copy"),
    ("ch.exportModalTitle", "导出 Claude Code Marketplace", "Export Claude Code Marketplace"),
    ("ch.exportOutLabel", "输出目录（须为空目录或尚不存在）", "Output Directory (must not exist or be empty)"),
    ("ch.exportOutPlaceholder", "/path/to/marketplace-dir", "/path/to/marketplace-dir"),
    ("ch.exportBrowseBtn", "选择目录", "Browse"),
    ("ch.exportConfirmBtn", "立即导出", "Export Marketplace"),
    ("ch.toastCreated", "已创建频道 {{name}}", "Created channel {{name}}"),
    ("ch.toastResumed", "已更新频道 {{name}} 状态", "Updated channel {{name}}"),
    ("ch.toastRegistered", "已注册频道 {{name}}", "Registered channel {{name}}"),
    ("ch.toastSubscribed", "已完成频道订阅（{{tag}}）", "Subscribed at {{tag}}"),
    ("ch.toastChecked", "已检查更新：{{status}}", "Checked updates: {{status}}"),
    ("ch.toastApplied", "更新完成：已应用 {{count}} 个技能", "Applied updates for {{count}} skill(s)"),
    ("ch.toastAutoUpdate", "自动升级已{{state}}", "Auto-update {{state}}"),
    ("ch.toastRolledBack", "已将 {{skill}} 回滚并锁定至 {{tag}}", "Rolled back {{skill}} and pinned to {{tag}}"),
    ("ch.toastUnpinned", "已解除 {{skill}} 的版本锁定", "Resumed following channel updates for {{skill}}"),
    ("ch.toastInstalledSkill", "已安装频道技能 {{skill}}", "Installed channel skill {{skill}}"),
    ("ch.toastRemovedUninstalled", "已卸载移除/撤权技能 {{skill}}", "Uninstalled removed skill {{skill}}"),
    ("ch.toastConvertedLocal", "已将 {{skill}} 转为本地副本 {{local}}", "Converted {{skill}} to local skill {{local}}"),
    ("ch.toastExported", "已导出 {{count}} 个插件到 {{root}}", "Exported {{count}} plugin(s) to {{root}}"),
    ("ch.toastPublished", "已发布版本 {{tag}}", "Published release {{tag}}"),
    ("ch.toastInvited", "已处理 @{{user}} 邀请（{{status}}）", "Invitation for @{{user}}: {{status}}"),
    ("ch.toastRevoked", "已更新 @{{user}} 访问权限（{{status}}）", "Revoked @{{user}}: {{status}}"),
    ("ch.toastRevokeInheritedNote", "该用户仍保留 GitHub 团队/组织继承权限（{{role}} / {{source}}），请在 GitHub 组织中进一步调整。", "User still retains inherited GitHub access ({{role}} / {{source}}). Manage org/team permissions on GitHub."),
    ("ch.toastAccepted", "已接受邀请并导入频道 {{name}}", "Accepted channel {{name}}"),
    ("ch.toastDeclined", "已拒绝邀请 #{{id}}", "Declined invitation #{{id}}"),
];

/// `ct`：当前目录 → en 兜底 → 键本身。
pub fn ct(locale: Locale, key: &str) -> String {
    let Some(entry) = CHANNELS_STRINGS.iter().find(|entry| entry.0 == key) else {
        return key.to_string();
    };
    let hit = match locale {
        Locale::ZhCn => entry.1,
        Locale::En => entry.2,
    };
    if hit.is_empty() {
        if entry.2.is_empty() { key.to_string() } else { entry.2.to_string() }
    } else {
        hit.to_string()
    }
}

/// `ctf`：`{{name}}` 插值。
pub fn ctf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = ct(locale, key);
    for (name, value) in vars {
        let placeholder = ["{{", *name, "}}"].concat();
        text = text.replace(&placeholder, value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_strings_cover_both_locales_and_fallback() {
        assert_eq!(CHANNELS_STRINGS.len(), 126);
        assert!(!ct(Locale::ZhCn, "ch.subtitle").is_empty());
        assert_eq!(ct(Locale::En, "unknown.key"), "unknown.key");
    }

    #[test]
    fn ctf_interpolates_placeholders() {
        let text = ctf(Locale::En, "ch.toastCreated", &[("name", "x")]);
        assert!(text.contains('x'));
    }
}
