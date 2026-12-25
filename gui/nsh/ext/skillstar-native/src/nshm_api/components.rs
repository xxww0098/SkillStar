//! Reusable heavy-compute and custom-drawing `nshm` components exported to TSX:
//! - [`SkyBackdrop`]: animated 20fps deep-space starfield drawn via Rust `Canvas`.
//! - [`UsageMeter`]: single unified quota meter (bar → pace line → countdown/expiry badge).
//! - [`MarkdownView`]: syntax-highlighted Markdown view backed by `nsh-base`.
//! - [`GallerySurface`]: debug-only visual verification gallery (`SKILLSTAR_GUI_GALLERY=1`).

use std::cell::Cell;

use nsh_core::prelude::*;

use crate::{
    chrome::{markdown, usage_meter},
    i18n,
    shell,
    theme::{self, ThemeMode},
};

thread_local! {
    static SKY_TICK_STARTED: Cell<bool> = const { Cell::new(false) };
    static SKY_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Register reusable native visual components in `"skillstar-native"`.
pub fn register(registry: &mut Registry) {
    registry
        .register::<SkyBackdrop>()
        .register::<UsageMeter>()
        .register::<MarkdownView>()
        .register::<GallerySurface>();
}

fn parse_mode(mode: &str) -> ThemeMode {
    if mode == "paper" || mode == "light" {
        ThemeMode::Paper
    } else {
        ThemeMode::Current
    }
}

/// Props of [`SkyBackdrop`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct SkyBackdropProps {
    /// Theme mode (`"current"` / `"paper"` / `"dark"` / `"light"`).
    pub mode: Prop<SharedString>,
    /// Whether the sky animation loop should run.
    pub active: Prop<bool>,
}

/// Animated 20fps deep-space starfield backdrop drawn via Rust `Canvas`.
#[component]
pub fn SkyBackdrop(props: SkyBackdropProps) -> impl IntoElement {
    let active = props.active;
    let mode = props.mode;
    let start_loop = SKY_TICK_STARTED.with(|started| {
        if started.get() {
            false
        } else {
            started.set(true);
            true
        }
    });
    if start_loop {
        spawn(async move {
            loop {
                let run = SKY_ACTIVE.with(Cell::get)
                    && !theme::mode().get().is_light()
                    && crate::motion::motion_enabled();
                if run {
                    shell::sky::advance();
                }
                timer(if run {
                    shell::sky::frame_delay()
                } else {
                    shell::sky::idle_delay()
                })
                .await;
            }
        });
    }
    effect(move || {
        SKY_ACTIVE.with(|flag| flag.set(active.get()));
        let parsed = parse_mode(mode.get().as_ref());
        let current = untracked(|| theme::mode().get_untracked());
        if current != parsed {
            untracked(|| theme::set_mode(parsed));
        }
    });
    shell::sky::element()
}

/// Props of [`UsageMeter`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct UsageMeterProps {
    /// Serialized `UsageWindow` JSON payload.
    pub window_json: Prop<SharedString>,
    /// Locale tag (`"zh-CN"` / `"en"`).
    pub locale: Prop<SharedString>,
    /// Theme mode (`"current"` / `"paper"`).
    pub mode: Prop<SharedString>,
    /// Current UNIX timestamp in seconds.
    pub now_secs: Prop<f64>,
    /// Host variant (`"card"` / `"list"` / `"popover"`).
    pub host: Prop<SharedString>,
}

/// Unified quota meter component (bar → pace line → countdown/expiry badge).
#[component]
pub fn UsageMeter(props: UsageMeterProps) -> impl IntoElement {
    let window_json = props.window_json;
    let locale = props.locale;
    let mode = props.mode;
    let now_secs = props.now_secs;
    let host = props.host;
    dynamic(move || {
        let parsed = parse_usage_window_json(window_json.get().as_ref());
        let loc = i18n::normalize_locale(locale.get().as_ref());
        let th = parse_mode(mode.get().as_ref());
        let now = now_secs.get() as i64;
        let mh = match host.get().as_ref() {
            "list" => usage_meter::MeterHost::List,
            "popover" => usage_meter::MeterHost::Popover,
            _ => usage_meter::MeterHost::Card,
        };
        usage_meter::window_meter(&parsed, loc, th, now, mh)
    })
}

fn parse_usage_window_json(raw: &str) -> crate::pages::accounts::types::UsageWindow {
    use crate::pages::accounts::types::{UsageUnit, UsageWindow};
    let val: serde_json::Value = serde_json::from_str(raw).unwrap_or(serde_json::Value::Null);
    let unit = match val.get("unit").and_then(|v| v.as_str()) {
        Some("count") => UsageUnit::Count,
        Some("usd-cents") => UsageUnit::UsdCents,
        _ => UsageUnit::Percent,
    };
    UsageWindow {
        key: val
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or("window")
            .to_owned(),
        label: val
            .get("label")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned(),
        remaining_percent: val
            .get("remainingPercent")
            .or_else(|| val.get("remaining_percent"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        used: val.get("used").and_then(|v| v.as_f64()),
        total: val.get("total").and_then(|v| v.as_f64()),
        unit,
        resets_at: val
            .get("resetsAt")
            .or_else(|| val.get("resets_at"))
            .and_then(|v| v.as_i64()),
        starts_at: val
            .get("startsAt")
            .or_else(|| val.get("starts_at"))
            .and_then(|v| v.as_i64()),
        expiring: val
            .get("expiring")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        disabled: val
            .get("disabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    }
}

/// Props of [`MarkdownView`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct MarkdownViewProps {
    /// Markdown content to render with syntax highlighting.
    pub markdown: Prop<SharedString>,
    /// Theme mode (`"current"` / `"paper"`).
    pub mode: Prop<SharedString>,
}

/// Syntax-highlighted Markdown document view backed by `nsh-base`.
#[component]
pub fn MarkdownView(props: MarkdownViewProps) -> impl IntoElement {
    let md = props.markdown;
    let mode = props.mode;
    dynamic(move || {
        let th = parse_mode(mode.get().as_ref());
        view()
            .flex()
            .flex_col()
            .w_full()
            .text_color(theme::Token::Fg.color(th))
            .child(markdown::document(md.get()))
            .into_element()
    })
}

/// Debug-only gallery window for visual verification (`SKILLSTAR_GUI_GALLERY=1`).
#[component]
pub fn GallerySurface() -> impl IntoElement {
    #[cfg(debug_assertions)]
    {
        crate::gallery::gallery_window().into_element()
    }
    #[cfg(not(debug_assertions))]
    {
        view().into_element()
    }
}
