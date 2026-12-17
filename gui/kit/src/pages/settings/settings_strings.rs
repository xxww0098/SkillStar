//! 设置页文案表。

use crate::i18n::Locale;

pub const SETTINGS_STRINGS: [(&str, &str, &str); 47] = [
    (
        "settings.sub.agents",
        "管理本机 Agent 技能目录连接、实时挂载状态与托管技能暂停策略",
        "Manage local Agent skill directory connections, active links, and pause states",
    ),
    (
        "settings.sub.general",
        "定制界面主题风格、显示语言、后台常驻行为与技能自动更新节奏",
        "Customize appearance theme, display language, background behavior, and skill update cadence",
    ),
    (
        "settings.sub.network",
        "诊断远端连通性，配置 HTTP / SOCKS 代理与 GitHub 镜像加速链路",
        "Diagnose remote connectivity and configure HTTP / SOCKS proxy and GitHub mirror acceleration",
    ),
    (
        "settings.sub.translation",
        "设置技能描述与 SKILL.md 文档的自动翻译目标语言及模型接口",
        "Configure automatic translation scope, target language, and LLM endpoint for skills",
    ),
    (
        "settings.sub.storage",
        "查看 Hub 与缓存磁盘占用分布，维护目录健康度或纳管本机已有技能",
        "Inspect Hub and cache disk usage breakdown, repair broken links, and adopt local skills",
    ),
    (
        "settings.sub.about",
        "查看当前客户端版本、检查更新，并核验本机 Git 与 GitHub CLI 工具链",
        "Check current build version, release updates, and local Git / GitHub CLI toolchain status",
    ),
    (
        "settings.group.appearance",
        "外观与语言",
        "Appearance & Language",
    ),
    (
        "settings.group.runtimeUpdates",
        "运行与自动更新",
        "Runtime & Skill Updates",
    ),
    (
        "settings.group.translationScope",
        "翻译范围与目标语言",
        "Scope & Target Language",
    ),
    (
        "settings.group.translationEngine",
        "翻译引擎与模型凭证",
        "Translation Engine & Credentials",
    ),
    (
        "settings.uninstallListChanged",
        "待卸载名单已变化，请重新预览后再确认。",
        "The uninstall list changed. Review the new list before confirming.",
    ),
    (
        "settings.group.storageDirectories",
        "目录明细与维护",
        "Directories & Maintenance",
    ),
    (
        "settings.group.toolchain",
        "环境与工具链诊断",
        "Environment & Toolchain",
    ),
    ("settings.mirrorPriorityPrimary", "首选", "Primary"),
    (
        "settings.storageNoData",
        "暂无磁盘占用数据",
        "No disk usage recorded",
    ),
    (
        "settings.defaultDeployMode",
        "默认部署方式",
        "Default Deploy Mode",
    ),
    (
        "settings.defaultDeployModeHint",
        "新建关联或开关同步时默认使用软链或副本；单个智能体可单独覆盖。",
        "Prefer symlinks or copies when syncing skills; individual agents can override below.",
    ),
    ("settings.deployModeSymlink", "软链", "Symlink"),
    ("settings.deployModeCopy", "副本", "Copy"),
    ("settings.deployModeInherit", "跟随默认", "Inherit"),
    (
        "settings.agentLinksReadFailed",
        "无法读取已链接的技能。{{error}}",
        "Could not read linked skills. {{error}}",
    ),
    (
        "settings.unlinkSkill",
        "取消链接 {{skill}}",
        "Unlink {{skill}}",
    ),
    ("settings.agentDeployMode", "部署方式", "Deploy mode"),
    (
        "settings.deployModeUpdated",
        "部署方式已切换（更新 {{updated}} 处）",
        "Deploy mode updated ({{updated}} reconciled)",
    ),
    (
        "settings.deployModeUpdatedWithSkipped",
        "部署方式已切换（更新 {{updated}} 处，跳过 {{skipped}} 处本地修改或外部目录）",
        "Deploy mode updated ({{updated}} reconciled, {{skipped}} modified/foreign skipped)",
    ),
    (
        "settings.deployModeSaveFailed",
        "切换部署方式失败",
        "Failed to switch deploy mode",
    ),
    (
        "settings.disallowJunctionHint",
        "该工具不支持 Windows Junction，将回退为普通符号链接或副本。",
        "This tool disables Windows junctions and falls back to symlink or copy.",
    ),
    (
        "settings.backupsReadFailed",
        "无法读取备份列表。{{error}}",
        "Could not read the backup list. {{error}}",
    ),
    ("settings.backupsTitle", "技能快照备份", "Skill Backups"),
    (
        "settings.backupsSubtitle",
        "卸载、更新覆盖或副本冲突保护前自动保留的历史快照（最多 25 份）。",
        "Rolling snapshots captured before uninstall, update overwrite, or copy conflict (max 25).",
    ),
    (
        "settings.backupsEmpty",
        "暂无技能备份快照",
        "No skill backup snapshots yet",
    ),
    ("settings.backupsRestore", "恢复", "Restore"),
    ("settings.backupsClearAll", "清空全部备份", "Clear All"),
    (
        "settings.backupsClearConfirmTitle",
        "清空全部备份？",
        "Clear all skill backups?",
    ),
    (
        "settings.backupsClearConfirmDesc",
        "将永久删除 {{count}} 份备份快照，释放 {{size}} 磁盘空间。",
        "This permanently deletes {{count}} backup snapshot(s) and frees {{size}}.",
    ),
    ("settings.backupsClearConfirmBtn", "清空", "Clear All"),
    (
        "settings.backupsRestored",
        "已恢复备份：{{name}}",
        "Restored backup: {{name}}",
    ),
    (
        "settings.backupsRestoreFailed",
        "恢复备份失败",
        "Failed to restore backup",
    ),
    (
        "settings.backupsCleared",
        "已清空 {{count}} 份备份（释放 {{size}}）",
        "Cleared {{count}} backup(s), freed {{size}}",
    ),
    (
        "settings.backupsClearFailed",
        "清空备份失败",
        "Failed to clear backups",
    ),
    ("settings.backupReasonUninstall", "卸载保留", "Uninstall"),
    ("settings.backupReasonUpdate", "更新前保留", "Pre-update"),
    (
        "settings.backupReasonCopyConflict",
        "副本冲突保护",
        "Copy Conflict",
    ),
    (
        "settings.backupFromCalled",
        "原名 {{called}}",
        "from {{called}}",
    ),
    ("settings.backupsOpenFolder", "打开目录", "Open Folder"),
    (
        "settings.trayQuota",
        "状态栏 / 托盘额度下拉窗",
        "Menu Bar / System Tray Quota Popover",
    ),
    (
        "settings.trayQuotaHint",
        "在 macOS 顶部菜单栏或 Windows 通知区常驻图标（支持全局快捷键 ⌥⇧Q / Alt+Shift+Q 呼出），随时查看受管账号剩余额度并一键切号。",
        "Keep an icon in the macOS menu bar or Windows tray (with global shortcut ⌥⇧Q / Alt+Shift+Q) to inspect remaining quotas and switch accounts.",
    ),
];

/// `st`：按 key 取当前语言文案；设置专用表未收录的 key 回落共享 `i18n::t`（TS 的 `st` 同款）。
pub fn st(locale: Locale, key: &str) -> String {
    for (name, zh, en) in SETTINGS_STRINGS {
        if name == key {
            return match locale {
                Locale::ZhCn => zh,
                Locale::En => en,
            }
            .to_string();
        }
    }
    crate::i18n::t(locale, key).to_string()
}

/// `stf`：把 `{{name}}` 占位换掉。
pub fn stf(locale: Locale, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = st(locale, key);
    for (name, value) in args {
        text = text.replace(&format!("{{{{{name}}}}}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_string_table_has_both_locales_and_placeholder_form() {
        assert_eq!(SETTINGS_STRINGS.len(), 47);
        assert!(!st(Locale::En, "settings.sub.general").is_empty());
        assert_ne!(
            st(Locale::ZhCn, "settings.sub.general"),
            st(Locale::En, "settings.sub.general")
        );
        assert_eq!(st(Locale::En, "missing-key"), "missing-key");
        assert_ne!(
            st(Locale::ZhCn, "settings.agentConnections"),
            "settings.agentConnections"
        );
        assert_eq!(st(Locale::En, "settings.agentConnections"), "Agents");
        let text = stf(
            Locale::En,
            "settings.backupsCleared",
            &[("count", "2"), ("size", "3 MB")],
        );
        assert!(text.contains("2") && text.contains("3 MB"));
    }
}
