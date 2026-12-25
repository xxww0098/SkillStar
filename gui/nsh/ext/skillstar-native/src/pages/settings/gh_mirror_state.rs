//! 设置「GitHub 加速」分区。

use serde_json::Value;

use crate::i18n::{t, Locale};

/// gh_mirror.rs 的 CUSTOM_ENTRY_ID 常量的 TS 镜（域稳定值）。
pub const CUSTOM_ENTRY_ID: &str = "custom";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MirrorPresetDto {
    pub id: String,
    pub name: String,
    pub url: String,
    pub supports_clone: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MirrorConfigDto {
    pub enabled: bool,
    pub preset_id: Option<String>,
    pub custom_url: Option<String>,
    pub order: Option<Vec<String>>,
}

/// `asMirrorConfig`：宽松 JSON 收窄（order null 表示缺文件原始默认）。
#[allow(
    dead_code,
    reason = "宽松 JSON 解析层按 Kit gh_mirror_state 落盘；nsh 桥传 typed DTO，只有单测在用（钉住缺字段时的回退）"
)]
pub fn as_mirror_config(value: &Value) -> MirrorConfigDto {
    MirrorConfigDto {
        enabled: value.get("enabled").and_then(Value::as_bool).unwrap_or(false),
        preset_id: value.get("preset_id").and_then(Value::as_str).map(str::to_string),
        custom_url: value.get("custom_url").and_then(Value::as_str).map(str::to_string),
        order: value.get("order").and_then(Value::as_array).map(|rows| {
            rows.iter().filter_map(Value::as_str).map(str::to_string).collect()
        }),
    }
}

/// `asMirrorPresets`：缺 id/name/url 的行被丢弃。
#[allow(
    dead_code,
    reason = "同上：只有单测在用"
)]
pub fn as_mirror_presets(value: &Value) -> Vec<MirrorPresetDto> {
    let Some(rows) = value.as_array() else { return Vec::new() };
    rows.iter()
        .filter_map(|row| {
            Some(MirrorPresetDto {
                id: row.get("id")?.as_str()?.to_string(),
                name: row.get("name")?.as_str()?.to_string(),
                url: row.get("url")?.as_str()?.to_string(),
                supports_clone: row.get("supports_clone").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// `order()`：存盘 order 非空则用（缺 custom 时追加）；否则 presets 序 + custom。
pub fn mirror_order(config: &MirrorConfigDto, presets: &[MirrorPresetDto]) -> Vec<String> {
    if let Some(stored) = &config.order
        && !stored.is_empty()
    {
        let mut order = stored.clone();
        if !order.iter().any(|id| id == CUSTOM_ENTRY_ID) {
            order.push(CUSTOM_ENTRY_ID.to_string());
        }
        return order;
    }
    let mut order: Vec<String> = presets.iter().map(|preset| preset.id.clone()).collect();
    order.push(CUSTOM_ENTRY_ID.to_string());
    order
}

pub fn selected_id(order: &[String]) -> String {
    order.first().cloned().unwrap_or_default()
}

/// `effectiveUrl()`：链首 id 的 URL（custom 读 config.custom_url）。
pub fn effective_url(config: &MirrorConfigDto, presets: &[MirrorPresetDto], order: &[String]) -> String {
    let Some(id) = order.first() else { return String::new() };
    if id == CUSTOM_ENTRY_ID {
        return config.custom_url.clone().unwrap_or_default();
    }
    presets
        .iter()
        .find(|preset| &preset.id == id)
        .map(|preset| preset.url.clone())
        .unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhMirrorEntry {
    pub id: String,
    pub name: String,
    pub url: String,
    pub custom: bool,
}

/// `entries()`：滤掉未知 id，custom 用本地化名 + custom_url。
pub fn mirror_entries(
    locale: Locale,
    config: &MirrorConfigDto,
    presets: &[MirrorPresetDto],
    order: &[String],
) -> Vec<GhMirrorEntry> {
    order
        .iter()
        .filter(|id| *id == CUSTOM_ENTRY_ID || presets.iter().any(|preset| &preset.id == *id))
        .map(|id| {
            let custom = id == CUSTOM_ENTRY_ID;
            let preset = presets.iter().find(|preset| &preset.id == id);
            GhMirrorEntry {
                id: id.clone(),
                name: if custom {
                    t(locale, "settings.mirrorCustom").to_string()
                } else {
                    preset.map(|p| p.name.clone()).unwrap_or_default()
                },
                url: if custom {
                    config.custom_url.clone().unwrap_or_default()
                } else {
                    preset.map(|p| p.url.clone()).unwrap_or_default()
                },
                custom,
            }
        })
        .collect()
}

/// `save()` 的纯计算：preset_id 从 order[0] 重推、custom_url 取表单 trim。
pub fn next_mirror_config(config: &MirrorConfigDto, order: &[String], custom_url_form: &str) -> MirrorConfigDto {
    let first = order.first();
    let url = custom_url_form.trim();
    MirrorConfigDto {
        enabled: config.enabled,
        preset_id: first.filter(|id| *id != CUSTOM_ENTRY_ID).cloned(),
        custom_url: if url.is_empty() { None } else { Some(url.to_string()) },
        order: Some(order.to_vec()),
    }
}

/// `selectEntry`：把目标 id 挪到链首（retain + insert(0)）。
pub fn select_entry_order(order: &[String], id: &str) -> Vec<String> {
    let mut next: Vec<String> = order.iter().filter(|item| *item != id).cloned().collect();
    next.insert(0, id.to_string());
    next
}

/// `reorder(from, to)`：越界或原地 → None；否则移动一项。
pub fn reorder_order(order: &[String], from: usize, to: usize) -> Option<Vec<String>> {
    if from == to || from >= order.len() || to >= order.len() {
        return None;
    }
    let mut next = order.to_vec();
    let item = next.remove(from);
    next.insert(to, item);
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn presets() -> Vec<MirrorPresetDto> {
        vec![
            MirrorPresetDto { id: "p1".into(), name: "P1".into(), url: "https://p1".into(), supports_clone: true },
            MirrorPresetDto { id: "p2".into(), name: "P2".into(), url: "https://p2".into(), supports_clone: false },
        ]
    }

    #[test]
    fn order_and_selected_and_effective_url_default_to_presets_plus_custom() {
        let config = MirrorConfigDto::default();
        let order = mirror_order(&config, &presets());
        assert_eq!(order, vec!["p1", "p2", "custom"]);
        assert_eq!(selected_id(&order), "p1");
        assert_eq!(effective_url(&config, &presets(), &order), "https://p1");
        let with_custom = MirrorConfigDto { custom_url: Some("https://c".into()), ..Default::default() };
        assert_eq!(effective_url(&with_custom, &presets(), &["custom".into()]), "https://c");
        let stored = MirrorConfigDto { order: Some(vec!["p2".into()]), ..Default::default() };
        assert_eq!(mirror_order(&stored, &presets()), vec!["p2", "custom"]);
    }

    #[test]
    fn entries_filter_unknown_ids_and_name_custom() {
        let config = MirrorConfigDto { custom_url: Some("https://c".into()), ..Default::default() };
        let order = vec!["p1".to_string(), "ghost".to_string(), CUSTOM_ENTRY_ID.to_string()];
        let entries = mirror_entries(Locale::En, &config, &presets(), &order);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "P1");
        assert!(entries[1].custom);
        assert_eq!(entries[1].url, "https://c");
    }

    #[test]
    fn save_select_and_reorder_helpers_match_the_ts_state_logic() {
        let config = MirrorConfigDto { enabled: true, ..Default::default() };
        let order = vec!["p1".to_string(), "p2".to_string(), "custom".to_string()];
        let next = next_mirror_config(&config, &order, "  https://my  ");
        assert_eq!(next.preset_id.as_deref(), Some("p1"));
        assert_eq!(next.custom_url.as_deref(), Some("https://my"));
        assert_eq!(next.order.as_ref().map(Vec::len), Some(3));
        let custom_first = vec!["custom".to_string(), "p1".to_string()];
        assert_eq!(next_mirror_config(&config, &custom_first, "x").preset_id, None);
        assert_eq!(select_entry_order(&order, "p2"), vec!["p2", "p1", "custom"]);
        assert_eq!(reorder_order(&order, 0, 2).unwrap(), vec!["p2", "custom", "p1"]);
        assert_eq!(reorder_order(&order, 0, 0), None);
        assert_eq!(reorder_order(&order, 0, 9), None);
    }

    #[test]
    fn as_config_and_presets_parse_lenient_json() {
        let cfg = as_mirror_config(&json!({ "enabled": true, "preset_id": "p1", "order": ["p1", 2] }));
        assert!(cfg.enabled);
        assert_eq!(cfg.order, Some(vec!["p1".to_string()]));
        let presets = as_mirror_presets(&json!([{ "id": "p1", "name": "P1", "url": "u", "supports_clone": true }, { "id": "bad" }]));
        assert_eq!(presets.len(), 1);
        assert!(presets[0].supports_clone);
    }
}
