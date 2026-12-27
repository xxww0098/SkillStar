//! Reusable heavy-compute and custom-drawing `nshm` components exported to TSX:
//! - [`SkyBackdrop`]: animated 20fps deep-space starfield drawn via Rust `Canvas`.
//! - [`UsageMeter`]: single unified quota meter (bar → pace line → countdown/expiry badge).
//! - [`MarkdownView`]: syntax-highlighted Markdown view backed by `nsh-base`.
//! - [`GallerySurface`]: debug-only visual verification gallery (`SKILLSTAR_GUI_GALLERY=1`).

use std::{cell::Cell, rc::Rc};

use nsh_core::{element::desktop::current_window, prelude::*};

use crate::{
    chrome::{markdown, usage_meter},
    i18n,
    shell,
    theme::{self, ThemeMode},
};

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
    let window = current_window();
    let active_flag = Rc::new(Cell::new(active.get_untracked()));
    let loop_active = Rc::clone(&active_flag);
    spawn(async move {
        loop {
            let run = loop_active.get() && shell::sky::running_in(Some(&window));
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
    effect(move || {
        active_flag.set(active.get());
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
    let last_parsed = std::rc::Rc::new(std::cell::RefCell::new((
        SharedString::default(),
        parse_usage_window_json(""),
    )));
    dynamic(move || {
        let raw = window_json.get();
        let parsed = {
            let mut slot = last_parsed.borrow_mut();
            if slot.0 != raw {
                slot.1 = parse_usage_window_json(raw.as_ref());
                slot.0 = raw;
            }
            slot.1.clone()
        };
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

#[cfg(test)]
mod tests {
    use std::{
        sync::atomic::{AtomicBool, AtomicU32, Ordering},
        time::Duration,
    };

    use nsh_core::{
        element::desktop::{current_window, window},
        platform::{ColorScheme, Idiom, Os},
        prelude::*,
    };
    use nsh_engine::{EngineConfig, Environment, Root};
    use nsh_testing::Headless;

    use super::sky_backdrop;
    use crate::{shell, test_support::WINDOW, theme};

    static SEEN_FRAME: AtomicU32 = AtomicU32::new(0);
    static MAIN_HANDLE_WAS_NONE: AtomicBool = AtomicBool::new(false);

    #[component]
    fn Harness() -> impl IntoElement {
        let active = signal(true);
        window().id("main").content(move || {
            crate::motion::refresh();
            theme::set_mode(theme::ThemeMode::Current);
            MAIN_HANDLE_WAS_NONE.store(shell::main_handle().is_none(), Ordering::SeqCst);
            let win = current_window();
            let hide_win = win.clone();
            effect(move || {
                SEEN_FRAME.store(shell::sky::frame().get().0, Ordering::SeqCst);
            });
            view()
                .size_full()
                .relative()
                .flex()
                .flex_col()
                .child(sky_backdrop().mode("current").active(active))
                .child(text(move || format!("frame:{}", shell::sky::frame().get().0)))
                .child(
                    view()
                        .test_id("pause")
                        .w(px(80.0))
                        .h(px(28.0))
                        .child(text("pause"))
                        .on_press(move |_: &PressEvent| active.set(false)),
                )
                .child(
                    view()
                        .test_id("resume-hidden")
                        .w(px(120.0))
                        .h(px(28.0))
                        .child(text("resume-hidden"))
                        .on_press(move |_: &PressEvent| {
                            active.set(true);
                            hide_win.hide();
                        }),
                )
                .into_element()
        })
    }

    #[test]
    fn sky_backdrop_advances_frames_in_focused_window_and_pauses_when_inactive()
    -> Result<(), String> {
        SEEN_FRAME.store(0, Ordering::SeqCst);
        MAIN_HANDLE_WAS_NONE.store(false, Ordering::SeqCst);
        let mut app = Headless::start(EngineConfig {
            viewport: WINDOW,
            environment: Environment {
                os: Os::MacOs,
                idiom: Idiom::Desktop,
                color_scheme: ColorScheme::Dark,
                reduce_motion: false,
                ..Environment::default()
            },
            ..EngineConfig::new(Root::of::<Harness>())
        })
        .map_err(|error| error.to_string())?;

        app.wait_for("id:shell-sky")?;
        // 模拟 TSX `<Window id="main">`：没有走 `shell::windows::main_window()`，
        // 引擎线程上的 `shell::main_handle()` 为 None，星空仍须通过 `current_window()` 推进。
        assert!(MAIN_HANDLE_WAS_NONE.load(Ordering::SeqCst));
        app.wait_until(
            "sky frames advance",
            Duration::from_secs(2),
            |_screen| SEEN_FRAME.load(Ordering::SeqCst) >= 2,
        )?;

        app.press("id:pause")?;
        app.wait(shell::sky::frame_delay() + Duration::from_millis(20))?;
        let paused_at = SEEN_FRAME.load(Ordering::SeqCst);
        app.wait(Duration::from_millis(180))?;
        assert_eq!(
            SEEN_FRAME.load(Ordering::SeqCst),
            paused_at,
            "sky must pause when active is false"
        );

        app.press("id:resume-hidden")?;
        app.wait(shell::sky::frame_delay() + Duration::from_millis(20))?;
        let hidden_at = SEEN_FRAME.load(Ordering::SeqCst);
        app.wait(Duration::from_millis(180))?;
        assert_eq!(
            SEEN_FRAME.load(Ordering::SeqCst),
            hidden_at,
            "sky must pause when the window is hidden"
        );
        Ok(())
    }
}
