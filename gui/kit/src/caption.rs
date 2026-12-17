//! macOS 使用系统红黄绿按钮。Windows 的无标题栏窗口由 GPUI 绘制控件，
//! 通过 WindowControlArea 交给系统处理点击、拖动与最大化贴靠。

use crate::{i18n::Locale, layout::SHELL_GAP, theme::ThemeMode};
use gpui_kit::{
    App, Div, Global, InteractiveElement, IntoElement, MouseButton, ParentElement, Role,
    StatefulInteractiveElement, Styled, TestSupportExt as _, Window, WindowControlArea, div, px,
    rgb, rgba,
};

/// macOS traffic-light 车道高度（rail 顶部占位）。
pub const TRAFFIC_LIGHT_LANE: f32 = 36.0;

/// rail 顶部占位：平台在右上画窗口控件（Windows / GTK）时为 0，否则 36。
pub fn traffic_light_lane(caption_right: f32) -> f32 {
    if caption_right > 0.0 {
        0.0
    } else {
        TRAFFIC_LIGHT_LANE
    }
}

/// 页面 band 的右留白：caption 按钮宽 `caption_width`，页面离窗口 `SHELL_GAP`。
pub fn band_pad_right(caption_width: f32) -> f32 {
    (caption_width - SHELL_GAP).max(0.0)
}

const BUTTON_W: f32 = 46.;
const BUTTON_H: f32 = 44.;

struct WindowsCaption(Option<&'static str>);
impl Global for WindowsCaption {}

pub(crate) fn install_windows_controls(cx: &mut App) {
    let names = cx.text_system().all_font_names();
    let font = ["Segoe Fluent Icons", "Segoe MDL2 Assets"]
        .into_iter()
        .find(|name| names.iter().any(|n| n == name));
    cx.set_global(WindowsCaption(font));
}

pub(crate) fn right(window: &Window, cx: &App) -> f32 {
    if cx.has_global::<WindowsCaption>() && !window.is_fullscreen() {
        BUTTON_W * 3.
    } else {
        0.
    }
}

pub(crate) fn band(content: impl IntoElement, width: f32) -> gpui_kit::AnyElement {
    if width == 0. {
        return content.into_any_element();
    }
    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .pr(px(band_pad_right(width)))
        .child(content)
        .into_any_element()
}

// Only the free space participates in the native hit test. Inputs and
// dropdowns inside the toolbar must keep their own mouse events.
pub(crate) fn drag_space() -> Div {
    drag_region().flex_1().h(px(crate::toolbar::BAR_H))
}

fn drag_region() -> Div {
    let space = div();
    if cfg!(target_os = "windows") {
        space.window_control_area(WindowControlArea::Drag)
    } else {
        space.on_mouse_down(MouseButton::Left, |event, window, cx| {
            cx.stop_propagation();
            if event.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
    }
}

/// Restrict native hit testing to the exposed gutters. A full-width layer
/// behind the toolbar would also register input fields as draggable on Windows.
pub(crate) fn shell_gutters(rail_width: f32, caption_width: f32) -> Div {
    let end = SHELL_GAP + crate::layout::TOOLBAR_H + 24.;
    let side = |id: &'static str, top: f32| {
        drag_region()
            .id(id)
            .absolute()
            .top(px(top))
            .w(px(SHELL_GAP))
            .h(px(end - top))
            .test_support()
    };
    let right_top = if caption_width > 0. {
        BUTTON_H
    } else {
        SHELL_GAP
    };
    div()
        .absolute()
        .inset_0()
        .child(
            drag_region()
                .id("shell-top-drag")
                .absolute()
                .top_0()
                .left_0()
                .right(px(caption_width))
                .h(px(SHELL_GAP))
                .test_support(),
        )
        .child(side("shell-left-drag", SHELL_GAP).left_0())
        .child(side("shell-rail-drag", SHELL_GAP).left(px(SHELL_GAP + rail_width)))
        .child(side("shell-right-drag", right_top).right_0())
}

pub(crate) fn controls(
    window: &Window,
    cx: &App,
    mode: ThemeMode,
    locale: Locale,
) -> Option<impl IntoElement> {
    let font = cx.try_global::<WindowsCaption>()?.0;
    if window.is_fullscreen() {
        return None;
    }
    let zoomed = window.is_maximized();
    let en = locale == Locale::En;
    let light = mode.is_light();
    let ink = if light { 0x000000 } else { 0xffffff };
    let alpha = if window.is_window_active() {
        0xff
    } else {
        0x70
    };
    let button = |id: &'static str,
                  area: WindowControlArea,
                  label: &'static str,
                  symbol: &'static str,
                  fallback: &'static str| {
        let close = matches!(area, WindowControlArea::Close);
        let hover = if close {
            0xc42b1cff
        } else if light {
            0x00000012
        } else {
            0xffffff14
        };
        let pressed = if close {
            0xc42b1ce6
        } else if light {
            0x0000001c
        } else {
            0xffffff0c
        };
        let face = div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .w(px(BUTTON_W))
            .h(px(BUTTON_H))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgba((ink << 8) | alpha))
            .hover(move |s| {
                s.bg(rgba(hover))
                    .text_color(rgb(if close { 0xffffff } else { ink }))
            })
            .active(move |s| s.bg(rgba(pressed)))
            .window_control_area(area);
        if let Some(font) = font {
            face.font_family(font)
                .text_size(px(10.))
                .child(symbol)
                .test_support()
        } else {
            face.text_size(px(15.)).child(fallback).test_support()
        }
    };
    Some(
        div()
            .absolute()
            .top_0()
            .right_0()
            .flex()
            .occlude()
            .child(button(
                "window-minimize",
                WindowControlArea::Min,
                if en { "Minimize" } else { "最小化" },
                "\u{e921}",
                "−",
            ))
            .child(if zoomed {
                button(
                    "window-restore",
                    WindowControlArea::Max,
                    if en { "Restore" } else { "还原" },
                    "\u{e923}",
                    "❐",
                )
            } else {
                button(
                    "window-maximize",
                    WindowControlArea::Max,
                    if en { "Maximize" } else { "最大化" },
                    "\u{e922}",
                    "□",
                )
            })
            .child(button(
                "window-close",
                WindowControlArea::Close,
                if en { "Close" } else { "关闭" },
                "\u{e8bb}",
                "×",
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_light_lane_is_for_the_mac_left_lane_only() {
        assert_eq!(traffic_light_lane(0.0), TRAFFIC_LIGHT_LANE);
        assert_eq!(traffic_light_lane(138.0), 0.0);
    }

    #[test]
    fn band_pad_right_is_measured_from_the_shell_gap() {
        assert_eq!(band_pad_right(0.0), 0.0);
        assert_eq!(band_pad_right(SHELL_GAP), 0.0);
        assert_eq!(band_pad_right(SHELL_GAP + 100.0), 100.0);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{BUTTON_H, BUTTON_W, WindowsCaption};
    use crate::{events::ShellEvent, nav::PageId, shell::ShellView};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt as _};

    #[gpui_kit::test]
    fn seven_toolbars_clear_the_windows_buttons_at_minimum_width(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(WindowsCaption(None));
        });
        let shell = cx.new(ShellView::new);
        let window = cx.open_window(size(px(960.), px(600.)), |w, cx| {
            Root::new(shell.clone(), w, cx)
        });
        let bus = cx.update(|cx| shell.read(cx).bus().expect("events").clone());
        for (page, id) in [
            (PageId::MySkills, "my-skills-view"),
            (PageId::Marketplace, "mk-view-switcher"),
            (PageId::SkillCards, "deck-new-btn"),
            (PageId::Projects, "projects-register-btn"),
            (PageId::Mcp, "mcp-btn-new"),
            (PageId::Accounts, "acct-toolbar-privacy"),
            (PageId::PublisherDetail, "pd-sync-btn"),
        ] {
            bus.update(cx, |_, cx| cx.emit(ShellEvent::SelectPage(page)));
            cx.update_window(window.into(), |_, w, cx| {
                w.render_frame(cx);
                w.render_frame(cx);
                assert!(w.try_find("sidebar-top-drag").is_none());
                for (i, name) in ["window-close", "window-maximize", "window-minimize"]
                    .into_iter()
                    .enumerate()
                {
                    let b = w.find(name).bounds();
                    assert_eq!(b.size, size(px(BUTTON_W), px(BUTTON_H)));
                    assert_eq!(b.origin.x, px(960. - (i + 1) as f32 * BUTTON_W));
                    assert_eq!(b.origin.y, px(0.));
                }
                let top = w.find("shell-top-drag").bounds();
                assert_eq!(top.right(), w.find("window-minimize").bounds().origin.x);
                assert_eq!(w.find("shell-right-drag").bounds().origin.y, px(BUTTON_H));
                let button = w.find(id);
                assert!(button.visible(), "{id}");
                let bounds = button.bounds();
                assert!(
                    bounds.right() <= w.find("window-minimize").bounds().origin.x,
                    "{id}: {bounds:?}"
                );
            })
            .expect("toolbar");
        }
        cx.update_window(window.into(), |_, w, cx| {
            w.toggle_fullscreen();
            w.render_frame(cx);
            assert!(w.try_find("window-close").is_none());
            assert!(w.find("sidebar-top-drag").visible());
        })
        .expect("fullscreen");
    }
}
