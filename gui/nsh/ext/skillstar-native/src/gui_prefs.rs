//! `gui_prefs.json`（`config_dir()` 下）的界面偏好：语言、画布、后台运行、
//! Dock 图标、托盘额度窗。壳启动（[`crate::run`]）和设置页读写它；别的模块写在
//! 同一文件里的字段（`accounts_*` 等）原样保留。

use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::tray_quota_prefs::parse_tray_quota_prefs;

/// `gui_prefs.json` 的界面字段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiPrefs {
    /// `"zh-CN"` / `"en"`。
    pub language: String,
    /// `"current"`（深色）/ `"paper"`（浅色）。
    pub background_style: String,
    /// 关主窗后留在后台（菜单栏 / 托盘）。
    pub background_run: bool,
    /// 托盘额度下拉窗。
    pub tray_quota_enabled: bool,
    /// 只在 macOS 有效：关掉后应用不进 Dock 与 ⌘Tab，只留菜单栏图标。
    pub dock_icon: bool,
}

impl Default for GuiPrefs {
    fn default() -> Self {
        Self {
            language: "zh-CN".to_string(),
            background_style: "current".to_string(),
            background_run: false,
            tray_quota_enabled: true,
            dock_icon: true,
        }
    }
}

impl GuiPrefs {
    /// 是否浅色画布（`background_style == "paper"`；别的值都按深色）。
    pub fn is_paper(&self) -> bool {
        self.background_style == "paper"
    }
}

fn gui_prefs_path() -> PathBuf {
    ss_core::infra::paths::config_dir().join("gui_prefs.json")
}

/// 读整份文件；读不到或不是对象都当空文件（首屏一律回落默认）。
fn read_map() -> Map<String, Value> {
    let parsed = std::fs::read_to_string(gui_prefs_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    match parsed {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn write_map(map: &Map<String, Value>) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(map).map_err(|error| error.to_string())?;
    text.push('\n');
    ss_core::infra::fs_ops::atomic_write(&gui_prefs_path(), text.as_bytes())
        .map_err(|error| error.to_string())
}

/// 盘上的界面偏好。读失败一律回落默认。
pub fn load() -> GuiPrefs {
    let map = read_map();
    GuiPrefs {
        language: map
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or("zh-CN")
            .to_string(),
        background_style: map
            .get("background_style")
            .and_then(Value::as_str)
            .unwrap_or("current")
            .to_string(),
        background_run: map
            .get("background_run")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        tray_quota_enabled: parse_tray_quota_prefs(
            map.get("tray_quota_enabled").and_then(Value::as_bool),
        )
        .enabled,
        // 缺键或类型不对都按「显示 Dock 图标」读，升级上来的用户看到的和从前一样。
        dock_icon: map
            .get("dock_icon")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    }
}

/// 写回界面四字段（语言、画布、后台运行、Dock 图标），保留文件里的其它字段。
/// `prefs.tray_quota_enabled` 不在这里写，见 [`save_tray_quota_enabled`]。
pub fn save(prefs: &GuiPrefs) -> Result<(), String> {
    let mut map = read_map();
    map.insert("language".to_string(), Value::String(prefs.language.clone()));
    map.insert(
        "background_style".to_string(),
        Value::String(prefs.background_style.clone()),
    );
    map.insert("background_run".to_string(), Value::Bool(prefs.background_run));
    map.insert("dock_icon".to_string(), Value::Bool(prefs.dock_icon));
    write_map(&map)
}

/// 只写 `tray_quota_enabled`（顺手清掉早先的 `tray_show_percent`），不动其它字段。
pub fn save_tray_quota_enabled(enabled: bool) -> Result<(), String> {
    let mut map = read_map();
    map.insert("tray_quota_enabled".to_string(), Value::Bool(enabled));
    map.remove("tray_show_percent");
    write_map(&map)
}
