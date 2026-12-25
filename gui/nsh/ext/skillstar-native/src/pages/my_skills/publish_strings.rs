//! 发布本地技能对话框 page-local 文案表（33 条）。

use crate::i18n::Locale;

pub const PUBLISH_STRINGS: [(&str, &str, &str); 33] = [
    ("publish.action", "发布到 GitHub", "Publish to GitHub"),
    ("publish.title", "发布本地技能到 GitHub", "Publish Local Skill to GitHub"),
    ("publish.skillLabel", "本地技能：{{name}}", "Local skill: {{name}}"),
    ("publish.checking", "正在检测 Git 环境与 GitHub 登录状态…", "Checking Git installation and GitHub session…"),
    ("publish.gitMissingTitle", "需要先安装 Git", "Git Required"),
    ("publish.gitMissingBody", "发布流程会在本地初始化并推送 Git 仓库，需要系统命令行中可用 `git`。", "Publishing prepares a local Git commit and pushes it upstream, so `git` must be available on PATH."),
    ("publish.gitDownload", "打开 Git 下载页面", "Download Git"),
    ("publish.authRequiredTitle", "需要 GitHub 授权", "GitHub Sign-In Required"),
    ("publish.authSignedOutBody", "请先通过 SkillStar GitHub App 完成设备授权。发布需要仓库写入与创建权限（Contents: write / Administration: write）。", "Sign in with the SkillStar GitHub App first. Publishing needs repository creation and push permissions (Contents: write / Administration: write)."),
    ("publish.authExpiredBody", "当前 GitHub 登录会话已过期，请重新完成授权后继续发布。", "Your SkillStar GitHub session has expired. Sign in again to publish."),
    ("publish.permissionNotice", "仅使用 SkillStar GitHub App 身份创建或推送仓库，不改动本地 `.skill-lock.json` 来源记录。", "Uses the SkillStar GitHub App identity to push into skills/{{name}} without altering `.skill-lock.json`."),
    ("publish.signInBtn", "立即登录 GitHub", "Sign in to GitHub"),
    ("publish.recheck", "重新检测", "Re-check"),
    ("publish.readyBadge", "已连接 @{{username}}", "Signed in as @{{username}}"),
    ("publish.repoNameLabel", "目标仓库名", "Repository name"),
    ("publish.repoNamePlaceholder", "例如：my-skills", "e.g. my-skills"),
    ("publish.repoNameError", "仓库名须为 1–100 个字符，仅支持字母、数字、-、_、. 且不能以 . 开头", "Repository name must be 1–100 chars (letters, digits, '-', '_', '.') and cannot start with '.'"),
    ("publish.visibilityLabel", "仓库可见性", "Visibility"),
    ("publish.privateRepo", "私有仓库", "Private"),
    ("publish.publicRepo", "公开仓库", "Public"),
    ("publish.descriptionLabel", "仓库简介", "Description"),
    ("publish.descriptionPlaceholder", "简述该技能或仓库用途（可选）", "Short repository description (optional)"),
    ("publish.submit", "发布", "Publish"),
    ("publish.submitting", "正在创建并推送…", "Publishing…"),
    ("publish.cancel", "取消", "Cancel"),
    ("publish.doneTitle", "已发布到 GitHub", "Published to GitHub"),
    ("publish.doneFolder", "仓库内路径：{{folder}}", "Repository folder: {{folder}}"),
    ("publish.openRepo", "在 GitHub 中打开", "Open on GitHub"),
    ("publish.copyUrl", "复制仓库链接", "Copy repository URL"),
    ("publish.copied", "已复制", "Copied"),
    ("publish.close", "完成", "Done"),
    ("publish.retry", "重试", "Retry"),
    ("publish.preflightFailed", "预检失败：{{error}}", "Preflight failed: {{error}}"),
];

/// `pt`：当前目录 → 另一目录 → 键本身。
pub fn pt(locale: Locale, key: &str) -> String {
    let Some(entry) = PUBLISH_STRINGS.iter().find(|entry| entry.0 == key) else {
        return key.to_string();
    };
    let hit = match locale {
        Locale::ZhCn => entry.1,
        Locale::En => entry.2,
    };
    if hit.is_empty() { key.to_string() } else { hit.to_string() }
}

/// `ptf`：`{{name}}` 插值。
pub fn ptf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = pt(locale, key);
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
    fn publish_strings_cover_both_locales_and_fallback() {
        assert_eq!(PUBLISH_STRINGS.len(), 33);
        assert!(!pt(Locale::ZhCn, "publish.action").is_empty());
        assert_eq!(pt(Locale::En, "unknown.key"), "unknown.key");
    }

    #[test]
    fn ptf_interpolates_placeholders() {
        let text = ptf(Locale::En, "publish.skillLabel", &[("name", "x")]);
        assert!(text.contains('x'));
    }
}
