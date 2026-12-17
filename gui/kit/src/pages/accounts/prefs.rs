//! 账号页偏好切片（gui_prefs.json）的纯校验：旧文件 / 手改值按关闭或空处理。

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::pages::accounts::auto_refresh::{DEFAULT_AUTO_REFRESH_MS, normalize_auto_refresh_ms};
use crate::pages::accounts::state::AccountOrderMap;

/// `gui_prefs.json` 里账号页自动刷新周期那个键。
pub const ACCOUNTS_AUTO_REFRESH_KEY: &str = "accounts_auto_refresh_ms";

/// 读回的 `accounts_auto_refresh_ms`：缺键 → 默认 5 分钟；显式 null → 关闭；
/// 其它只认 `AUTO_REFRESH_OPTIONS` 里的周期，旧值 / 手改值按关闭处理。
pub fn auto_refresh_from_prefs(saved: Option<&Value>) -> Option<i64> {
    match saved {
        None => Some(DEFAULT_AUTO_REFRESH_MS),
        Some(Value::Null) => None,
        Some(value) => normalize_auto_refresh_ms(value.as_i64()),
    }
}

fn gui_prefs_path() -> PathBuf {
    ss_core::infra::paths::config_dir().join("gui_prefs.json")
}

fn read_gui_prefs_map() -> Map<String, Value> {
    let parsed = std::fs::read_to_string(gui_prefs_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    match parsed {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// 从 `gui_prefs.json` 读 `accounts_auto_refresh_ms`（缺键按默认 5 分钟）。
pub fn load_auto_refresh_ms() -> Option<i64> {
    let map = read_gui_prefs_map();
    auto_refresh_from_prefs(map.get(ACCOUNTS_AUTO_REFRESH_KEY))
}

/// 写 `accounts_auto_refresh_ms`：先读整张表、只替换自己的键（设置页也写这份文件）。
/// `None` 写显式 null，让「关闭」跨重启保留。
pub fn save_auto_refresh_ms(ms: Option<i64>) -> Result<(), String> {
    let mut map = writable_prefs()?;
    map.insert(
        ACCOUNTS_AUTO_REFRESH_KEY.to_string(),
        ms.map_or(Value::Null, Value::from),
    );
    write_prefs(&map)
}

fn writable_prefs() -> Result<Map<String, Value>, String> {
    match std::fs::read(gui_prefs_path()) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|err| err.to_string()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(err) => Err(err.to_string()),
    }
}

pub(super) fn save_order(agents: &[String], accounts: &AccountOrderMap) -> Result<(), String> {
    let mut map = writable_prefs()?;
    map.insert("accounts_agent_order".into(), serde_json::json!(agents));
    map.insert("accounts_card_order".into(), serde_json::json!(accounts));
    write_prefs(&map)
}

fn write_prefs(map: &Map<String, Value>) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(map).map_err(|error| error.to_string())?;
    text.push('\n');
    ss_core::infra::fs_ops::atomic_write(&gui_prefs_path(), text.as_bytes())
        .map_err(|error| error.to_string())
}

/// 读回的 agent 顺序：只留非空字符串；不是数组时给空。
pub fn sanitize_agent_order(saved: &Value) -> Vec<String> {
    let Some(items) = saved.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| item.as_str())
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// 读回的账号卡顺序：必须是对象；每个 agent 的 ids 只留非空字符串，清空后的桶丢掉。
pub fn sanitize_account_order(saved: &Value) -> AccountOrderMap {
    let Some(object) = saved.as_object() else {
        return BTreeMap::new();
    };
    let mut out = AccountOrderMap::new();
    for (agent, ids) in object {
        let Some(items) = ids.as_array() else {
            continue;
        };
        let clean: Vec<String> = items
            .iter()
            .filter_map(|item| item.as_str())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect();
        if !clean.is_empty() {
            out.insert(agent.clone(), clean);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn agent_order_keeps_only_non_empty_strings() {
        let value = json!([1, "codex", "", null, "claude"]);
        assert_eq!(
            sanitize_agent_order(&value),
            vec!["codex".to_string(), "claude".to_string()]
        );
        assert!(sanitize_agent_order(&json!({"a": 1})).is_empty());
    }

    #[test]
    fn account_order_sanitizes_each_bucket_and_drops_empty() {
        let value = json!({"codex": ["b", "", 3, "a"], "claude": [], "x": "no"});
        let out = sanitize_account_order(&value);
        assert_eq!(out.len(), 1);
        assert_eq!(
            out.get("codex").map(Vec::as_slice),
            Some(["b".to_string(), "a".to_string()].as_slice())
        );
        assert!(sanitize_account_order(&json!([])).is_empty());
    }

    #[test]
    fn auto_refresh_pref_defaults_missing_key_to_five_minutes() {
        assert_eq!(auto_refresh_from_prefs(None), Some(DEFAULT_AUTO_REFRESH_MS));
        assert_eq!(auto_refresh_from_prefs(Some(&json!(null))), None);
        assert_eq!(auto_refresh_from_prefs(Some(&json!(60_000))), Some(60_000));
        assert_eq!(auto_refresh_from_prefs(Some(&json!(12_345))), None);
        assert_eq!(auto_refresh_from_prefs(Some(&json!("60000"))), None);
    }
}
