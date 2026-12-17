//! 详情/冲突面板 page-local 文案表（24 条）。

use crate::i18n::Locale;

pub const EXTRAS_STRINGS: [(&str, &str, &str); 24] = [
    ("mySkills.fromCalled", "原名 {{called}}", "from {{called}}"),
    ("mySkills.modifiedCopiesTitle", "智能体副本本地修改", "Modified Agent Copies"),
    ("mySkills.modifiedCopiesHint", "检测到副本目录有本地修改：可将修改吸收回 Hub（并重新部署），或先备份再以 Hub 覆盖。", "Detected edits inside copy-mode agent directories. Adopt edits into the Hub or overwrite after saving a backup."),
    ("mySkills.adoptCopyEdits", "吸收回 Hub", "Adopt Edits"),
    ("mySkills.overwriteCopyWithBackup", "备份并覆盖", "Backup & Overwrite"),
    ("mySkills.adoptCopyDone", "已将 {{agent}} 的修改吸收回 Hub", "Adopted edits from {{agent}} into Hub"),
    ("mySkills.adoptCopyFailed", "吸收副本修改失败", "Failed to adopt agent edits"),
    ("mySkills.overwriteCopyDone", "已生成备份（{{id}}）并还原 {{agent}}", "Saved backup ({{id}}) and reset {{agent}}"),
    ("mySkills.overwriteCopyFailed", "备份并覆盖失败", "Failed to backup and overwrite"),
    ("mySkills.unmanagedEntriesTitle", "未受管同名目录冲突", "Unmanaged Directory Conflicts"),
    ("mySkills.unmanagedEntriesHint", "智能体目录中已存在外部写入的同名目录或链接。可先自动备份后由 SkillStar 接管，或将该目录内容吸收回 Hub。", "An external folder or link already occupies this agent slot. Back it up and let SkillStar take over, or adopt its files into the Hub."),
    ("mySkills.takeOverUnmanaged", "备份并接管", "Backup & Take Over"),
    ("mySkills.takeOverForeignLink", "接管链接", "Take Over Link"),
    ("mySkills.adoptUnmanagedToHub", "吸收回 Hub", "Adopt into Hub"),
    ("mySkills.openConflictFolder", "打开目录", "Open Folder"),
    ("mySkills.takeOverDoneWithBackup", "已备份原目录（{{id}}）并接管 {{agent}} 部署", "Backed up folder ({{id}}) and linked {{agent}}"),
    ("mySkills.takeOverDone", "已接管 {{agent}} 的同名链接", "Replaced link and connected {{agent}}"),
    ("mySkills.takeOverFailed", "接管未受管目录失败", "Failed to take over unmanaged entry"),
    ("mySkills.adoptUnmanagedDone", "已将 {{agent}} 目录内容吸收回 Hub 并建立受管连接", "Adopted {{agent}} folder into Hub and linked"),
    ("mySkills.adoptUnmanagedFailed", "吸收未受管目录失败", "Failed to adopt unmanaged folder"),
    ("mySkills.besideSkillsTitle", "同源仓库未安装技能", "Sibling Skills in Same Repo"),
    ("mySkills.besideSkillsHint", "在同一来源仓库中发现以下相邻技能：", "Other uninstalled skills found in this source repository:"),
    ("mySkills.besideInstall", "安装", "Install"),
    ("githubSignIn.cancelAuth", "取消授权", "Cancel authorization"),
];

/// `et`：当前目录 → 另一目录 → 键本身。
pub fn et(locale: Locale, key: &str) -> String {
    let Some(entry) = EXTRAS_STRINGS.iter().find(|entry| entry.0 == key) else {
        return key.to_string();
    };
    let hit = match locale {
        Locale::ZhCn => entry.1,
        Locale::En => entry.2,
    };
    if hit.is_empty() { key.to_string() } else { hit.to_string() }
}

/// `etf`：`{{name}}` 插值。
pub fn etf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = et(locale, key);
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
    fn extras_strings_cover_both_locales_and_fallback() {
        assert_eq!(EXTRAS_STRINGS.len(), 24);
        assert!(!et(Locale::ZhCn, "mySkills.adoptCopyEdits").is_empty());
        assert_eq!(et(Locale::En, "unknown.key"), "unknown.key");
    }

    #[test]
    fn etf_interpolates_placeholders() {
        let text = etf(Locale::En, "mySkills.fromCalled", &[("called", "x")]);
        assert!(text.contains('x'));
    }
}
