//! 深色主题下工作区的背景：一片缓缓漂移的星空（Kit `shell/backdrop.rs` 的 `Sky`）。
//!
//! 底色使用独立径向渐变。只有透明画布上的六层星点与微尘随时间重绘，
//! 避免每帧在 Retina 窗口上重复填充多层大圆。
//!
//! 时间由信号 [`frame`] 带着（500 秒一轮、每秒 20 帧），画的时候才读：canvas 的闭包跑在
//! 绑定里，读到的信号一跳它就重画，壳和页面都不用跟着动。走帧的任务归壳的生命周期
//! （[`super::Shell::start_sky`]），只在星空看得见的时候走：浅色主题、主窗不在前台或
//! 不在屏上时停住不动（和 Kit 一致），省得后台白白重画。

use std::time::Duration;

use nsh_core::{
    geometry::{Bounds, Points, point, px},
    prelude::*,
};

use crate::theme::{self, ThemeMode, Token};

/// 每秒走几帧（和 Kit 一致：动画上限 20 fps）。
const FPS: u32 = 20;
/// 一轮的秒数：星星的深度漂移以它为周期。
const LOOP_SECS: f32 = 500.0;

/// 星空走到第几帧（`frame / FPS` 是秒数，按 [`LOOP_SECS`] 取余）。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Frame(pub u32);

/// 画布的宽高（点），布局时量出来的。
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Canvas(pub f32, pub f32);

pub(crate) fn frame() -> Signal<Frame> {
    global()
}

pub(crate) fn canvas_size() -> Signal<Canvas> {
    global()
}

/// 一轮有多少帧。
const LOOP_FRAMES: u32 = FPS * LOOP_SECS as u32;

/// 第 `frame` 帧对应轮内的第几秒。先按整数取余再换算：500 秒上下的 `f32` 精度只到
/// 万分之几，拿浮点取余会把轮尾的秒数算毛。
fn seconds_at(frame: Frame) -> f32 {
    (frame.0 % LOOP_FRAMES) as f32 / FPS as f32
}

/// 走帧的那一下：只在 [`running`] 时由壳的任务调。
pub(crate) fn advance() {
    if crate::scroll_top::scrolling() {
        return;
    }
    let signal = frame();
    signal.update(|frame| frame.0 = frame.0.wrapping_add(1));
}

/// 星空现在该不该动：深色主题，系统没开「减少动态效果」，主窗在前台、在屏上。没有主窗
/// （无头测试）就不动。
pub(crate) fn running() -> bool {
    running_in(super::main_handle().as_ref())
}

/// 星空在 `window` 里现在该不该动：深色主题，系统没开「减少动态效果」，窗口在前台、在屏上。
pub(crate) fn running_in(window: Option<&nsh_core::element::desktop::WindowRef>) -> bool {
    if theme::mode().get().is_light() || !crate::motion::motion_enabled() {
        return false;
    }
    window
        .and_then(|main| main.state())
        .is_some_and(|state| state.visible && state.focused)
}

/// 不动的时候隔多久再看一眼该不该动；动的时候每帧 50 ms。
pub(crate) fn idle_delay() -> Duration {
    Duration::from_millis(400)
}

pub(crate) fn frame_delay() -> Duration {
    Duration::from_millis(1000 / FPS as u64)
}

/// 星空那张画布：铺满壳的根、不接点击。浅色主题和量出尺寸之前什么都不画（透明）。
pub(crate) fn element() -> AnyElement {
    let mode = theme::mode();
    let tint = move |r: f32| {
        if mode.get().is_light() {
            return transparent_black();
        }
        let vignette = 1.0 - smooth(0.48, 1.45, r) * 0.52;
        rgb(veil(
            Token::Bg.hex(ThemeMode::Current),
            (-r * 1.9).exp(),
            vignette,
        ))
        .into()
    };
    let particles = canvas(move || {
        if mode.get().is_light() {
            return Painter::new();
        }
        let canvas = canvas_size().get();
        if canvas.0 <= 0.0 || canvas.1 <= 0.0 {
            return Painter::new();
        }
        stars(
            canvas.0,
            canvas.1,
            seconds_at(frame().get()),
            match super::signals::current_page().get().0 {
                None | Some(crate::nav::PageId::Accounts) => None,
                Some(_) => Some((
                    2.0 * crate::layout::SHELL_GAP + super::signals::rail_width().get().0,
                    crate::layout::SHELL_GAP
                        + super::signals::bar_height().get().0
                        + crate::layout::WORKSPACE_PANE_GAP,
                )),
            },
        )
    })
    .absolute()
    .inset_0()
    .pointer_events(PointerEvents::None);
    view()
        .test_id("shell-sky")
        .bg_radial()
        .gradient_from(move || tint(0.05))
        .gradient_via(move || tint(0.5))
        .gradient_to(move || tint(1.1))
        .child(particles)
        .on_layout(move |bounds: &Bounds<Points>| {
            canvas_size().set(Canvas(bounds.size.width.0, bounds.size.height.0));
        })
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .into_element()
}

fn hash(x: f32, y: f32) -> (f32, f32) {
    let fract = |v: f32| v - v.floor();
    let (a, b, c) = (fract(x * 0.1031), fract(y * 0.103), fract(x * 0.0973));
    let d = a * (b + 33.33) + b * (c + 33.33) + c * (a + 33.33);
    (
        fract((a + b + 2.0 * d) * (c + d)),
        fract((a + c + 2.0 * d) * (b + d)),
    )
}

fn smooth(lo: f32, hi: f32, value: f32) -> f32 {
    let t = ((value - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 一个实心圆。光晕和星芯都用它。
fn disc(painter: Painter, x: f32, y: f32, radius: f32, color: Hsla) -> Painter {
    painter
        .begin_path()
        .arc(x, y, radius, 0.0, std::f32::consts::TAU)
        .fill_color(color)
        .fill()
}

/// 晕影某一层的颜色：主题底色按通道混上这一层的亮度（`horizon` 是离地平线多近，
/// `vignette` 是离中心多远）。
fn veil(base: u32, horizon: f32, vignette: f32) -> u32 {
    let channel = |shift: u32, dark: f32, bright: f32| {
        let bg = ((base >> shift) & 255) as f32;
        let light = (dark + (bright - dark) * horizon) * vignette;
        ((bg + (255.0 - bg) * light).round() as u32) << shift
    };
    channel(16, 0.005, 0.022) | channel(8, 0.007, 0.038) | channel(0, 0.014, 0.075)
}

#[derive(Clone, Copy)]
struct StarSeed {
    layer_idx: usize,
    dust: bool,
    a: f32,
    b: f32,
    dx_base: f32,
    dy_base: f32,
    mag: f32,
    warm: bool,
}

fn star_catalog(_reach: i32) -> &'static [StarSeed] {
    static DEFAULT_CAT: std::sync::OnceLock<Vec<StarSeed>> = std::sync::OnceLock::new();
    DEFAULT_CAT.get_or_init(|| {
        let mut out = Vec::with_capacity(2_000);
        for i in 0..6 {
            let dust = i >= 4;
            let layer = if dust { (i - 4) as f32 } else { i as f32 };
            let (offset, seed, max_depth) = if dust {
                (
                    (layer * 43.3, layer * 23.9),
                    (layer * 19.7 + 5.0, layer * 37.3 + 2.0),
                    9.5_f32,
                )
            } else {
                (
                    (layer * 31.7, layer * 17.3),
                    (layer * 13.1, layer * 29.7),
                    15.5_f32,
                )
            };
            let threshold = if dust { 0.78 } else { 0.74 };
            let max_reach = (2.0 * max_depth * 0.64).ceil() as i32;
            for xi in -max_reach..=max_reach {
                let x = xi as f32 + offset.0.floor();
                for yi in -max_reach..=max_reach {
                    let y = yi as f32 + offset.1.floor();
                    let (a, b) = hash(x + seed.0, y + seed.1);
                    if a < threshold {
                        continue;
                    }
                    let dx_base = x + 0.5 - offset.0 + (a - 0.5) * 0.34;
                    let dy_base = y + 0.5 - offset.1 + (b - 0.5) * 0.34;
                    let mag = if dust {
                        0.04 + 0.05 * b
                    } else {
                        0.14 + 0.71 * ((a - 0.74) / 0.26).powf(2.6)
                    };
                    out.push(StarSeed {
                        layer_idx: i,
                        dust,
                        a,
                        b,
                        dx_base,
                        dy_base,
                        mag,
                        warm: b > 0.73,
                    });
                }
            }
        }
        out
    })
}

fn stars(w: f32, h: f32, time: f32, pane: Option<(f32, f32)>) -> Painter {
    let unit = w.min(h).max(1.0);
    let center = point(
        px(w * (0.56 + (time * 0.055).sin() * 0.018)),
        px(h * (0.45 + (time * 0.045).cos() * 0.012)),
    );
    let mut layer_state = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); 6];
    let mut any_visible = false;
    for (i, slot) in layer_state.iter_mut().enumerate() {
        let dust = i >= 4;
        let layer = if dust { (i - 4) as f32 } else { i as f32 };
        let (z, angle) = if dust {
            ((time * 0.046 + layer * 0.5).fract(), layer * 1.05 + 0.4)
        } else {
            ((time * 0.030 + layer * 0.25).fract(), layer * 0.618 + 0.15)
        };
        let depth = if dust {
            9.5 - 8.95 * z
        } else {
            15.5 - 14.85 * z
        };
        let env = smooth(0.0, 0.24, z) * (1.0 - smooth(0.85, 1.0, z));
        let (sin, cos) = angle.sin_cos();
        *slot = (z, depth, env, sin, cos);
        if env >= 0.01 {
            any_visible = true;
        }
    }
    let mut painter = Painter::new();
    if !any_visible {
        return painter;
    }
    let reach = ((w.hypot(h) / unit) * 15.5 * 0.64).ceil() as i32;
    for star in star_catalog(reach) {
        let (z, depth, env, sin, cos) = layer_state[star.layer_idx];
        if env < 0.01 {
            continue;
        }
        let dx = star.dx_base / depth;
        let dy = star.dy_base / depth;
        let px_ = center.x.0 + (cos * dx + sin * dy) * unit;
        let py_ = center.y.0 + (cos * dy - sin * dx) * unit;
        if px_ < 0.0 || py_ < 0.0 || px_ > w || py_ > h {
            continue;
        }
        let diameter = if star.dust {
            (unit / depth * 0.064).clamp(1.0, 7.0)
        } else {
            (unit / depth * (0.48 + 0.57 * star.b) * (0.55 + 0.53 * z) * 0.047).clamp(0.85, 6.0)
        };
        // 连最外层光晕都落在圆角面板内才跳过。保留边缘与圆角处的星光。
        let inset = crate::layout::PANEL_RADIUS + diameter * 3.1;
        if let Some((left, top)) = pane
            && px_ > left + inset
            && py_ > top + inset
            && px_ < w - crate::layout::SHELL_GAP - inset
            && py_ < h - crate::layout::SHELL_GAP - inset
        {
            continue;
        }
        let edge = env * smooth(0.015, 0.095, dx.hypot(dy));
        let brightness = if star.dust {
            edge * star.mag
        } else {
            let twinkle = 0.88 + 0.12 * (time * (1.1 + star.a * 1.8) + star.b * 40.0).sin();
            edge * twinkle * star.mag * 0.78
        };
        let tone = |alpha: f32| {
            if star.warm {
                hsla(0.12, 0.6, 0.9, alpha)
            } else {
                hsla(0.61, 0.66, 0.82, alpha)
            }
        };
        for halo in 1..=4 {
            painter = disc(
                painter,
                px_,
                py_,
                diameter * halo as f32 * 1.55 * 0.5,
                tone(brightness * 0.068),
            );
        }
        painter = disc(painter, px_, py_, diameter * 0.5, tone(brightness));
    }
    painter
}

#[cfg(test)]
mod tests {
    use super::{Frame, LOOP_FRAMES, element, seconds_at, stars, veil};
    use nsh_core::prelude::*;

    /// 晕影每一层的颜色按通道混：黑底上蓝最多、绿其次、红最少（暖光偏蓝紫的那一头）。
    #[test]
    fn the_veil_blends_each_channel_of_the_theme_background() {
        let black = veil(0x00_00_00, 0.9, 1.0);
        let (r, g, b) = (black >> 16 & 255, black >> 8 & 255, black & 255);
        assert!(b > g && g > r && r > 0, "{black:06x}");
        let lit = veil(0x10_20_30, 0.9, 1.0);
        assert_eq!(lit >> 16 & 255, 21);
        assert_eq!(lit >> 8 & 255, 40);
        assert_eq!(lit & 255, 62);
        // 四周（地平线的光衰减完、又被压暗）比中心暗，但不会暗过主题底色本身。
        let edge = veil(0x10_20_30, 0.0, 0.5);
        assert!(edge >> 16 & 255 >= 0x10 && edge >> 16 & 255 < 21);
    }

    /// 星点画布只含粒子，每颗星 5 个（4 个光晕加 1 个芯）。
    #[test]
    fn the_sky_is_a_finite_list_of_circles() -> Result<(), String> {
        let drawing = stars(1286.0, 800.0, 0.0, None).finish();
        assert!(drawing.ops.len() > 24 * 4);
        assert_eq!(
            drawing.ops.len() % 20,
            0,
            "only five-disc stars on the animated layer"
        );
        // 主窗大小下是几百颗星（每颗 5 个圆），不是几千颗：星星的间距跟着窗口的短边走。
        let discs = drawing.ops.len() / 4;
        assert!((224..=6024).contains(&discs), "{discs} discs");
        // 窄窗口里星少一些。
        let narrow = stars(400.0, 300.0, 0.0, None).finish();
        assert!(narrow.ops.len() < drawing.ops.len());
        Ok(())
    }

    /// 同一时刻画出来一模一样，不同时刻不一样：星星的位置只跟 `time` 有关，没有别的
    /// 随机源。
    #[test]
    fn the_sky_depends_on_time_and_nothing_else() {
        let now = stars(900.0, 600.0, 12.5, None).finish();
        let same = stars(900.0, 600.0, 12.5, None).finish();
        let later = stars(900.0, 600.0, 37.5, None).finish();
        assert_eq!(now.ops, same.ops);
        assert_ne!(now.ops, later.ops);
    }

    #[test]
    fn only_stars_behind_the_opaque_panel_are_skipped() {
        let draw = |pane| stars(1286.0, 800.0, 12.5, pane).finish().ops;
        let all = draw(None);
        assert_eq!(draw(Some((1286.0, 800.0))), all);
        let visible = draw(Some((196.0, 52.0)));
        assert!(visible.len() > 24 * 4 && visible.len() < all.len());
        assert!(draw(Some((72.0, 52.0))).len() < visible.len());
    }

    /// 帧数换算成秒数，按一轮取余。
    #[test]
    fn frames_turn_into_seconds_within_one_loop() {
        assert_eq!(seconds_at(Frame(0)), 0.0);
        assert!((seconds_at(Frame(1)) - 0.05).abs() < 1e-6);
        assert_eq!(seconds_at(Frame(LOOP_FRAMES)), 0.0);
        assert!((seconds_at(Frame(LOOP_FRAMES + 3)) - 0.15).abs() < 1e-6);
    }

    /// 画布跟着窗口铺满，在屏上。
    #[test]
    fn the_canvas_fills_the_window() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            nsh_core::element::desktop::window().id("main").content(|| {
                nsh_core::prelude::view()
                    .size_full()
                    .relative()
                    .child(element())
            })
        }
        let mut app = crate::test_support::desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:shell-sky")?;
        let layout = app
            .screen()
            .layout("id:shell-sky")
            .map_err(|error| error.to_string())?
            .ok_or("the sky is not on screen")?;
        assert!(!layout.hidden);
        assert_eq!(layout.bounds.size.width.0, 1286.0);
        assert_eq!(layout.bounds.size.height.0, 800.0);
        Ok(())
    }
}
