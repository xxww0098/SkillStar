//! 开发期的真机画廊（只在调试构建里）：`SKILLSTAR_GUI_GALLERY=1` 起界面时不出主窗，
//! 出一扇摆着跨页控件的窗，给真机核对控件的样子和手感（截图、打字、悬停）。
//!
//! 无头测试量得出几何，量不出原生输入框的观感、投影和输入法；这些只能上真机看。
//! 画廊跟着 [`crate::chrome`] 长：新搬过来一件跨页控件，就往这里摆一件。

use nsh_core::{
    element::desktop::window,
    geometry::{px, size},
    prelude::*,
};

use crate::{
    card_shell::{self, BoardWidth},
    chrome::{self, detail},
    material::Surface,
    notice_band_view,
    page::Cx,
    scroll_top::{self, BoardScroll},
    toolbar::{
        self, BarButtonTone, BarIconButtonProps, PageBarProps, page_bar, page_root, view_slot,
    },
    theme::{self, ThemeMode, Token},
};

/// 画廊窗的大小（点）：四栏控件之外，右边还给两个演示件留了一栏。
pub(crate) const GALLERY_SIZE: nsh_core::geometry::Size<nsh_core::geometry::Points> =
    size(px(1680.0), px(958.0));

/// 画廊窗：标题栏照主窗的藏法。
pub(crate) fn gallery_window() -> nsh_core::element::desktop::Window {
    crate::startup::place_at_debug(
        window()
            .id("gallery")
            .title("SkillStar chrome gallery")
            .default_size(GALLERY_SIZE)
            .content(gallery_content),
    )
}

/// 画廊窗的内容：左边是页面视图，右边一栏挂着两个演示件。演示件是页面生命周期的子状态
/// （拖动调序的带着触摸应答器），不能嵌进页面的渲染函数（每轮重画会把行整个重来，拖到
/// 一半应答器就没了），所以和 `page.view(..)` 并列挂在入口这一层。
fn gallery_content() -> AnyElement {
    let page = Cx::live(Gallery::default());
    let reorder = page.child(chrome::reorder::ReorderDemo::default());
    let notices = Cx::live(notice_band_view::NoticeBandView::new());
    let mode = theme::mode();
    view()
        .flex()
        .flex_row()
        .size_full()
        // 底色和文字色和壳的根一样设在根上：演示件一栏不经过页面的根，也要继承到。
        .bg(move || Token::Background.color(mode.get()))
        .text_color(move || Token::Fg.color(mode.get()))
        .text_size(px(12.0))
        // 页面占剩下的宽度（它的根是 `size_full`）。
        .child(view().flex().flex_col().flex_1().min_w(px(0.0)).child(page.view(body)))
        .child(
            view()
                .test_id("gallery-demos")
                .flex()
                .flex_col()
                .gap(px(24.0))
                .w(px(284.0))
                .py(px(20.0))
                .pr(px(20.0))
                .child(chrome::reorder::gallery_demo(&reorder))
                // 通知带自己是绝对定位的（顶栏下面 12 pt 起），相对最近的定位祖先摆：
                // 这里给它一个定高的定位盒子，带就落在这一栏里。
                .child(
                    view()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .h(px(124.0))
                        .child(notice_band_view::gallery_demo(&notices)),
                ),
        )
        .into_element()
}

#[derive(Default)]
struct Gallery {
    /// 卡片看板量到的宽度（卡片外壳按它排几列）。
    board_width: BoardWidth,
    /// 「回到顶部」盯着的那块看板的滚动位置。
    board: BoardScroll,
    bar_height: f32,
    search: String,
    name: String,
    notes: String,
    token: String,
    commits: u32,
    presses: u32,
    /// 开着的菜单；`None` 时只有触发器。
    menu: bool,
    /// 等译文那枚图标的光带句柄：和页面里一样放在页面状态上，重画时光带才不跳回开头。
    sweep: crate::icons::Sweep,
}

fn body(page: &Gallery, cx: &Cx<Gallery>) -> AnyElement {
    let mode = theme::mode().get();
    page_root()
        .bg(Token::Background.color(mode))
        .text_color(Token::Fg.color(mode))
        .text_size(px(12.0))
        .child(page_bar(
            PageBarProps {
                drag_id: Some("gallery-top".to_string()),
                search: Some(field(page, cx).toolbar_search("gallery-search", mode, crate::i18n::Locale::En).into_element()),
                filters: vec![],
                actions: vec![
                    view_slot("gallery-grid", "layoutGrid", "Grid".to_string(), true, mode).into_element(),
                    view_slot("gallery-list", "list", "List".to_string(), false, mode).into_element(),
                    chrome::dropdown(
                        toolbar::icon_action(
                            icon_button("gallery-menu", Some("Sort".to_string())),
                            mode,
                            |color| crate::icons::icon("listFilter", toolbar::BAR_ICON, color),
                            cx.listener(|page, cx, _event: &PressEvent| {
                                page.menu = !page.menu;
                                cx.notify();
                            }),
                        ),
                        page.menu.then(|| menu(mode, cx)),
                        true,
                        cx,
                        |page| page.menu = false,
                    ),
                    toolbar::icon_action(
                        icon_button("gallery-primary", Some("Primary".to_string())),
                        mode,
                        |color| crate::icons::icon("plus", toolbar::BAR_ICON, color),
                        cx.listener(|page, cx, _event: &PressEvent| {
                            page.presses += 1;
                            cx.notify();
                        }),
                    ),
                ],
                ..PageBarProps::default()
            },
            mode,
            cx,
            |page| &mut page.bar_height,
        ))
        .child(
            view()
                .flex()
                .flex_row()
                .gap(px(24.0))
                .p(px(20.0))
                .items_start()
                .child(column().child(section_title("Fields", mode)).children(fields(page, cx, mode)))
                .child(column().child(section_title("Alerts and actions", mode)).children(alerts_and_actions(cx, mode)))
                .child(column().child(section_title("Cards and boards", mode)).children(boards(page, cx, mode)))
                .child(column().child(section_title("Icons and readers", mode)).children(iconography(page, mode))),
        )
        .into_element()
}

/// 「卡片与看板」一栏：卡片外壳（按量到的宽度排几列）、「回到顶部」和一张占位骨架。前两件要页面
/// 状态（量到的宽度、滚动位置），都在画廊页面的状态里。
fn boards(page: &Gallery, cx: &Cx<Gallery>, mode: ThemeMode) -> Vec<AnyElement> {
    vec![
        card_shell::gallery_demo(&page.board_width, cx, mode),
        scroll_top::gallery_demo(&page.board, mode, crate::i18n::Locale::En),
        skeleton_demo(mode),
    ]
}

/// 占位骨架：市场页那一张的形状（圆标、标题、副题、两行），明暗脉动 2 秒一轮、每秒 20 帧；系统
/// 开了「减少动态效果」就静止（Kit 同款，[`crate::motion::pulse`]）。真机上看的是它动不动、
/// 亮暗两头差多少；设置页存储、MCP 调用页、卡组页和市场页的骨架都是同一条动画。
fn skeleton_demo(mode: ThemeMode) -> AnyElement {
    let bar = |id: &'static str, w: f32, h: f32, secondary: bool| {
        view()
            .test_id(id)
            .w(px(w))
            .h(px(h))
            .when(secondary, |el| el.opacity(0.5))
            .bg(Token::Well.color(mode))
    };
    let bars = view()
        .test_id("gallery-skel-bars")
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(bar("gallery-skel-mark", 32.0, 32.0, false).rounded(px(9.0)))
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(bar("gallery-skel-title", 120.0, 16.0, false))
                        .child(bar("gallery-skel-sub", 80.0, 12.0, true)),
                ),
        )
        .child(bar("gallery-skel-line1", 200.0, 12.0, true))
        .child(bar("gallery-skel-line2", 150.0, 12.0, true));
    let bars = if crate::motion::motion_enabled() {
        bars.animation(crate::motion::pulse(2000.0))
    } else {
        bars
    };
    view()
        .test_id("gallery-skel")
        .w(px(228.0))
        .p(px(14.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(bars)
        .into_element()
}

/// 「图标与阅读器」一栏：agent 图标、仓库头像、agent 轨道、markdown 阅读器、来源标签，最后是
/// 等译文的那枚图标。只有光带的句柄在页面状态里，其余都无状态。
fn iconography(page: &Gallery, mode: ThemeMode) -> Vec<AnyElement> {
    vec![
        crate::agent_icons::gallery_demo(mode),
        crate::repo_avatar::gallery_demo(mode),
        chrome::agent_rail::gallery_demo(mode),
        chrome::markdown::gallery_demo(mode),
        chrome::source::gallery_demo(mode),
        translation_demo(page, mode),
    ]
}

/// 等译文的那枚图标（[`crate::icons::translation`]）：左边没在等，就是普通的「语言」图标；右边
/// 在等——字形压暗，一道强调色的光带每秒从左到右扫一次。静止的那一枚直接画字形：同一个句柄
/// 先说一次「没在等」会把光带停掉，每回重画都重起、跳回开头。
fn translation_demo(page: &Gallery, mode: ThemeMode) -> AnyElement {
    let ink = Token::FgMuted.color(mode);
    view()
        .test_id("gallery-translation")
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(crate::icons::icon("languages", 14.0, ink))
        .child(view().test_id("gallery-translation-pending").child(crate::icons::translation(
            &page.sweep,
            true,
            ink,
            Token::Accent.color(mode),
        )))
        .child(text("idle / waiting for a translation"))
        .into_element()
}

fn field(page: &Gallery, cx: &Cx<Gallery>) -> crate::chrome::field::Field<Gallery> {
    crate::chrome::field::field(
        cx,
        "gallery-search-editor",
        &page.search,
        "Search",
        |page, text, _cx| page.search = text,
    )
}

fn icon_button(id: &'static str, label: Option<String>) -> BarIconButtonProps {
    BarIconButtonProps {
        test_id: Some(id.to_string()),
        label,
        loading: false,
        disabled: false,
        active: false,
        tone: BarButtonTone::Default,
    }
}

/// 下拉菜单的卡片：浮层的材质（底色、细边、投影都出自 [`Surface::Floating`]）和两行菜单项。
fn menu(mode: ThemeMode, cx: &Cx<Gallery>) -> AnyElement {
    let row = |id: &'static str, label: &'static str| {
        view()
            .test_id(id)
            .flex()
            .items_center()
            .h(px(toolbar::BAR_MENU_ROW_H))
            .px(px(10.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                page.menu = false;
                page.presses += 1;
                cx.notify();
            }))
            .child(text(label))
    };
    view()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .w(px(168.0))
        .p(px(4.0))
        .rounded(px(10.0))
        .map(|card| Surface::Floating.style(card, mode))
        .child(row("gallery-menu-name", "Sort by name"))
        .child(row("gallery-menu-updated", "Sort by updated"))
        .into_element()
}

fn column() -> View {
    view()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .flex_1()
        .min_w(px(0.0))
}

fn section_title(label: &'static str, mode: ThemeMode) -> AnyElement {
    view()
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::Fg.color(mode))
        .child(text(label))
        .into_element()
}

fn fields(page: &Gallery, cx: &Cx<Gallery>, mode: ThemeMode) -> Vec<AnyElement> {
    vec![
        framed(
            crate::chrome::field::field(cx, "gallery-name", &page.name, "Name", |page, text, _cx| {
                page.name = text
            })
            .label("Name")
            .on_submit(|page, _cx| page.commits += 1)
            .clearable()
            .into_element(),
            mode,
            32.0,
        ),
        // 多行输入框自己有高度：框要装得下它，不然它的占位文字画到上一个框里去。
        framed(
            crate::chrome::field::field(cx, "gallery-notes", &page.notes, "Notes (multiline)", |page, text, _cx| {
                page.notes = text
            })
            .multiline(84.0)
            .into_element(),
            mode,
            96.0,
        ),
        framed(
            crate::chrome::field::field(cx, "gallery-token", &page.token, "Token (secret)", |page, text, _cx| {
                page.token = text
            })
            .secret()
            .into_element(),
            mode,
            32.0,
        ),
        text(format!(
            "search:{} name:{} notes:{} token:{} commits:{} presses:{} menu:{} bar:{}",
            page.search,
            page.name,
            page.notes.replace('\n', "⏎"),
            page.token.len(),
            page.commits,
            page.presses,
            page.menu,
            page.bar_height
        ))
        .text_size(px(11.0))
        .text_color(Token::FgMuted.color(mode))
        .test_id("gallery-state")
        .into_element(),
    ]
}

/// 表单里输入框的框：圆角描边，输入框自己不带外观。`height` 是框的高（单行 32，多行按
/// 输入框的高度再加内边距）。
fn framed(content: impl IntoElement, mode: ThemeMode, height: f32) -> AnyElement {
    view()
        .flex()
        .items_center()
        .px(px(10.0))
        .h(px(height))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Well.color(mode))
        .child(content)
        .into_element()
}

fn alerts_and_actions(cx: &Cx<Gallery>, mode: ThemeMode) -> Vec<AnyElement> {
    vec![
        chrome::error_alert(mode, "gallery-alert-error", "Something went wrong."),
        chrome::warning_alert(mode, "gallery-alert-warn", "Heads up: this cannot be undone."),
        chrome::info_alert(mode, "gallery-alert-info", "Everything is in sync."),
        {
            let (install, ink) = detail::action_frame(mode, "gallery-install", detail::Action::Install);
            view()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .items_center()
                .child(
                    install
                        .w(px(104.0))
                        .px(px(12.0))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.presses += 1;
                            cx.notify();
                        }))
                        .child(crate::icons::icon("download", 14.0, ink))
                        .child(text("Install")),
                )
                // 详情列的动作按钮是撑满一列宽的（`w_full`）；摆在行里要给它定宽。
                .child(
                    view()
                        .w(px(32.0))
                        .child(detail::action(mode, "gallery-update", "refresh", detail::Action::Update)),
                )
                .child(
                    view()
                        .w(px(32.0))
                        .child(detail::action(mode, "gallery-remove", "trash", detail::Action::Uninstall)),
                )
                .child(detail::close(mode, "gallery-close"))
                .into_element()
        },
        view()
            .test_id("gallery-tooltip")
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(Token::Border.color(mode))
            .tooltip(chrome::tip("A tooltip that follows the pointer, black on every theme."))
            .child(text("Hover me for a tooltip"))
            .into_element(),
        view()
            .test_id("gallery-press")
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(Token::Accent.color(mode))
            .cursor_pointer()
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                page.presses += 1;
                cx.notify();
            }))
            .child(text("Press me"))
            .into_element(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 画廊在无头引擎里也画得出来：每件控件都上屏，顶栏高度照常记进页面。
    #[test]
    fn the_gallery_paints_every_control() -> Result<(), String> {
        let mut app = gallery();
        app.wait_for("id:gallery-search-editor")?;
        app.wait_for("id:gallery-name")?;
        app.wait_for("id:gallery-alert-error")?;
        app.wait_for("id:gallery-install")?;
        // 后两栏和底下的拖动演示件都上屏。
        app.wait_for("id:gallery-card-board")?;
        app.wait_for("id:gallery-avatars")?;
        app.wait_for("id:demo-order")?;
        app.wait_for("text:Mercury")?;
        app.wait_for("id:gallery-notice-plain")?;
        app.wait_for("text:/bar:40/")?;
        // 两件动效演示件（占位骨架、等译文的图标）也在；无头里只验得出在不在，动起来的样子上真机看（移植手册 §5）。
        app.wait_for("id:gallery-skel-bars")?;
        app.wait_for("id:gallery-translation-pending")?;
        app.type_text("id:gallery-name", "a")?;
        app.wait_for("text:/name:a /")?;
        // 清空按钮把名字清掉。
        app.press("id:gallery-name-clear")?;
        app.wait_for("text:/name: notes:/")?;
        Ok(())
    }

    /// 两个演示件整件落在窗口里：拖动调序的五行（滚动容器要撑得开）、通知带的触发按钮
    /// 都没被窗口边裁掉。真机上出过底下那排被裁掉一半的事（无头里只查上屏查不出来）。
    #[test]
    fn the_demos_fit_inside_the_window() -> Result<(), String> {
        let mut app = gallery();
        app.wait_for("id:demo-row-Jupiter")?;
        let bottom = |selector: &str| -> Result<f32, String> {
            let layout = app
                .screen()
                .layout(selector)?
                .ok_or_else(|| format!("{selector} is not on screen"))?;
            assert!(!layout.clipped, "{selector} is clipped");
            Ok(layout.bounds.origin.y.0 + layout.bounds.size.height.0)
        };
        let height = GALLERY_SIZE.height.0;
        assert!(
            bottom("id:demo-rows")? <= bottom("id:demo-row-Jupiter")? + 0.5,
            "the list holds its rows"
        );
        assert!(
            bottom("id:demo-row-Jupiter")? <= height,
            "the reorder demo runs past the window"
        );
        assert!(
            bottom("id:gallery-notice-pinned")? <= height,
            "the notice demo runs past the window"
        );
        // 骨架和等译文的图标排在左边两栏的最底下：加进去之后这两栏也不能长出窗口。
        assert!(
            bottom("id:gallery-skel")? <= height,
            "the skeleton demo runs past the window"
        );
        assert!(
            bottom("id:gallery-translation")? <= height,
            "the translation demo runs past the window"
        );
        let demos = app
            .screen()
            .layout("id:gallery-demos")?
            .ok_or("the demo column is not on screen")?;
        assert_eq!(demos.bounds.size.width.0, 284.0);
        assert!(demos.bounds.origin.x.0 + 284.0 <= GALLERY_SIZE.width.0);
        Ok(())
    }

    /// 画廊窗那样大小的无头引擎。
    fn gallery() -> nsh_testing::Headless {
        #[component]
        fn Harness() -> impl IntoElement {
            nsh_core::element::desktop::window().id("main").content(gallery_content)
        }
        crate::test_support::open(nsh_engine::Root::of::<Harness>(), GALLERY_SIZE, environment())
    }

    fn environment() -> nsh_engine::Environment {
        nsh_engine::Environment {
            os: nsh_core::platform::Os::MacOs,
            color_scheme: nsh_core::platform::ColorScheme::Dark,
            ..nsh_engine::Environment::default()
        }
    }
}
