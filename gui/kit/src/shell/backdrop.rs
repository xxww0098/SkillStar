//! Dark workspace background. Keep the animation's invalidation separate
//! from the page and use the original star and dust depth rates.
use gpui_kit::*;
use std::time::Duration;

pub(super) struct Sky;

impl Render for Sky {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().absolute().inset_0().overflow_hidden();
        if cx.reduce_motion() || !window.is_window_active() || !window.is_visible() {
            return root.child(stars(0.)).into_any_element();
        }
        root.with_animation(
            "sky-motion",
            Animation::new(Duration::from_secs(500))
                .repeat()
                .with_max_fps(20.),
            |sky, phase| sky.child(stars(phase * 500.)),
        )
        .into_any_element()
    }
}

fn hash(x: f32, y: f32) -> (f32, f32) {
    let fract = |v: f32| v - v.floor();
    let (a, b, c) = (fract(x * 0.1031), fract(y * 0.103), fract(x * 0.0973));
    let d = a * (b + 33.33) + b * (c + 33.33) + c * (a + 33.33);
    (
        fract((a + b + 2. * d) * (c + d)),
        fract((a + c + 2. * d) * (b + d)),
    )
}

fn smooth(lo: f32, hi: f32, value: f32) -> f32 {
    let t = ((value - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn stars(time: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let unit = w.min(h).max(1.);
            let center = bounds.origin
                + point(
                    px(w * (0.56 + (time * 0.055).sin() * 0.018)),
                    px(h * (0.45 + (time * 0.045).cos() * 0.012)),
                );
            let glow =
                |window: &mut Window, pos: Point<Pixels>, size: f32, alpha: f32, warm: bool| {
                    let radius = px(size * 0.5);
                    let area = Bounds::new(
                        pos - point(radius, radius),
                        gpui_kit::size(px(size), px(size)),
                    );
                    let color = if warm {
                        hsla(0.12, 0.6, 0.9, alpha)
                    } else {
                        hsla(0.61, 0.66, 0.82, alpha)
                    };
                    window.paint_quad(fill(area, color).corner_radii(radius));
                };
            // Sample the old radial screen blend on the theme background.
            // Repeated near-transparent quads quantize each channel separately.
            let base = crate::theme::Token::Bg.hex(crate::theme::ThemeMode::Current);
            for layer in (1..=24).rev() {
                let r = layer as f32 / 20.;
                let radius = px(unit * r);
                let vignette = 1. - smooth(0.48, 1.45, r) * 0.52;
                let horizon = (-r * 1.9).exp();
                let channel = |shift: u32, dark: f32, bright: f32| {
                    let bg = ((base >> shift) & 255) as f32;
                    let light = (dark + (bright - dark) * horizon) * vignette;
                    ((bg + (255. - bg) * light).round() as u32) << shift
                };
                let color =
                    channel(16, 0.005, 0.022) | channel(8, 0.007, 0.038) | channel(0, 0.014, 0.075);
                let area = Bounds::new(
                    center - point(radius, radius),
                    size(radius * 2., radius * 2.),
                );
                window.paint_quad(fill(area, rgb(color)).corner_radii(radius));
            }
            for i in 0..6 {
                let dust = i >= 4;
                let layer = if dust { (i - 4) as f32 } else { i as f32 };
                let (z, angle, offset, seed) = if dust {
                    (
                        (time * 0.046 + layer * 0.5).fract(),
                        layer * 1.05 + 0.4,
                        (layer * 43.3, layer * 23.9),
                        (layer * 19.7 + 5., layer * 37.3 + 2.),
                    )
                } else {
                    (
                        (time * 0.030 + layer * 0.25).fract(),
                        layer * 0.618 + 0.15,
                        (layer * 31.7, layer * 17.3),
                        (layer * 13.1, layer * 29.7),
                    )
                };
                let depth = if dust {
                    9.5 - 8.95 * z
                } else {
                    15.5 - 14.85 * z
                };
                let env = smooth(0., 0.24, z) * (1. - smooth(0.85, 1., z));
                if env < 0.01 {
                    continue;
                }
                let (sin, cos) = angle.sin_cos();
                let reach = ((w.hypot(h) / unit) * depth * 0.64).ceil() as i32;
                for x in -reach..=reach {
                    for y in -reach..=reach {
                        let x = x as f32 + offset.0.floor();
                        let y = y as f32 + offset.1.floor();
                        let (a, b) = hash(x + seed.0, y + seed.1);
                        if a < if dust { 0.78 } else { 0.74 } {
                            continue;
                        }
                        let dx = (x + 0.5 - offset.0 + (a - 0.5) * 0.34) / depth;
                        let dy = (y + 0.5 - offset.1 + (b - 0.5) * 0.34) / depth;
                        let pos = center
                            + point(
                                px((cos * dx + sin * dy) * unit),
                                px((cos * dy - sin * dx) * unit),
                            );
                        if !bounds.contains(&pos) {
                            continue;
                        }
                        let edge = env * smooth(0.015, 0.095, dx.hypot(dy));
                        let (diameter, brightness) = if dust {
                            (
                                (unit / depth * 0.064).clamp(1., 7.),
                                edge * (0.04 + 0.05 * b),
                            )
                        } else {
                            let twinkle = 0.88 + 0.12 * (time * (1.1 + a * 1.8) + b * 40.).sin();
                            let mag = 0.14 + 0.71 * ((a - 0.74) / 0.26).powf(2.6);
                            (
                                (unit / depth * (0.48 + 0.57 * b) * (0.55 + 0.53 * z) * 0.047)
                                    .clamp(0.85, 6.),
                                edge * twinkle * mag * 0.78,
                            )
                        };
                        for halo in 1..=4 {
                            glow(
                                window,
                                pos,
                                diameter * halo as f32 * 1.55,
                                brightness * 0.068,
                                b > 0.73,
                            );
                        }
                        glow(window, pos, diameter, brightness, b > 0.73);
                    }
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// Sample the workspace once, before mounting the modal. Keep only a soft,
/// reduced texture in memory for as long as the dialog remains open.
fn frosted(window: &Window) -> anyhow::Result<std::sync::Arc<RenderImage>> {
    use image::imageops::{FilterType, fast_blur, resize};
    let frame = window.render_to_image()?;
    let viewport = window.viewport_size();
    let width = (f32::from(viewport.width) / 6.).ceil() as u32;
    let height = (f32::from(viewport.height) / 6.).ceil() as u32;
    anyhow::ensure!(
        width > 0 && height > 0 && !frame.is_empty(),
        "empty workspace frame"
    );
    let thumb = resize(&frame, width, height, FilterType::Nearest);
    let mut blur = fast_blur(&thumb, 2.2);
    for pixel in blur.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Ok(std::sync::Arc::new(RenderImage::new(vec![
        image::Frame::new(blur),
    ])))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ModalArea {
    None,
    Window,
    Pane,
}

impl super::ShellView {
    fn pane_left(&self) -> Pixels {
        use crate::layout::{RAIL_COLLAPSED_W, RAIL_W, SHELL_GAP};
        px(2. * SHELL_GAP
            + if self.state.collapsed {
                RAIL_COLLAPSED_W
            } else {
                RAIL_W
            })
    }

    pub(super) fn dialog_pane(&self) -> Div {
        div()
            .absolute()
            .inset_0()
            .left(self.pane_left())
            .top(px(crate::layout::SHELL_GAP))
            .right(px(crate::layout::SHELL_GAP))
            .bottom(px(crate::layout::SHELL_GAP))
            .overflow_hidden()
    }

    pub(super) fn mount_overlays(
        &mut self,
        mut root: Div,
        layers: Vec<AnyElement>,
        area: ModalArea,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let modal = area != ModalArea::None;
        let startup = !self.workspace_drawn;
        self.workspace_drawn = true;
        if modal && self.persist_theme {
            if startup {
                // Native capture needs a completed frame without the dialog itself.
                let weak = cx.weak_entity();
                window.on_next_frame(move |_, cx| {
                    if let Some(host) = weak.upgrade() {
                        host.update(cx, |_, cx| cx.notify());
                    }
                });
                return root;
            }
            if !self.overlay_shown {
                self.modal_backdrop = match frosted(window) {
                    Ok(texture) => Some(texture),
                    Err(error) => {
                        eprintln!("Dialog background unavailable: {error}");
                        None
                    }
                };
            }
            if let Some(texture) = self.modal_backdrop.clone() {
                let image = img(move |_: &mut Window, _: &mut App| Some(Ok(texture.clone())))
                    .absolute()
                    .object_fit(ObjectFit::Fill);
                root = if area == ModalArea::Pane {
                    let size = window.viewport_size();
                    root.child(
                        self.dialog_pane().child(
                            image
                                .left(-self.pane_left())
                                .top(-px(crate::layout::SHELL_GAP))
                                .w(size.width)
                                .h(size.height),
                        ),
                    )
                } else {
                    root.child(image.inset_0().size_full())
                };
            }
        } else if let Some(texture) = self.modal_backdrop.take()
            && let Err(error) = window.drop_image(texture)
        {
            eprintln!("Failed to release dialog background: {error}");
        }
        self.overlay_shown = modal;
        use gpui_kit::base::FocusTrapElement as _;
        // 系统确认框由 Kit 自己管理，普通额度窗不锁住工作区。
        let depth = if modal { layers.len() } else { 0 };
        while self.overlay_focus.len() > depth {
            if let Some(scope) = self.overlay_focus.pop() {
                scope.leave(window, cx);
            }
        }
        if !modal {
            return root.children(layers);
        }
        for (index, layer) in layers.into_iter().enumerate() {
            if self.overlay_focus.len() == index {
                self.overlay_focus
                    .push(crate::chrome::focus::Scope::enter(window, cx));
            }
            let mut panel = div().absolute().inset_0().tab_group().child(layer);
            if index + 1 == depth && self.notice_above_dialog(cx) {
                // 通知绘在弹窗上方，从弹窗入口反向 Tab 可直接到达关闭按钮。
                panel = panel.child(
                    div()
                        .absolute()
                        .inset_0()
                        .tab_index(-1)
                        .tab_stop(false)
                        .tab_group()
                        .children(self.notice_band.clone()),
                );
            }
            root = root.child(panel.focus_trap(
                ("overlay-focus", index),
                &self.overlay_focus[index].container,
            ));
        }
        root
    }
}
