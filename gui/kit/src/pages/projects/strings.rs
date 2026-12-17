//! 项目技能计划的中英文文案。

use crate::i18n::Locale;

/// (key, zh-CN, en) （按 key 的插入序）。
pub const PLAN_STRINGS: [(&str, &str, &str); 17] = [
    ("projects.plan.title", "待审批的项目技能 MCP 计划", "Pending Project-Skill MCP Plan"),
    ("projects.plan.hint", "开发 Agent 通过 MCP 推荐了以下项目技能变更。批准仅写入本机授权记录，不会立即部署文件或修改项目树。", "A coding agent recommended the project skill changes below via MCP. Approving writes the local SkillStar approval record only without deploying files yet."),
    ("projects.plan.canonicalRoot", "规范路径", "Canonical Root"),
    ("projects.plan.registered", "注册状态", "Registration"),
    ("projects.plan.registeredYes", "已注册到 SkillStar", "Registered in SkillStar"),
    ("projects.plan.registeredNo", "未注册（待首次应用时登记）", "Unregistered (will register on apply)"),
    ("projects.plan.owner", "共享路径 Owner", "Shared Path Owner"),
    ("projects.plan.affectedAgents", "受影响 Agent", "Affected Agents"),
    ("projects.plan.operations", "计划操作", "Planned Operations"),
    ("projects.plan.actionCreate", "新建链接", "Create link"),
    ("projects.plan.actionAlready", "已存在", "Already present"),
    ("projects.plan.approveBtn", "批准计划", "Approve Plan"),
    ("projects.plan.approvingBtn", "正在写入批准…", "Recording Approval…"),
    ("projects.plan.approvedBadge", "已获桌面批准", "Desktop Approved"),
    ("projects.plan.approvedHint", "已记录 SkillStar 批准，等待 MCP 客户端继续应用（仅写批准，未执行部署）。", "SkillStar approval has been recorded and is waiting for the MCP client to apply it (no files deployed yet)."),
    ("projects.plan.approveDone", "已写入计划批准（{{id}}），未触发部署", "Recorded plan approval ({{id}}) without deploying"),
    ("projects.plan.approveFailed", "批准计划失败", "Failed to approve project-skill plan"),
];

/// TS `pt(key)`：当前 locale 的编译表，缺了退到 en，再缺回 key。
pub fn pt(locale: Locale, key: &str) -> &str {
    match PLAN_STRINGS.iter().find(|(k, _, _)| *k == key) {
        Some((_, zh, en)) => match locale {
            Locale::ZhCn => zh,
            Locale::En => en,
        },
        None => key,
    }
}

/// TS `ptf(key, vars)`：把 `{{name}}` 换掉。
pub fn ptf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut out = pt(locale, key).to_string();
    for (name, value) in vars {
        out = out.replace(&format!("{{{{{name}}}}}"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plan_key_has_both_locales() {
        assert_eq!(PLAN_STRINGS.len(), 17);
        for (key, zh, en) in PLAN_STRINGS {
            assert!(!zh.is_empty(), "{key} zh");
            assert!(!en.is_empty(), "{key} en");
        }
        assert_eq!(pt(Locale::En, "projects.plan.title"), "Pending Project-Skill MCP Plan");
        assert_eq!(pt(Locale::ZhCn, "projects.plan.canonicalRoot"), "规范路径");
    }

    #[test]
    fn ptf_replaces_the_placeholder() {
        let text = ptf(Locale::En, "projects.plan.approveDone", &[("id", "plan-1")]);
        assert!(text.contains("plan-1"));
        assert!(!text.contains("{{"));
    }

    #[test]
    fn unknown_key_falls_back_to_the_key_itself() {
        assert_eq!(pt(Locale::En, "projects.plan.nope"), "projects.plan.nope");
    }
}
