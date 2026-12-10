//! GUI preferences and proxy settings. Accounts and Settings update different keys
//! in the same preferences map. The settings file cache serializes those edits.

use super::settings_file::SettingsFile;
use std::path::{Path, PathBuf};

use nsh_core::JsonValue;
use nsh_core::prelude::*;

use nsh_core::element::__private::JsonMap;

/// The settings base seam (`Settings` in TSX).
#[module]
pub struct Settings;

/// The key the accounts page's staggered auto-refresh cycle lives under.
/// Missing key defaults to `DEFAULT_ACCOUNTS_AUTO_REFRESH_MS` (5 minutes); an
/// explicit `null` or `0` means the user turned auto-refresh off.
const ACCOUNTS_AUTO_REFRESH_KEY: &str = "accounts_auto_refresh_ms";
const DEFAULT_ACCOUNTS_AUTO_REFRESH_MS: u64 = 300_000;
/// User-facing agent order shared by the accounts rail and the quota popover.
/// Missing key means "registry order". Capped so a corrupt file cannot grow the list.
const ACCOUNTS_AGENT_ORDER_KEY: &str = "accounts_agent_order";
const AGENT_ORDER_LIMIT: usize = 64;
const AGENT_ID_LIMIT: usize = 64;
/// Per-agent account card order shared by the accounts workbench and quota popover.
/// Missing key means "default sort". Capped so a corrupt file cannot grow the map.
const ACCOUNTS_CARD_ORDER_KEY: &str = "accounts_card_order";
const ACCOUNT_ORDER_LIMIT: usize = 512;
const ACCOUNT_ID_LIMIT: usize = 128;
const TRAY_QUOTA_ENABLED_KEY: &str = "tray_quota_enabled";
const LEGACY_TRAY_SHOW_PERCENT_KEY: &str = "tray_show_percent";

/// The on-disk `gui_prefs.json` shape: the three base fields the settings
/// page owns plus the accounts page's auto-refresh cycle. Every field is
/// defaulted on read, so a file written by an older build keeps loading.
struct GuiPrefs {
    language: String,
    background_style: String,
    background_run: bool,
    accounts_auto_refresh_ms: Option<u64>,
}

impl Default for GuiPrefs {
    fn default() -> Self {
        Self {
            language: "zh-CN".into(),
            background_style: "current".into(),
            background_run: false,
            accounts_auto_refresh_ms: Some(DEFAULT_ACCOUNTS_AUTO_REFRESH_MS),
        }
    }
}

fn prefs_path() -> PathBuf {
    ss_core::infra::paths::config_dir().join("gui_prefs.json")
}

type PrefsMap = JsonMap<String, JsonValue>;
static PREFS: SettingsFile<PrefsMap> =
    SettingsFile::new("ss-gui-prefs-writer", read_map_from_disk, |path, map| {
        let mut bytes = serde_json::to_vec_pretty(map).map_err(|err| err.to_string())?;
        bytes.push(b'\n');
        ss_core::infra::fs_ops::atomic_write(path, &bytes).map_err(|err| err.to_string())
    });

fn read_map_from_disk(path: &Path) -> JsonMap<String, JsonValue> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|raw| match raw {
            JsonValue::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

fn read_raw() -> PrefsMap {
    PREFS.read(&prefs_path())
}

fn mutate_raw(edit: impl FnOnce(&mut PrefsMap)) -> Result<(), String> {
    PREFS.edit(prefs_path(), edit)
}

fn sanitize_agent_order<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut order = Vec::new();
    for id in ids {
        let id = id.trim();
        if id.is_empty() || id.len() > AGENT_ID_LIMIT {
            continue;
        }
        if order.iter().any(|seen| seen == id) {
            continue;
        }
        order.push(id.to_owned());
        if order.len() == AGENT_ORDER_LIMIT {
            break;
        }
    }
    order
}

fn accounts_agent_order(raw: &PrefsMap) -> Vec<String> {
    let Some(JsonValue::Array(items)) = raw.get(ACCOUNTS_AGENT_ORDER_KEY) else {
        return Vec::new();
    };
    sanitize_agent_order(items.iter().filter_map(|item| item.as_str()))
}

fn sanitize_account_ids<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut order = Vec::new();
    for id in ids {
        let id = id.trim();
        if id.is_empty() || id.len() > ACCOUNT_ID_LIMIT {
            continue;
        }
        if order.iter().any(|seen| seen == id) {
            continue;
        }
        order.push(id.to_owned());
        if order.len() == ACCOUNT_ORDER_LIMIT {
            break;
        }
    }
    order
}

fn sanitize_card_order(value: &JsonValue) -> JsonMap<String, JsonValue> {
    let Some(map) = value.as_object() else {
        return JsonMap::new();
    };
    let mut out = JsonMap::new();
    for (agent, entries) in map {
        let agent = agent.trim();
        if agent.is_empty() || agent.len() > AGENT_ID_LIMIT {
            continue;
        }
        let Some(items) = entries.as_array() else {
            continue;
        };
        let ids = sanitize_account_ids(items.iter().filter_map(|item| item.as_str()));
        if ids.is_empty() {
            continue;
        }
        out.insert(
            agent.to_owned(),
            JsonValue::Array(ids.into_iter().map(JsonValue::String).collect()),
        );
        if out.len() == AGENT_ORDER_LIMIT {
            break;
        }
    }
    out
}

fn accounts_card_order(raw: &PrefsMap) -> JsonValue {
    JsonValue::Object(
        raw.get(ACCOUNTS_CARD_ORDER_KEY)
            .map(sanitize_card_order)
            .unwrap_or_default(),
    )
}

fn read_prefs() -> GuiPrefs {
    let raw = read_raw();
    let fallback = GuiPrefs::default();
    let accounts_auto_refresh_ms = match raw.get(ACCOUNTS_AUTO_REFRESH_KEY) {
        None => fallback.accounts_auto_refresh_ms,
        Some(JsonValue::Null) => None,
        Some(v) => v.as_u64().filter(|&ms| ms > 0),
    };
    GuiPrefs {
        language: raw
            .get("language")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .unwrap_or(fallback.language),
        background_style: raw
            .get("background_style")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .unwrap_or(fallback.background_style),
        background_run: raw
            .get("background_run")
            .and_then(|v| v.as_bool())
            .unwrap_or(fallback.background_run),
        accounts_auto_refresh_ms,
    }
}

fn prefs_value(prefs: &GuiPrefs) -> JsonValue {
    let mut map = JsonMap::new();
    map.insert(
        "language".to_owned(),
        JsonValue::String(prefs.language.clone()),
    );
    map.insert(
        "background_style".to_owned(),
        JsonValue::String(prefs.background_style.clone()),
    );
    map.insert(
        "background_run".to_owned(),
        JsonValue::Bool(prefs.background_run),
    );
    JsonValue::Object(map)
}

static PROXY: SettingsFile<ss_core::config::proxy::ProxyConfig> = SettingsFile::new(
    "ss-gui-proxy-writer",
    |path| ss_core::config::proxy::load_config_at(path).unwrap_or_default(),
    |path, value| {
        ss_core::config::proxy::write_config_at(path, value).map_err(|err| format!("{err:#}"))
    },
);

#[cfg(test)]
fn field_str(value: &JsonValue, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|item| item.as_str())
        .map(str::to_owned)
}

#[cfg(test)]
fn field_bool(value: &JsonValue, key: &str) -> Option<bool> {
    value.get(key).and_then(|item| item.as_bool())
}

#[module]
impl Settings {
    /// Inline `data:image/png;base64,…` URI for the 32px sidebar brand mark.
    /// Pure, synchronous, backed by the embedded `assets/icon.png`.
    pub fn brand_icon_data_uri() -> String {
        crate::brand_icon_data_uri().to_owned()
    }

    /// Inline `data:image/svg+xml;base64,…` URI for the monochrome menu-bar /
    /// status-bar template icon (`assets/tray-icon.svg`). Pure, synchronous.
    pub fn tray_icon_data_uri() -> String {
        crate::tray_icon_data_uri().to_owned()
    }

    /// Inline `data:image/svg+xml;base64,…` URI for an agent brand icon.
    /// When `light` is true, monochrome dark-ink SVGs (`#e8eef8`) are
    /// recolored to paper foreground (`#18181b`). Pure, synchronous.
    pub fn agent_icon_data_uri(id: String, light: bool) -> String {
        crate::agent_icons::agent_icon_data_uri(&id, light)
    }

    /// Pure in-memory lookup for an already-loaded GitHub owner avatar `data:image/…` URI.
    pub fn peek_github_avatar_data_uri(owner: String) -> Option<String> {
        crate::repo_avatars::peek_github_avatar_data_uri(&owner)
    }

    /// Load a GitHub owner avatar `data:image/…` URI from `cache_dir()/avatars/{owner}.png`,
    /// fetching via `probe_http_client` on cache miss.
    pub async fn load_github_avatar_data_uri(owner: String) -> Option<String> {
        crate::repo_avatars::load_github_avatar_data_uri(&owner).await
    }

    /// Read `gui_prefs.json`: missing file or malformed JSON falls back to
    /// the defaults, never an error — the settings page must always open.
    /// Returns the three base fields this page renders; the accounts page's
    /// cycle has its own reader (`load_accounts_auto_refresh`). Read-only.
    pub fn load_prefs() -> JsonValue {
        prefs_value(&read_prefs())
    }

    /// Persist the three base prefs fields: pretty JSON, parent directory
    /// created on demand. Read-modify-write, because the accounts page saves
    /// into the same file — its `accounts_auto_refresh_ms` must survive a
    /// write from this page.
    pub fn save_prefs(
        language: String,
        background_style: String,
        background_run: bool,
    ) -> Result<(), String> {
        mutate_raw(|raw| {
            raw.insert("language".to_owned(), JsonValue::String(language));
            raw.insert(
                "background_style".to_owned(),
                JsonValue::String(background_style),
            );
            raw.insert("background_run".to_owned(), JsonValue::Bool(background_run));
        })
    }

    /// The accounts page's staggered auto-refresh cycle in ms (`null` = off;
    /// a file without the key defaults to 5 minutes). Read-only.
    pub fn load_accounts_auto_refresh() -> Option<u64> {
        read_prefs().accounts_auto_refresh_ms
    }

    /// Persist that cycle. `None` stores explicit `null` so "off" survives
    /// restarts instead of falling back to the 5-minute default. Read-modify-write,
    /// same discipline as `save_prefs`: the settings page's three fields stay untouched.
    pub fn save_accounts_auto_refresh(ms: Option<u64>) -> Result<(), String> {
        mutate_raw(|raw| match ms {
            Some(ms) => {
                raw.insert(
                    ACCOUNTS_AUTO_REFRESH_KEY.to_owned(),
                    JsonValue::Number(ms.into()),
                );
            }
            None => {
                raw.insert(ACCOUNTS_AUTO_REFRESH_KEY.to_owned(), JsonValue::Null);
            }
        })
    }

    /// Agent ids in the order the accounts rail and the quota popover share.
    /// A missing key, a non-array, or a file of junk is an empty list: the UI
    /// then keeps `Agent::supported()` order. Read-only.
    pub fn load_accounts_agent_order() -> Vec<String> {
        accounts_agent_order(&read_raw())
    }

    /// Persist that order. Blank, over-long, and duplicate ids are dropped.
    /// Read-modify-write, same discipline as `save_prefs`: the other keys stay.
    pub fn save_accounts_agent_order(order: Vec<String>) -> Result<(), String> {
        let cleaned = sanitize_agent_order(order.iter().map(String::as_str));
        let value = JsonValue::Array(cleaned.into_iter().map(JsonValue::String).collect());
        mutate_raw(|raw| {
            raw.insert(ACCOUNTS_AGENT_ORDER_KEY.to_owned(), value);
        })
    }

    /// Per-agent account card order map shared by the accounts workbench and the quota popover.
    /// A missing key, non-object, or corrupt entries degrade cleanly to an empty object `{}`. Read-only.
    pub fn load_accounts_card_order() -> JsonValue {
        accounts_card_order(&read_raw())
    }

    /// Persist the per-agent account card order map. Blank, over-long, duplicate ids,
    /// empty arrays, and non-array agent entries are dropped. Read-modify-write preserves other keys.
    pub fn save_accounts_card_order(order: JsonValue) -> Result<(), String> {
        let cleaned = JsonValue::Object(sanitize_card_order(&order));
        mutate_raw(|raw| {
            raw.insert(ACCOUNTS_CARD_ORDER_KEY.to_owned(), cleaned);
        })
    }

    /// Read the menu-bar / system-tray quota popover preference from
    /// `gui_prefs.json` (`enabled` defaults to `true`).
    pub fn load_tray_quota_prefs() -> JsonValue {
        let raw = read_raw();
        let enabled = raw
            .get(TRAY_QUOTA_ENABLED_KEY)
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let mut map = JsonMap::new();
        map.insert("enabled".to_owned(), JsonValue::Bool(enabled));
        JsonValue::Object(map)
    }

    /// Persist the menu-bar / system-tray quota popover preference into
    /// `gui_prefs.json` without touching base prefs or auto-refresh cycle.
    pub fn save_tray_quota_prefs(enabled: bool) -> Result<(), String> {
        mutate_raw(|raw| {
            raw.insert(TRAY_QUOTA_ENABLED_KEY.to_owned(), JsonValue::Bool(enabled));
            raw.remove(LEGACY_TRAY_SHOW_PERCENT_KEY);
        })
    }

    /// Wait for the next mouse-down outside the tray quota popover on macOS.
    /// Resolves `true` when an outside click occurs, `false` when cancelled
    /// or on platforms where native window blur handles dismissal.
    pub async fn wait_popover_outside_click() -> bool {
        crate::popover_dismiss::wait_outside_click().await
    }

    /// Cancel any pending `wait_popover_outside_click` watcher and uninstall
    /// its AppKit event monitors.
    pub fn cancel_popover_outside_click() {
        crate::popover_dismiss::cancel_outside_click();
    }

    /// True when a mouse-down just landed inside the quota popover, so the
    /// panel's blur from that same press is not an outside click.
    pub fn popover_press_guards_blur() -> bool {
        crate::popover_dismiss::popover_press_guards_blur()
    }

    /// Read `proxy.json` (`proxy::load_config` parity — the identical domain
    /// call the GPUI page makes). A missing file returns the defaults,
    /// including the default `NO_PROXY` bypass list. Backed by in-memory cache.
    pub fn load_proxy() -> JsonValue {
        let config = PROXY.read(&ss_core::infra::paths::proxy_config_path());
        serde_json::to_value(&config).unwrap_or(JsonValue::Null)
    }

    /// Persist the proxy configuration (`proxy::save_config` parity, atomic
    /// write via `ss_core::infra::fs_ops` on a background writer thread).
    /// Accepts the same JSON shape `load_proxy` returns; unknown `proxy_type`
    /// strings load back as `http` (the domain's loose parse).
    pub fn save_proxy(config: JsonValue) -> Result<(), String> {
        let parsed: ss_core::config::proxy::ProxyConfig =
            serde_json::from_value(config).map_err(|err| format!("{err:#}"))?;
        PROXY.replace(ss_core::infra::paths::proxy_config_path(), parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ACCOUNTS_AUTO_REFRESH_KEY, DEFAULT_ACCOUNTS_AUTO_REFRESH_MS, Settings, field_bool,
        field_str,
    };

    use crate::test_support::IsolatedDataDir;

    /// prefs.rs load parity: no file means the three defaults, and a
    /// malformed file degrades the same way instead of failing the page.
    #[test]
    fn missing_or_broken_prefs_load_the_defaults() {
        let _iso = IsolatedDataDir::new();
        let first = Settings::load_prefs();
        assert_eq!(field_str(&first, "language").as_deref(), Some("zh-CN"));
        assert_eq!(
            field_str(&first, "background_style").as_deref(),
            Some("current")
        );
        assert_eq!(field_bool(&first, "background_run"), Some(false));

        let path = ss_core::infra::paths::config_dir().join("gui_prefs.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not json").unwrap();
        let broken = Settings::load_prefs();
        assert_eq!(field_str(&broken, "language").as_deref(), Some("zh-CN"));
        assert_eq!(field_bool(&broken, "background_run"), Some(false));
    }

    /// prefs.rs save parity: all three fields survive the round trip, and
    /// the file lands inside the sandbox's config dir (never real $HOME).
    #[test]
    fn prefs_round_trip_keeps_every_field() {
        let _iso = IsolatedDataDir::new();
        Settings::save_prefs("en".into(), "paper".into(), true).unwrap();
        let loaded = Settings::load_prefs();
        assert_eq!(field_str(&loaded, "language").as_deref(), Some("en"));
        assert_eq!(
            field_str(&loaded, "background_style").as_deref(),
            Some("paper")
        );
        assert_eq!(field_bool(&loaded, "background_run"), Some(true));

        let path = ss_core::infra::paths::config_dir().join("gui_prefs.json");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("\"background_run\": true"),
            "pretty JSON on disk"
        );
    }

    /// The accounts page's cycle shares `gui_prefs.json` with the settings
    /// page: missing key defaults to 5 minutes, explicit values round-trip
    /// and survive a base-prefs save, and explicit "off" persists as `null`.
    #[test]
    fn accounts_auto_refresh_survives_a_base_prefs_save() {
        let _iso = IsolatedDataDir::new();
        assert_eq!(
            Settings::load_accounts_auto_refresh(),
            Some(DEFAULT_ACCOUNTS_AUTO_REFRESH_MS)
        );

        Settings::save_accounts_auto_refresh(Some(60_000)).unwrap();
        assert_eq!(Settings::load_accounts_auto_refresh(), Some(60_000));

        // 设置页只写它自己的三个字段：账号页的选择必须留在同一份文件里。
        Settings::save_prefs("en".into(), "paper".into(), true).unwrap();
        assert_eq!(Settings::load_accounts_auto_refresh(), Some(60_000));
        assert_eq!(
            field_str(&Settings::load_prefs(), "language").as_deref(),
            Some("en")
        );

        // 显式关闭写入 null，重启后仍保持关闭而非回退到默认 5 分钟；基础字段原样保留。
        Settings::save_accounts_auto_refresh(None).unwrap();
        assert_eq!(Settings::load_accounts_auto_refresh(), None);
        Settings::save_prefs("en".into(), "paper".into(), false).unwrap();
        assert_eq!(Settings::load_accounts_auto_refresh(), None);

        let tray_defaults = Settings::load_tray_quota_prefs();
        assert_eq!(field_bool(&tray_defaults, "enabled"), Some(true));
        Settings::save_tray_quota_prefs(false).unwrap();
        let tray_saved = Settings::load_tray_quota_prefs();
        assert_eq!(field_bool(&tray_saved, "enabled"), Some(false));
        let text =
            std::fs::read_to_string(ss_core::infra::paths::config_dir().join("gui_prefs.json"))
                .unwrap();
        assert!(
            text.contains(&format!("\"{ACCOUNTS_AUTO_REFRESH_KEY}\": null")),
            "off persists explicit null: {text}"
        );
        assert!(
            text.contains("\"language\": \"en\""),
            "base fields stay: {text}"
        );
    }

    /// The shared rail / quota order is its own key: junk is dropped, a
    /// non-array reads back as "no custom order", and a settings-page save
    /// does not wipe it.
    #[test]
    fn accounts_agent_order_survives_a_base_prefs_save() {
        let _iso = IsolatedDataDir::new();
        assert!(Settings::load_accounts_agent_order().is_empty());

        Settings::save_accounts_agent_order(vec![
            "cursor".into(),
            "  ".into(),
            "codex".into(),
            "cursor".into(),
            "x".repeat(80),
        ])
        .unwrap();
        assert_eq!(
            Settings::load_accounts_agent_order(),
            vec!["cursor".to_owned(), "codex".to_owned()]
        );

        Settings::save_prefs("en".into(), "paper".into(), true).unwrap();
        assert_eq!(
            Settings::load_accounts_agent_order(),
            vec!["cursor".to_owned(), "codex".to_owned()]
        );
        assert_eq!(
            field_str(&Settings::load_prefs(), "language").as_deref(),
            Some("en")
        );

        let path = ss_core::infra::paths::config_dir().join("gui_prefs.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        raw["accounts_agent_order"] = serde_json::json!("codex");
        std::fs::write(&path, serde_json::to_string_pretty(&raw).unwrap()).unwrap();
        assert!(
            Settings::load_accounts_agent_order().is_empty(),
            "a non-array is the registry order, not a parse error"
        );
    }

    #[test]
    fn accounts_card_order_survives_a_base_prefs_save() {
        let _iso = IsolatedDataDir::new();
        let initial = Settings::load_accounts_card_order();
        assert_eq!(initial, nsh_core::JsonValue::Object(Default::default()));

        let dirty = serde_json::json!({
            " codex ": [" a1 ", "  ", "a2", "a1", "x".repeat(200), 42],
            "  ": ["b1"],
            "cursor": "not-an-array",
            "kiro": ["  ", ""],
            "zcode": ["z1", "z2"]
        });
        Settings::save_accounts_card_order(dirty).unwrap();

        let expected = serde_json::json!({
            "codex": ["a1", "a2"],
            "zcode": ["z1", "z2"]
        });
        assert_eq!(Settings::load_accounts_card_order(), expected);

        Settings::save_prefs("en".into(), "paper".into(), true).unwrap();
        assert_eq!(Settings::load_accounts_card_order(), expected);
        assert_eq!(
            field_str(&Settings::load_prefs(), "language").as_deref(),
            Some("en")
        );

        let path = ss_core::infra::paths::config_dir().join("gui_prefs.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        raw["accounts_card_order"] = serde_json::json!(["bad"]);
        std::fs::write(&path, serde_json::to_string_pretty(&raw).unwrap()).unwrap();
        assert_eq!(
            Settings::load_accounts_card_order(),
            nsh_core::JsonValue::Object(Default::default()),
            "a non-object is an empty card order, not a parse error"
        );
    }

    /// proxy.rs parity through the same domain calls the GPUI page makes:
    /// defaults on a missing file, full round trip on a written one, and
    /// `socks5h` stays distinct from `socks5` across the wire.
    #[test]
    fn proxy_round_trips_through_the_domain_config() {
        let _iso = IsolatedDataDir::new();
        let defaults = Settings::load_proxy();
        assert_eq!(field_bool(&defaults, "enabled"), Some(false));
        assert_eq!(field_str(&defaults, "proxy_type").as_deref(), Some("http"));
        assert_eq!(defaults.get("port").and_then(|v| v.as_u64()), Some(7897));
        assert!(
            field_str(&defaults, "bypass")
                .unwrap()
                .contains(".deepseek.com"),
            "the default NO_PROXY list ships with a missing file"
        );

        let mut config = defaults.clone();
        if let Some(map) = config.as_object_mut() {
            map.insert("enabled".to_owned(), nsh_core::JsonValue::Bool(true));
            map.insert(
                "proxy_type".to_owned(),
                nsh_core::JsonValue::String("socks5h".into()),
            );
            map.insert(
                "host".to_owned(),
                nsh_core::JsonValue::String("127.0.0.1".into()),
            );
            map.insert("port".to_owned(), nsh_core::JsonValue::from(1080u64));
            map.insert(
                "username".to_owned(),
                nsh_core::JsonValue::String("alice".into()),
            );
        }
        Settings::save_proxy(config).unwrap();
        let saved = Settings::load_proxy();
        assert_eq!(field_bool(&saved, "enabled"), Some(true));
        assert_eq!(field_str(&saved, "proxy_type").as_deref(), Some("socks5h"));
        assert_eq!(field_str(&saved, "host").as_deref(), Some("127.0.0.1"));
        assert_eq!(saved.get("port").and_then(|v| v.as_u64()), Some(1080));
        assert_eq!(field_str(&saved, "username").as_deref(), Some("alice"));
    }
}
