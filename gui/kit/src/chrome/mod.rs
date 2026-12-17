pub(crate) mod agent_rail;
pub(crate) mod detail;
pub(crate) mod field;
pub(crate) mod focus;
pub(crate) mod markdown;
pub(crate) mod picker;
pub(crate) mod source;

use crate::theme::{ThemeMode, Token};
use gpui_kit::*;

/// 提示条文字的最大宽度。更长的文字在断行点换行，一行放不下的长串在字素处硬断。
const TIP_MAX_WIDTH: f32 = 320.0;
/// 提示条与窗口两侧共让出的宽度：kit 提示条自带的 12 pt 外边距，加上定位器的 4 pt 窗口边距。
const TIP_VIEWPORT_INSET: f32 = 32.0;

/// 应用里提示条的唯一出口：页面不自己 new kit 的 `Tooltip`，长文案才会处处换行。
pub(crate) fn tip(
    label: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = label.into();
    move |window, cx| {
        component::tooltip::Tooltip::new(label.clone())
            .max_w(tip_max_width(window.viewport_size().width))
            .build(window, cx)
    }
}

/// 提示条的最大宽度：到不了 [`TIP_MAX_WIDTH`] 就让到窗口以内，托盘额度窗这类窄窗口里也不出界。
fn tip_max_width(viewport_width: Pixels) -> Pixels {
    px(TIP_MAX_WIDTH).min((viewport_width - px(TIP_VIEWPORT_INSET)).max(px(0.)))
}

/// Workspaces share the same border and outer geometry, including empty states.
pub(crate) fn workspace_pane(mode: ThemeMode) -> Div {
    div()
        .flex()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .mt(px(crate::layout::WORKSPACE_PANE_GAP))
        .rounded(px(crate::layout::PANEL_RADIUS))
        .border_1()
        .border_color(Token::BorderSoft.color(mode))
        .bg(Token::Panel.color(mode))
        .overflow_hidden()
}
pub(crate) mod reorder;

/// Anchor the deferred layer to its own trigger so wrapping the toolbar
/// does not change the menu's position relative to that button.
pub(crate) fn dropdown<V: 'static>(
    trigger: impl IntoElement,
    menu: Option<impl IntoElement>,
    align_right: bool,
    cx: &Context<V>,
    close: impl Fn(&mut V) + 'static,
) -> Div {
    menu_at(
        trigger,
        menu,
        if align_right {
            Anchor::BottomRight
        } else {
            Anchor::BottomLeft
        },
        cx,
        close,
    )
}

pub(crate) fn menu_at<V: 'static>(
    trigger: impl IntoElement,
    menu: Option<impl IntoElement>,
    corner: Anchor,
    cx: &Context<V>,
    close: impl Fn(&mut V) + 'static,
) -> Div {
    let root = div().relative().child(trigger);
    let Some(menu) = menu else { return root };
    // Outside press runs before click. Leave presses on the trigger to its own toggle.
    let trigger_bounds = std::rc::Rc::new(std::cell::Cell::new(None));
    let measure = trigger_bounds.clone();
    let root = root.on_children_prepainted(move |bounds, _, _| {
        measure.set(bounds.first().copied());
    });
    let panel = div()
        .absolute()
        .occlude()
        .shadow_lg()
        .on_mouse_down_out(cx.listener(move |view, event: &MouseDownEvent, _, cx| {
            if trigger_bounds
                .get()
                .is_some_and(|rect| rect.contains(&event.position))
            {
                return;
            }
            close(view);
            cx.notify();
        }))
        .child(menu);
    let panel = match corner {
        Anchor::TopLeft | Anchor::TopRight => panel.bottom(px(34.)),
        _ => panel.top(px(38.)),
    };
    let panel = if matches!(corner, Anchor::TopRight | Anchor::BottomRight) {
        panel.right(px(0.))
    } else {
        panel.left(px(0.))
    };
    root.child(deferred(panel).with_priority(1))
}

pub(crate) fn error_alert(mode: ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "xCircle",
        [
            Token::DangerFg,
            Token::Danger,
            Token::DangerBg,
            Token::DangerBorder,
        ],
    )
}

pub(crate) fn warning_alert(mode: ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "alertTriangle",
        [Token::Warn, Token::Warn, Token::WarnBg, Token::WarnBorder],
    )
}

pub(crate) fn info_alert(mode: ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "info",
        [Token::Info, Token::Info, Token::InfoBg, Token::InfoBorder],
    )
}

fn alert(
    mode: ThemeMode,
    id: &'static str,
    message: &str,
    glyph: &'static str,
    [ink, tone, bg, border]: [Token; 4],
) -> AnyElement {
    let ink = ink.color(mode);
    let (bg, border) = if mode.is_light() {
        (bg.color(mode), border.color(mode))
    } else {
        let color = tone.color(mode);
        (color.opacity(0.1), color.opacity(0.28))
    };
    div()
        .id(id)
        .role(Role::Alert)
        .aria_label(message.to_owned())
        .flex()
        .items_center()
        .gap(px(8.))
        .flex_shrink_0()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .child(crate::icons::icon(glyph, 14., ink))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(11.))
                .line_height(px(18.))
                .text_color(ink)
                .child(message.to_owned()),
        )
        .test_support()
        .into_any_element()
}

#[cfg(test)]
mod tests {
    // 不用 `use super::*`：它会把 gpui 的 `test` 属性宏带进来，抢在内置 `#[test]` 前面。
    use super::{TIP_MAX_WIDTH, tip_max_width};
    use gpui_kit::px;

    #[test]
    fn tip_width_caps_at_the_limit_on_wide_windows() {
        assert_eq!(
            tip_max_width(px(crate::layout::WINDOW_MIN_W)),
            px(TIP_MAX_WIDTH)
        );
    }

    #[test]
    fn tip_width_yields_to_narrower_windows() {
        // 托盘额度窗宽 340 pt。
        assert_eq!(tip_max_width(px(340.)), px(308.));
        // 窄到放不下两侧留白的窗口也不给出负宽度。
        assert_eq!(tip_max_width(px(20.)), px(0.));
    }

    /// 提示条只有 `tip` 这一个出口：页面里另起 kit 的 `Tooltip` 会丢掉宽度上限，长文案又横着铺开。
    #[test]
    fn tooltips_are_only_built_by_the_factory() {
        fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).expect("readable source directory") {
                let path = entry.expect("readable directory entry").path();
                if path.is_dir() {
                    sources(&path, found);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    found.push(path);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        sources(&root, &mut found);
        found.sort();
        let factory = root.join("chrome").join("mod.rs");
        let raw: Vec<_> = found
            .iter()
            .filter(|path| **path != factory)
            .filter(|path| {
                std::fs::read_to_string(*path)
                    .expect("readable source file")
                    .contains("Tooltip::new(")
            })
            .collect();
        assert!(
            raw.is_empty(),
            "build tooltips with chrome::tip; raw Tooltip::new in {raw:#?}"
        );
    }
}
