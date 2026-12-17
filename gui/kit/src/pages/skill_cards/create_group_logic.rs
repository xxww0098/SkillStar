//! CreateGroupDialog 的纯状态逻辑。
//!
//! 每条函数都对位 GPUI 原实现的同一段：filterRows / isDuplicateName / canCreate /
//! allMarked / sortedPillMembers / commitMembers / toggleAll / toggleMember。

use std::collections::HashSet;

/// `EMOJI_OPTIONS`（create_group.rs:26-28）。
pub const EMOJI_OPTIONS: [&str; 16] = [
    "💻", "🚀", "🎨", "🔧", "📦", "🧪", "📊", "🔐", "🌐", "📝", "⚡", "🤖", "🛠️", "📱", "🎯", "🧩",
];

/// 成员列表超过这么多行才滚动（create_group.rs PICKER_VISIBLE）。
pub const PICKER_VISIBLE: usize = 5;
/// 滚动时成员列表视口的固定像素高度（create_group.rs PICKER_VIEW_H）。
pub const PICKER_VIEW_H: f32 = 160.0;
/// pill 条超过这么多枚才滚动（create_group.rs PILLS_VISIBLE）。
pub const PILLS_VISIBLE: usize = 20;
/// 滚动时 pill 条视口的固定像素高度（create_group.rs PILLS_VIEW_H）。
pub const PILLS_VIEW_H: f32 = 140.0;

/// 成员选择列表的一行：已安装技能的名字 + 一行描述。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckSkillRow {
    pub name: String,
    pub description: String,
}

/// 编辑态的卡组（只有表单要预填的字段）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckDraft {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub skills: Vec<String>,
}

/// 筛选：查询词为空给全部；否则名称或描述的小写包含匹配。
pub fn filter_rows(all: &[DeckSkillRow], query: &str) -> Vec<DeckSkillRow> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return all.to_vec();
    }
    all.iter()
        .filter(|row| {
            row.name.to_lowercase().contains(&needle)
                || row.description.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect()
}

/// 重名判定：trim 后非空且命中现有卡组名。
pub fn is_duplicate_name(name: &str, existing: &[String]) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty() && existing.iter().any(|entry| entry == trimmed)
}

/// Create/Save 可用：非 busy、名非空、成员非空、不重名。
pub fn can_create(name: &str, members: &[String], duplicate: bool, busy: bool) -> bool {
    !busy && !name.trim().is_empty() && !members.is_empty() && !duplicate
}

/// 当前筛选结果是否全部已选（全选 chip 的文案/行为开关）。
pub fn all_marked(filtered: &[DeckSkillRow], members: &[String]) -> bool {
    !filtered.is_empty() && filtered.iter().all(|row| members.contains(&row.name))
}

/// 成员集合的数组表达：toggle 一个名字，保持其余成员的原相对顺序。
pub fn toggle_member(members: &[String], name: &str) -> Vec<String> {
    match members.iter().position(|entry| entry == name) {
        Some(index) => members
            .iter()
            .enumerate()
            .filter(|(ix, _)| *ix != index)
            .map(|(_, entry)| entry.clone())
            .collect(),
        None => {
            let mut next = members.to_vec();
            next.push(name.to_string());
            next
        }
    }
}

/// 全选/取消全选：只作用于当前筛选结果，未筛出的成员不动。
pub fn toggle_all(filtered: &[DeckSkillRow], members: &[String], marked: bool) -> Vec<String> {
    let scope: Vec<&str> = filtered.iter().map(|row| row.name.as_str()).collect();
    if marked {
        members
            .iter()
            .filter(|name| !scope.contains(&name.as_str()))
            .cloned()
            .collect()
    } else {
        let held: HashSet<&str> = members.iter().map(String::as_str).collect();
        let mut next = members.to_vec();
        next.extend(
            scope
                .iter()
                .filter(|name| !held.contains(*name))
                .map(|name| (*name).to_string()),
        );
        next
    }
}

/// pill 条排序：已安装成员在前，orphan（未安装）垫后；同类内保持成员序。
pub fn sorted_pill_members(members: &[String], installed: &HashSet<String>) -> Vec<String> {
    let mut entries: Vec<(usize, &String)> = members.iter().enumerate().collect();
    entries.sort_by_key(|(index, name)| (usize::from(!installed.contains(*name)), *index));
    entries.into_iter().map(|(_, name)| name.clone()).collect()
}

/// 提交前排序：成员按字典序写入（create_group.rs create() 的 members.sort()）。
pub fn commit_members(members: &[String]) -> Vec<String> {
    let mut sorted = members.to_vec();
    sorted.sort();
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, description: &str) -> DeckSkillRow {
        DeckSkillRow {
            name: name.into(),
            description: description.into(),
        }
    }

    #[test]
    fn filter_rows_matches_name_or_description_case_insensitively() {
        let rows = vec![
            row("React", "UI"),
            row("css", "styles"),
            row("rust", "systems"),
        ];
        assert_eq!(filter_rows(&rows, "").len(), 3);
        assert_eq!(filter_rows(&rows, "  ").len(), 3);
        assert_eq!(filter_rows(&rows, "u i"), Vec::<DeckSkillRow>::new());
        assert_eq!(filter_rows(&rows, "ui").len(), 1);
        assert_eq!(filter_rows(&rows, "SYSTEM").len(), 1);
    }

    #[test]
    fn duplicate_and_can_create_follow_the_dialog_gate() {
        let existing = vec!["alpha".to_string()];
        assert!(is_duplicate_name(" alpha ", &existing));
        assert!(!is_duplicate_name("  ", &existing));
        assert!(can_create("new", &["a".into()], false, false));
        assert!(!can_create("new", &[], false, false));
        assert!(!can_create("new", &["a".into()], true, false));
        assert!(!can_create("new", &["a".into()], false, true));
    }

    #[test]
    fn all_marked_and_toggle_member_keep_member_order() {
        let filtered = vec![row("a", ""), row("b", "")];
        assert!(all_marked(&filtered, &["b".into(), "a".into()]));
        assert!(!all_marked(&filtered, &["a".into()]));
        assert!(!all_marked(&[], &["a".into()]));
        assert_eq!(
            toggle_member(&["a".into(), "b".into()], "a"),
            vec!["b".to_string()]
        );
        assert_eq!(
            toggle_member(&["a".into()], "b"),
            vec!["a".to_string(), "b".to_string()]
        );
    }

    #[test]
    fn toggle_all_only_touches_the_filtered_scope() {
        let filtered = vec![row("a", ""), row("b", "")];
        let members = vec!["a".to_string(), "c".to_string()];
        assert_eq!(toggle_all(&filtered, &members, true), vec!["c".to_string()]);
        assert_eq!(
            toggle_all(&filtered, &members, false),
            vec!["a".to_string(), "c".to_string(), "b".to_string()]
        );
    }

    #[test]
    fn sorted_pill_members_puts_installed_first_and_commit_sorts() {
        let installed: HashSet<String> = ["b".to_string()].into_iter().collect();
        let members = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(
            sorted_pill_members(&members, &installed),
            vec!["b".to_string(), "a".to_string(), "c".to_string()]
        );
        assert_eq!(
            commit_members(&["c".into(), "a".into()]),
            vec!["a".to_string(), "c".to_string()]
        );
        assert_eq!(EMOJI_OPTIONS.len(), 16);
    }
}
