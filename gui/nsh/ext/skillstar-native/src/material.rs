//! 表面材质（按 HIG Materials 分层）。
//!
//! 内容层是实色：窗框 → 内容面板 → 卡片 → 凹槽，靠明度台阶和细边分层，色值在 `theme.json`。
//! 浮在内容之上的是两种更高的表面，都只在这里定义：
//!
//! - [`Surface::Floating`]：菜单、通知条、批量操作条、任务卡、回到顶部按钮、拖动浮影、
//!   弹窗上的浮层——浮在内容上，四周还看得到内容。
//! - [`Surface::Modal`]：弹窗——压在虚化压暗的遮罩上。
//!
//! 浮层一律实底遮住后方文字。层级靠填色、细边和投影三样表达：
//! 两种表面的底色都比内容面板高一级（`card`），描边取 `border`。浅色下白色浮层压在白色
//! 内容上，只靠投影分开；深色下底色接近纯黑，黑影看不见，浮层另带一道顶缘受光（rim），
//! 投影只在与它重叠的品牌额度卡这类较亮的底色上起作用。弹窗的投影比浮层更深一圈。
//!
//! 用法：自带圆角的容器接一句 `.map(|el| Surface::Modal.style(el, mode))`，底色、细边、投影
//! 一起铺上；通知条、批量操作条这类要保留凹槽底色的只取 [`Surface::shadow`]。只在开合时重建、
//! 开着的时候又会被换主题的那一层（设置弹窗）改用 [`Surface::follow`] 铺底色和细边，投影画在
//! [`Surface::shadow_layer`] 上。材质一律画在
//! 自带底色的那一层上，受光才看得见（设置弹窗的底色铺在内层工作台上，外层容器只有投影）。
//! 焦点环和详情列的投影也画在这里：全应用的 `BoxShadow` 只有这一个出处。
//!
//! nsh 的投影按 CSS `box-shadow` 计（模糊半径是高斯标准差的两倍、`spread` 可负），和 GPUI
//! 的口径一致，数值原样搬过来。

use nsh_core::{
    BoxShadow, Color, Hsla, Rgba,
    geometry::px,
    prelude::{Signal, Styled, View, black, view, white},
};

use crate::theme::{ThemeMode, Token};

/// `BoxShadow` 的颜色是打包好的 `0xRRGGBBAA`。
fn pack(color: Hsla) -> Color {
    Rgba::from(color).to_packed()
}

/// 浮在内容之上的表面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// 菜单、通知条、任务卡、回到顶部按钮、拖动浮影。
    Floating,
    /// 弹窗。
    Modal,
}

impl Surface {
    /// 底色：比内容面板高一级的 `card`。
    pub fn fill(self, mode: ThemeMode) -> Hsla {
        Token::Card.color(mode)
    }

    /// 四周的细边。
    pub fn line(self, mode: ThemeMode) -> Hsla {
        Token::Border.color(mode)
    }

    /// 投影。深色另带顶缘受光。
    pub fn shadow(self, mode: ThemeMode) -> Vec<BoxShadow> {
        if mode.is_light() {
            match self {
                Surface::Floating => vec![
                    drop_shadow(10., 15., -3., 0.10),
                    drop_shadow(4., 6., -4., 0.10),
                ],
                Surface::Modal => vec![
                    drop_shadow(24., 48., -8., 0.16),
                    drop_shadow(8., 16., -4., 0.08),
                ],
            }
        } else {
            match self {
                Surface::Floating => vec![
                    drop_shadow(8., 20., -4., 0.55),
                    drop_shadow(2., 6., -2., 0.45),
                    rim_light(),
                ],
                Surface::Modal => vec![
                    drop_shadow(24., 48., -8., 0.70),
                    drop_shadow(8., 16., -4., 0.50),
                    rim_light(),
                ],
            }
        }
    }

    /// 给定好圆角的容器铺上底色、细边和投影。
    pub fn style<S: Styled>(self, el: S, mode: ThemeMode) -> S {
        el.bg(self.fill(mode))
            .border_1()
            .border_color(self.line(mode))
            .shadow(self.shadow(mode))
    }

    /// [`Self::style`] 里跟得到主题的两样（底色、细边），写成读信号的样式绑定。给只在开合时
    /// 重建、开着的时候却会被换主题的那一层用（设置弹窗）：按建它那一刻的主题写死的颜色，
    /// 换了主题还停在旧的一套。投影没法写成绑定（`shadow` 只收静态的层），那一层把它画在
    /// 后面跟着主题重建的 [`Self::shadow_layer`] 上。
    pub fn follow<S: Styled>(self, el: S, mode: Signal<ThemeMode>) -> S {
        el.bg(move || self.fill(mode.get()))
            .border_1()
            .border_color(move || self.line(mode.get()))
    }

    /// 只带投影的一层：贴满给它定位的父级、同卡片一样的圆角，放在卡片后面、裁内容的那一层
    /// 之外（贴着卡片的那一层裁掉内容，会把投影一起裁掉）。没有要留住的状态，换了主题就重建。
    pub fn shadow_layer(self, mode: ThemeMode, radius: f32) -> View {
        view()
            .absolute()
            .inset_0()
            .rounded(px(radius))
            .shadow(self.shadow(mode))
    }
}

/// 顶缘受光：紧贴细边内侧的 1 pt 亮线，只在上缘出现（下缘被偏移推出框外）。
///
/// 偏移取 2 pt 而不是 1 pt：元素自己的边框随后才画，盖住最外圈 1 pt，受光要让到它里面。
fn rim_light() -> BoxShadow {
    BoxShadow {
        offset_x: px(0.),
        offset_y: px(2.),
        blur: px(0.),
        spread: px(0.),
        color: pack(white().opacity(0.08)),
        inset: true,
    }
}

/// 向下的投影：纵向偏移、模糊半径、外扩（负值为内收）和不透明度。
fn drop_shadow(offset_y: f32, blur: f32, spread: f32, alpha: f32) -> BoxShadow {
    BoxShadow {
        offset_x: px(0.),
        offset_y: px(offset_y),
        blur: px(blur),
        spread: px(spread),
        color: pack(black().opacity(alpha)),
        inset: false,
    }
}

/// 键盘焦点环：用外扩的实色描边指示，不占布局，也不改控件宽度。
pub fn focus_ring(mode: ThemeMode) -> Vec<BoxShadow> {
    vec![BoxShadow {
        offset_x: px(0.),
        offset_y: px(0.),
        blur: px(0.),
        spread: px(2.),
        color: pack(Token::Accent.color(mode)),
        inset: false,
    }]
}

/// 详情列的投影：详情列浮在预留轨道里，投影要在轨道四周 12 pt 的留白内淡完。
pub fn track_shadow(mode: ThemeMode) -> Vec<BoxShadow> {
    vec![BoxShadow {
        offset_x: px(0.),
        offset_y: px(6.),
        blur: px(18.),
        spread: px(-6.),
        color: pack(Token::Scrim.color(mode).opacity(0.22)),
        inset: false,
    }]
}

/// 把一层投影读回「偏移、模糊、外扩、不透明度、是否内嵌」，测试用它核对数值。
#[cfg(test)]
fn unpack(shadow: &BoxShadow) -> (f32, f32, f32, f32, bool) {
    (
        shadow.offset_y.0,
        shadow.blur.0,
        shadow.spread.0,
        Rgba::from(shadow.color).a,
        shadow.inset,
    )
}

#[cfg(test)]
mod tests {
    use super::{BoxShadow, Rgba, Surface, focus_ring, track_shadow, unpack};
    use crate::theme::ThemeMode;

    #[test]
    fn surfaces_sit_one_fill_above_the_content_pane() {
        for mode in [ThemeMode::Current, ThemeMode::Paper] {
            assert_eq!(Surface::Floating.fill(mode), crate::theme::Token::Card.color(mode));
            assert_eq!(Surface::Modal.fill(mode), crate::theme::Token::Card.color(mode));
            assert_eq!(Surface::Floating.line(mode), crate::theme::Token::Border.color(mode));
            assert_eq!(Surface::Modal.line(mode), crate::theme::Token::Border.color(mode));
        }
    }

    #[test]
    fn dark_surfaces_carry_a_top_rim_and_light_ones_do_not() {
        // 投影总不透明度：弹窗压在遮罩上，比浮层深；深色的黑影比浅色重，才盖得住品牌卡。
        let strength = |shadows: &[BoxShadow]| -> f32 {
            shadows.iter().map(|shadow| Rgba::from(shadow.color).a).sum()
        };
        for surface in [Surface::Floating, Surface::Modal] {
            let light = surface.shadow(ThemeMode::Paper);
            let dark = surface.shadow(ThemeMode::Current);
            assert!(light.iter().all(|shadow| !shadow.inset), "{surface:?}");
            let rims: Vec<_> = dark.iter().filter(|shadow| shadow.inset).collect();
            assert_eq!(rims.len(), 1, "{surface:?}");
            // 1 pt 边框 + 1 pt 受光：受光贴在边框内侧，只在上缘出现。
            let rim = unpack(rims[0]);
            assert_eq!(rim.0, 2., "the rim shows along the top edge only");
            assert_eq!(rim.1, 0.);
            assert_eq!(rim.2, 0.);
            assert!(strength(&dark) > strength(&light), "{surface:?}");
        }
        let floating = Surface::Floating.shadow(ThemeMode::Current);
        let modal = Surface::Modal.shadow(ThemeMode::Current);
        assert!(Rgba::from(modal[0].color).a > Rgba::from(floating[0].color).a);
        assert!(modal[0].blur > floating[0].blur);
    }

    #[test]
    fn focus_ring_is_a_flat_ring_and_the_track_shadow_stays_inside_its_margin() {
        let ring = focus_ring(ThemeMode::Current);
        assert_eq!(ring.len(), 1);
        assert_eq!(unpack(&ring[0]).2, 2.);
        assert_eq!(unpack(&ring[0]).1, 0.);
        assert!(!ring[0].inset);
        let track = track_shadow(ThemeMode::Current);
        assert_eq!(track.len(), 1);
        // 6 pt 下移 + 18 pt 模糊的尾巴（约 1/3）盖不过 12 pt 留白。
        let track = unpack(&track[0]);
        assert_eq!(track.0, 6.);
        assert_eq!(track.1, 18.);
        assert_eq!(track.2, -6.);
    }

    /// 投影只有这一个出处：页面里另起 Tailwind 的投影预设或手写 `BoxShadow`，浮层的层级就各走各的。
    #[test]
    fn shadows_are_only_defined_here() {
        let root = source_root();
        let here = root.join("material.rs");
        let presets = [
            ".shadow_2xs(", ".shadow_xs(", ".shadow_sm(", ".shadow_md(", ".shadow_lg(",
            ".shadow_xl(", ".shadow_2xl(",
        ];
        let raw: Vec<_> = sources()
            .into_iter()
            .filter(|path| *path != here)
            .filter(|path| {
                let text = source_text(path);
                text.contains("BoxShadow") || presets.iter().any(|preset| text.contains(preset))
            })
            .collect();
        assert!(
            raw.is_empty(),
            "define shadows in material.rs; raw shadows in {raw:#?}"
        );
    }

    /// 压在遮罩上的卡片只有一种材质：画遮罩的文件必须用 [`Surface::Modal`] 铺卡片，
    /// 否则新弹窗又会各写一套「卡片底色 + 细边」而没有投影。
    /// 遮罩和卡片分在两个文件里画的，只列画遮罩的那一个。
    #[test]
    fn every_veil_is_covered_by_a_modal_surface() {
        let root = source_root();
        let split_layers: [&str; 0] = [];
        let hand_painted: Vec<_> = sources()
            .into_iter()
            .filter(|path| {
                let text = source_text(path);
                let relative = path.strip_prefix(&root).expect("source under src");
                text.contains(".veil()")
                    && !text.contains("Surface::Modal")
                    && !split_layers.contains(&relative.to_string_lossy().as_ref())
            })
            .collect();
        assert!(
            hand_painted.is_empty(),
            "style the card over a veil with Surface::Modal; hand-painted in {hand_painted:#?}"
        );
    }

    fn source_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    /// `src` 下的全部 Rust 源文件，路径稳定排序。
    fn sources() -> Vec<std::path::PathBuf> {
        fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
            entries.sort();
            for path in entries {
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    found.push(path);
                }
            }
        }
        let mut found = Vec::new();
        walk(&source_root(), &mut found);
        found
    }

    fn source_text(path: &std::path::Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }
}
