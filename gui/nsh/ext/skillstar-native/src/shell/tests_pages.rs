//! 壳带着**真页面**的无头测试（Kit 的 `tests/desktop_parity.rs` 里跨壳的流程）。七页都装着
//! 假桥建出来（[`crate::pages::test_hosts`]），流程从侧栏导航点进去；断言的是壳和页面
//! 一起画出来的东西——页面的整窗弹窗开着的时候盖住侧栏、换页的按键不起作用、Esc 收掉
//! 之后导航照旧。页面内部的状态这里读不到（没有带类型的步骤），只断言屏上的东西；钉状态
//! 的用例在各页自己的 `tests/`。

use std::{rc::Rc, sync::Arc, time::Duration};

use nsh_core::element::{AnyValue, Children, PropError, PropSpec, Slot, TsTypes};
use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{
    PageHost, PageSlot, Shell,
    tests::{english, mount, shown, wait_until},
};
use crate::{
    caption,
    gui_prefs::GuiPrefs,
    nav::PageId,
    pages::{accounts, marketplace, my_skills::tests},
    page::Cx,
    test_support::{
        self,
        geom::{Rect, label, near, rect, settled_rect, takes_presses, visible},
    },
    theme::{ThemeMode, Token},
};
use nsh_engine::{Points, Size};
use nsh_core::Point;

/// 等一样东西消失最多给这么久。
const GONE: Duration = Duration::from_secs(5);

/// 在引擎线程上（组件体里）建壳：真页面，各页装着假桥；`prefs` 的语言、真设置页。
fn build(prefs: GuiPrefs, pages: Vec<PageSlot>) -> Cx<Shell> {
    caption::override_for_tests(None);
    Cx::live(Shell::new(prefs, pages, crate::pages::test_settings(), None))
}

#[component]
fn PagesHarness() -> impl IntoElement {
    let shell = build(english(), crate::pages::test_hosts());
    shell.with(Shell::wire);
    mount(&shell)
}

fn open() -> Result<Headless, String> {
    let mut app = test_support::desktop(Root::of::<PagesHarness>());
    app.wait_for("id:sidebar-settings")?;
    Ok(app)
}

/// 从侧栏进 `page`（[`crate::nav::PageId::id`] 的名字），等它的容器上屏。
fn enter(app: &mut Headless, nav: &str, page: &str) -> Result<(), String> {
    app.press(&format!("id:{nav}"))?;
    wait_until(&format!("the {page} page shows"), || {
        shown(app, &format!("id:page-container-{page}"))
    })
}

/// 被 `dialog()` 那一层盖住了：无头驱动的 `press` 和真手指一样落在画在上面的那一层，
/// 按被盖住的视图会报「被盖住」。[`takes_presses`] 在这里不适用——屏幕模型只问「按压落到
/// 它自己没有」，不问上面有没有东西盖着。
fn covered(app: &mut Headless, selector: &str) -> bool {
    app.press(selector).is_err()
}

/// 项目页的注册弹窗是整窗的：开着的时候卡片在侧栏右边、遮罩盖住侧栏——导航项和设置按钮
/// 都按不到，⌘数字换页也不动；Esc 收掉之后导航照旧。
/// （Kit `desktop_parity::project_path_dialog_covers_sidebar_and_esc_dismisses`）
#[test]
fn a_projects_dialog_covers_the_sidebar_until_escape() -> Result<(), String> {
    let mut app = open()?;
    enter(&mut app, "nav-projects", "projects")?;
    app.wait_for("id:projects-register-btn")?;
    app.press("id:projects-register-btn")?;
    app.wait_for("id:dialog-confirm-card")?;
    app.wait_for("id:projects-path-input")?;
    let card = rect(&app, "id:dialog-confirm-card");
    let nav = rect(&app, "id:nav-projects");
    assert!(
        card.x > nav.right(),
        "the card sits clear of the sidebar: card {card:?}, sidebar item {nav:?}"
    );
    assert!(
        covered(&mut app, "id:sidebar-settings"),
        "the veil covers the settings button"
    );
    assert!(
        covered(&mut app, "id:nav-decks"),
        "the veil covers the navigation"
    );
    app.press_keys(&["mod+3"])?;
    std::thread::sleep(Duration::from_millis(120));
    assert!(
        visible(&app, "id:dialog-confirm-card") && shown(&app, "id:page-container-projects")?,
        "⌘3 behind the dialog does nothing"
    );
    app.press_keys(&["escape"])?;
    wait_until("Esc dismisses the dialog", || {
        Ok(!visible(&app, "id:dialog-confirm-card"))
    })?;
    enter(&mut app, "nav-decks", "skill_cards")?;
    Ok(())
}

/// 卡组页在壳里新建卡组：从侧栏进页面，点「新建」、起名、挑成员，「创建」才接点击、按下收
/// 弹窗、回到看板。（Kit `desktop_parity::new_deck_accepts_a_name_and_members`）
#[test]
fn a_new_deck_takes_a_name_and_members_inside_the_shell() -> Result<(), String> {
    let mut app = open()?;
    enter(&mut app, "nav-decks", "skill_cards")?;
    app.wait_for("id:deck-new-btn")?;
    app.wait_for("id:deck-card-alpha")?;
    assert!(
        app.screen().shows("Import"),
        "the page speaks the shell's language (en), not its default"
    );
    app.press("id:deck-new-btn")?;
    app.wait_for("id:pack-dialog")?;
    app.wait_for("id:pack-row-demo")?;
    assert!(
        !takes_presses(&app, "id:pack-create"),
        "create waits for a name and a member"
    );
    app.type_text("id:pack-name-editor", "我的卡组")?;
    assert_eq!(
        app.screen().input_text("id:pack-name-editor"),
        Ok(Some("我的卡组")),
        "the typed name is in the editor"
    );
    assert!(
        !takes_presses(&app, "id:pack-create"),
        "a name alone is not enough"
    );
    app.press("id:pack-row-demo")?;
    app.wait_for("id:pack-pill-demo")?;
    assert!(
        takes_presses(&app, "id:pack-create"),
        "a name and a member enable create"
    );
    app.press("id:pack-create")?;
    app.wait_for_gone("id:pack-dialog", GONE)?;
    app.wait_for("id:deck-card-alpha")?;
    Ok(())
}

/// MCP 页的编辑器是整窗的：开着的时候导航按不到、⌘数字换页不动；Esc 收掉之后导航照旧。
/// （Kit `desktop_parity::mcp_editor_covers_sidebar_and_owns_navigation_until_escape`）
#[test]
fn the_mcp_editor_owns_navigation_until_escape() -> Result<(), String> {
    let mut app = open()?;
    enter(&mut app, "nav-mcp", "mcp")?;
    app.wait_for("id:mcp-btn-new")?;
    app.press("id:mcp-btn-new")?;
    app.wait_for("id:mcp-modal-card")?;
    app.press("id:mcp-add-mode-manual")?;
    app.wait_for("id:mcp-editor-name")?;
    assert!(
        covered(&mut app, "id:sidebar-settings"),
        "the backdrop covers the sidebar"
    );
    app.press_keys(&["mod+1"])?;
    std::thread::sleep(Duration::from_millis(120));
    assert!(
        visible(&app, "id:mcp-modal-card") && shown(&app, "id:page-container-mcp")?,
        "⌘1 behind the editor does nothing"
    );
    app.press_keys(&["escape"])?;
    wait_until("Esc closes the editor", || {
        Ok(!visible(&app, "id:mcp-modal-card"))
    })?;
    app.press_keys(&["mod+1"])?;
    wait_until("⌘1 navigates again", || {
        shown(&app, "id:page-container-my_skills")
    })?;
    Ok(())
}

/// 设置弹窗在 960×600 的窗口里居中（Kit 量的是 912×552、离四边 24）；在设置页里把语言换成
/// 英文之后，壳后面挂着的真页面跟着换成英文。
/// （Kit `desktop_parity::settings_are_centered_and_propagate_to_mounted_pages`）
#[test]
fn the_settings_dialog_is_centered_and_the_language_reaches_the_pages() -> Result<(), String> {
    let mut app = test_support::desktop(nsh_engine::Root::of::<ChinesePagesHarness>());
    // 等壳自己的窗口开出来再改视口：桌面运行的视口步骤改的是应用自己那扇窗，窗还没开就
    // 改的是看不见的宿主窗，随后开出来的应用窗还是默认大小。
    app.wait_for("id:sidebar-settings")?;
    app.set_viewport(Size::new(Points(960.0), Points(600.0)))?;
    app.press("id:sidebar-settings")?;
    app.wait_for("id:settings-dialog")?;
    let dialog = settled_rect(&mut app, "id:settings-dialog");
    assert!(
        near(dialog.w, 912.0) && near(dialog.h, 552.0),
        "the dialog leaves 24 on every side: {dialog:?}"
    );
    assert!(near(dialog.x, 24.0) && near(dialog.y, 24.0), "{dialog:?}");
    // 弹窗开在「智能体」一节：外观和语言在「常规」里。
    app.press("id:settings-general")?;
    app.wait_for("id:ui-lang-en")?;
    app.press("id:appearance-paper")?;
    app.press("id:ui-lang-en")?;
    app.press("id:settings-close")?;
    wait_until("the overlay closes", || {
        Ok(!shown(&app, "id:settings-dialog")?)
    })?;
    enter(&mut app, "nav-decks", "skill_cards")?;
    app.wait_for("id:deck-new-btn")?;
    assert!(
        app.screen().shows("Import"),
        "the mounted page follows the language picked in settings"
    );
    Ok(())
}

/// 设置弹窗开着的时候切主题，弹窗自己那几样跟着换：关闭按钮的底色和细边、卡片四周的细边
/// 都是新主题的值。弹窗只在开合时重建（开着的时候里面的输入框不丢焦点），里面按建它那一刻
/// 的主题写死的颜色不会自己走——2026-12-22 真机上在弹窗里切到浅色，关闭按钮和卡片四周
/// 还是深色那一套，关掉重开才对。页面自己那部分照旧跟着主题重画。
#[test]
fn the_open_settings_dialog_follows_a_theme_change() -> Result<(), String> {
    let mut app = open()?;
    app.press("id:sidebar-settings")?;
    app.wait_for("id:settings-dialog")?;
    app.press("id:settings-general")?;
    app.wait_for("id:appearance-paper")?;

    // `view_style` 报的是打包好的 `0xRRGGBBAA`。
    let packed = |color: nsh_core::Hsla| nsh_core::Rgba::from(color).to_packed().0;
    let style = |app: &mut Headless, selector: &str| {
        app.screen()
            .view_style(selector)
            .and_then(|style| style.ok_or_else(|| format!("{selector} is not on screen")))
    };
    let close_before = style(&mut app, "id:settings-close")?;
    assert_eq!(
        close_before.background_color,
        Some(packed(Token::Card.color(ThemeMode::Current)))
    );
    assert_eq!(
        close_before.border_colors,
        [packed(Token::Border.color(ThemeMode::Current)); 4]
    );

    app.press("id:appearance-paper")?;
    wait_until("the close button takes the light theme's fill", || {
        Ok(app
            .screen()
            .view_style("id:settings-close")?
            .is_some_and(|style| {
                style.background_color == Some(packed(Token::Card.color(ThemeMode::Paper)))
            }))
    })?;
    let close_after = style(&mut app, "id:settings-close")?;
    assert_eq!(
        close_after.border_colors,
        [packed(Token::Border.color(ThemeMode::Paper)); 4]
    );
    let card = style(&mut app, "id:settings-dialog")?;
    assert_eq!(
        card.border_colors,
        [packed(Token::Border.color(ThemeMode::Paper)); 4]
    );
    // 弹窗还开着，里面的内容照常在。
    assert!(shown(&app, "id:appearance-paper")?);
    Ok(())
}

/// MCP 商店的卡片格在壳里铺满内容宽、三列 336，两缘和卡组页的卡、顶栏对齐（Kit 的
/// `mcp_store_keeps_existing_results_while_searching_and_opens_a_copy` 量的是「骨架卡宽 =
/// （商店视图宽 − 32）÷ 3」，同一个数）。搬的时候 `store_body` 里多留了一层内边距，量到的
/// 宽度少了 80，三列变两列（472）——壳里量一次钉住。
#[test]
fn the_mcp_store_card_is_336_wide_inside_the_shell() -> Result<(), String> {
    let mut app = open()?;
    enter(&mut app, "nav-mcp", "mcp")?;
    app.press("id:mcp-tab-store")?;
    app.wait_for("id:mcp-store-card-local")?;
    let card = settled_rect(&mut app, "id:mcp-store-card-local");
    assert!(
        near(card.w, 336.0),
        "the store card keeps Kit's width inside the shell: {card:?}"
    );
    Ok(())
}

/// 中文偏好的壳（语言从中文换成英文才看得出来）。
#[component]
fn ChinesePagesHarness() -> impl IntoElement {
    let shell = build(GuiPrefs::default(), crate::pages::test_hosts());
    shell.with(Shell::wire);
    mount(&shell)
}

/// 带真通知带的壳：钉住一条通知（不会自己走）。
#[component]
fn BandPagesHarness() -> impl IntoElement {
    let band = Cx::live(crate::notice_band_view::NoticeBandView::new());
    band.with(|band, cx| {
        band.display(
            &crate::events::ToastRequest {
                tone: crate::events::ToastTone::Error,
                message: "band-pinned".into(),
                replace_key: None,
                pinned: true,
                action: None,
                ttl_ms: None,
                kind: None,
                pending: None,
                undo: false,
            },
            cx,
        )
    });
    caption::override_for_tests(None);
    let shell = Cx::live(Shell::new(
        english(),
        crate::pages::test_hosts(),
        crate::pages::test_settings(),
        Some(band),
    ));
    shell.with(Shell::wire);
    mount(&shell)
}

/// 通知带挂着的时候，带子以外的空白不挡点击。带子那一行横贯整个工作区，可只有带子本身
/// 接点击：同一行里带子两边的页面照常按得到（Kit 的带子不 `occlude`，点击穿过去；nsh
/// 里一块没声明「不接点击」的视图会挡住它下面的一切）。
#[test]
fn the_notice_band_row_passes_presses_through_outside_the_band() -> Result<(), String> {
    let mut app = test_support::desktop(Root::of::<BandPagesHarness>());
    app.wait_for("id:sidebar-settings")?;
    enter(&mut app, "nav-decks", "skill_cards")?;
    app.wait_for("id:deck-card-alpha")?;
    app.wait_for("id:notice-band")?;
    let row = rect(&app, "id:notice-band");
    let page = rect(&app, "id:page-container-skill_cards");
    assert!(
        row.w > page.w * 0.9,
        "the band's row spans the workspace: row {row:?}, page {page:?}"
    );
    // 第一张卡的上沿落在带子那一行里（带子居中，卡在最左边，那一点是空的）：按在卡的
    // 这一点上，按压要落到卡上。
    let card = rect(&app, "id:deck-card-alpha");
    let in_row = row.y + row.h / 2.0 - card.y;
    assert!(
        in_row >= 0.0 && in_row < card.h,
        "the first card reaches into the band's row: card {card:?}, row {row:?}"
    );
    app.press_at("id:deck-card-alpha", Point::new(Points(4.0), Points(in_row)))?;
    app.wait_for("id:close-deck-detail-drawer")?;
    // 设置弹窗开着时带子换画在弹窗之上：关闭按钮在带子那一行里、带子右边，照旧按得到。
    app.press("id:sidebar-settings")?;
    app.wait_for("id:settings-dialog")?;
    app.press("id:settings-close")?;
    wait_until("the close button closes the overlay", || {
        Ok(!shown(&app, "id:settings-dialog")?)
    })?;
    Ok(())
}

/// 夹具根组件的 props：壳的各页在引擎线程上怎么排（有的用例要给某一页换一份夹具）。
/// props 要能克隆、能比较，所以包着一扇造页面表的闭包。类型带泛型参数不是多余的：
/// `#[component]` 见到不带参数的裸路径，会当成同名的 derive 宏去展开。
struct Factory<T>(Arc<dyn Fn() -> T + Send + Sync>);

impl<T> Clone for Factory<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> PartialEq for Factory<T> {
    /// 按闭包的身份比：挂载时引擎拿它判断要不要把根给的 props 换上去，恒等的实现会让
    /// 根停在 `initial()` 的默认页面上。
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Props for Factory<Vec<PageSlot>> {
    fn spec(_types: &mut TsTypes) -> Vec<PropSpec> {
        Vec::new()
    }

    fn initial() -> Self {
        Self(Arc::new(crate::pages::test_hosts))
    }

    fn set(&mut self, name: &str, _value: Option<AnyValue>) -> Result<bool, PropError> {
        Err(PropError(format!("unknown prop `{name}`")))
    }

    fn set_slot(&mut self, _name: &str, _slot: Option<Slot>) -> bool {
        false
    }

    fn set_children(&mut self, _children: Children) -> bool {
        false
    }
}

/// 带真页面的壳，页面表由 props 给；根上另挂一个主题探针（见 [`theme_probe`]）。
#[component]
fn SlotsHarness(props: Factory<Vec<PageSlot>>) -> impl IntoElement {
    let shell = build(english(), (props.0)());
    shell.with(Shell::wire);
    // 和 [`mount`] 同一棵树，外面包一层、右上角多挂一个主题探针。
    test_support::window(move || {
        view()
            .flex()
            .size_full()
            .child(shell.read(|page| Shell::tree(page, &shell)))
            .child(theme_probe())
            .into_element()
    })
}

/// 此刻的主题是深是浅（全应用一个信号，只在引擎线程上读得到）：写成一个不接点击的小
/// 标签，跟主题重画。
fn theme_probe() -> AnyElement {
    crate::page::repaint(
        || {
            crate::theme::mode().get();
        },
        || {
            view()
                .test_id("theme-probe")
                .absolute()
                .right(px(12.0))
                .bottom(px(12.0))
                .w(px(96.0))
                .h(px(16.0))
                .pointer_events(PointerEvents::BoxNone)
                .child(text(if crate::theme::mode().get().is_light() {
                    "theme:paper"
                } else {
                    "theme:dark"
                }))
        },
    )
}

/// 把 `id` 那一页换成 `host`。
fn replace(mut pages: Vec<PageSlot>, id: PageId, host: Rc<dyn PageHost>) -> Vec<PageSlot> {
    if let Some(slot) = pages.iter_mut().find(|slot| slot.id == id) {
        slot.host = host;
    }
    pages
}

/// 带真页面的壳，页面表经 `arrange` 改（在引擎线程上调）。根上带主题探针。
fn open_arranged(
    arrange: impl Fn(Vec<PageSlot>) -> Vec<PageSlot> + Send + Sync + 'static,
) -> Headless {
    let arrange = Arc::new(arrange);
    test_support::desktop(Root::new::<SlotsHarness>(move || {
        let arrange = arrange.clone();
        Factory(Arc::new(move || arrange(crate::pages::test_hosts())))
    }))
}

/// 技能页带着侧栏 GitHub 入口的记录桥开出来的壳。`recording` 的句柄测试线程留着。
fn open_with_github(recording: tests::Recording) -> (Headless, tests::Recording) {
    let inside = recording.clone();
    let app = open_arranged(move |pages| {
        replace(
            pages,
            PageId::MySkills,
            tests::fake_host_with_github(Rc::new(tests::RecordingSidebarBridge(
                inside.clone(),
            ))),
        )
    });
    (app, recording)
}

/// 账号页带着 `count` 个供应商开出来的壳。
fn open_with_agents(count: usize) -> Headless {
    open_arranged(move |pages| replace(pages, PageId::Accounts, accounts::tests::fake_host_with_agents(count)))
}

/// 技能导航把每一页都画得出来：壳一开落在技能页，点导航换页，那一页自己的东西跟着上屏
/// （项目页的「注册」、卡组页的卡、市场页的页签和卡、MCP 页的「新建」）。（Kit
/// `shell_smoke::shell_view_renders_the_skills_nav`；Kit 量的是各页加载中的骨架，nsh 的夹具
/// 装的是同步假桥，内容当场就到）
#[test]
fn the_skills_nav_shows_a_page_of_its_own_for_every_entry() -> Result<(), String> {
    let mut app = open()?;
    app.wait_for("id:my-skills-search")?;
    assert!(shown(&app, "id:nav-skills")?);
    enter(&mut app, "nav-projects", "projects")?;
    app.wait_for("id:projects-register-btn")?;
    enter(&mut app, "nav-decks", "skill_cards")?;
    app.wait_for("id:deck-card-alpha")?;
    enter(&mut app, "nav-market", "marketplace")?;
    app.wait_for("id:mk-tabs")?;
    app.wait_for("id:mk-card-a")?;
    enter(&mut app, "nav-mcp", "mcp")?;
    app.wait_for("id:mcp-btn-new")?;
    Ok(())
}

/// 官方发布者卡下钻：点卡，发布者详情页在壳里打开（它不在侧栏导航里，由这一下推出来），
/// 首读经这一页的桥答——清单里是夹具给的那个仓库，面包屑写发布者名；「返回」把页切回
/// 市场。（Kit `shell_smoke::shell_bus_select_publisher_opens_publisher_detail`）
#[test]
fn an_official_publisher_card_opens_its_page_in_the_shell() -> Result<(), String> {
    let mut app = open_arranged(|pages| {
        replace(
            pages,
            PageId::PublisherDetail,
            marketplace::tests::fake_publisher_host_with(marketplace::tests::one_repo_state()),
        )
    });
    app.wait_for("id:sidebar-settings")?;
    enter(&mut app, "nav-market", "marketplace")?;
    app.press("id:mk-tab-official")?;
    app.wait_for("id:pub-card-nvidia")?;
    app.press("id:pub-card-nvidia")?;
    wait_until("the publisher page opens", || {
        shown(&app, "id:page-container-publisher_detail")
    })?;
    app.wait_for("id:pub-repo-row-nvidia/skills")?;
    assert_eq!(label(&app, "id:pd-crumb-publisher"), "nvidia");
    app.press("id:pd-back-btn")?;
    wait_until("back returns to the market", || {
        shown(&app, "id:page-container-marketplace")
    })?;
    Ok(())
}

/// 市场页的快捷键与阅读器：⌘2 换到市场页，⌘F 把焦点交给搜索框，打进去一条来源就出直连
/// 横幅；详情里「查看 skill-md」开的阅读器压住整窗（960×600 的窗口里遮罩铺满、卡片离左
/// 200、高 450–468），开着的时候换页的快捷键不起作用，Esc 收掉之后横幅还在；再开一次，
/// 点遮罩也收。（Kit `desktop_parity::marketplace_shortcut_focuses_search_and_reader_owns_the_whole_window`）
#[test]
fn the_marketplace_shortcut_focusses_search_and_the_reader_owns_the_window(
) -> Result<(), String> {
    let mut app = open()?;
    app.set_viewport(Size::new(Points(960.0), Points(600.0)))?;
    app.press_keys(&["mod+2"])?;
    wait_until("⌘2 opens the market", || {
        shown(&app, "id:page-container-marketplace")
    })?;
    app.press_keys(&["mod+f"])?;
    app.type_text("id:mk-search-editor", "example/toolkit")?;
    app.wait_for("id:mk-direct-source-banner")?;

    app.press("id:mk-card-a")?;
    app.wait_for("id:mk-view-skill-md")?;
    app.press("id:mk-view-skill-md")?;
    app.wait_for("id:mk-skill-md-card")?;
    app.wait_for("id:mk-skill-md-body")?;
    let card = settled_rect(&mut app, "id:mk-skill-md-card");
    let veil = rect(&app, "id:modal-veil");
    assert!(
        near(veil.w, 960.0) && near(veil.h, 600.0) && near(veil.x, 0.0) && near(veil.y, 0.0),
        "the veil covers the whole window: {veil:?}"
    );
    assert!(near(card.x, 200.0), "the card is centred: {card:?}");
    assert!(
        card.h >= 450.0 && card.h <= 468.0,
        "the long document fills the card up to the window cap: {card:?}"
    );
    app.press_keys(&["mod+1"])?;
    std::thread::sleep(Duration::from_millis(120));
    assert!(
        visible(&app, "id:mk-skill-md-card") && shown(&app, "id:page-container-marketplace")?,
        "⌘1 behind the reader does nothing"
    );
    app.press_keys(&["escape"])?;
    app.wait_for_gone("id:mk-skill-md-card", GONE)
        .map_err(|error| format!("Esc behind the reader: {error}"))?;
    assert!(
        visible(&app, "id:mk-direct-source-banner"),
        "closing the reader leaves the search and its banner"
    );

    app.press("id:mk-view-skill-md")?;
    app.wait_for("id:mk-skill-md-card")?;
    app.press_at("id:modal-veil", Point::new(Points(28.0), Points(100.0)))?;
    app.wait_for_gone("id:mk-skill-md-card", GONE)
        .map_err(|error| format!("a press on the veil: {error}"))?;
    Ok(())
}

/// 侧栏底部的 GitHub 入口在壳里画出来，归技能页（`PageHost::sidebar_entry`）：连着时写
/// 登录名、带「刷新」「退出」，落在侧栏里、页脚按钮之上；侧栏收起只剩 28 的图标按钮，
/// 展开都回来；连着时点它进共享频道，不经桥。（Kit `shell_smoke` 的侧栏条目 +
/// `sidebar_github::connected_sidebar_github_entry_shows_status_refresh_and_logout`）
#[test]
fn the_github_entry_sits_in_the_sidebar_and_collapses_to_its_icon() -> Result<(), String> {
    let (mut app, recording) = open_with_github(tests::Recording::connected("octo"));
    app.wait_for("id:sidebar-github-logout")?;
    assert_eq!(label(&app, "id:sidebar-github-status"), "@octo");
    let entry = settled_rect(&mut app, "id:sidebar-github-entry");
    let page = rect(&app, "id:page-container-my_skills");
    let settings = rect(&app, "id:sidebar-settings");
    assert!(
        entry.right() <= page.x,
        "the entry sits in the sidebar, clear of the page: {entry:?} vs {page:?}"
    );
    assert!(
        entry.bottom() <= settings.y,
        "the entry sits above the footer buttons: {entry:?} vs {settings:?}"
    );
    app.press("id:sidebar-collapse")?;
    wait_until("the sidebar collapses", || {
        Ok(!visible(&app, "id:sidebar-github-status") && visible(&app, "id:sidebar-github-entry"))
    })?;
    assert!(
        !visible(&app, "id:sidebar-github-refresh") && !visible(&app, "id:sidebar-github-logout"),
        "collapsed: just the icon"
    );
    let icon = settled_rect(&mut app, "id:sidebar-github-entry");
    assert!(
        near(icon.w, 28.0) && near(icon.h, 28.0),
        "collapsed it is a 28×28 icon button: {icon:?}"
    );
    app.press("id:sidebar-collapse")?;
    app.wait_for("id:sidebar-github-logout")?;
    assert_eq!(label(&app, "id:sidebar-github-status"), "@octo");
    app.press("id:sidebar-github-entry")?;
    app.wait_for("id:channels-workspace")?;
    assert!(
        recording.calls().is_empty(),
        "opening the shared channels does not touch the bridge: {:?}",
        recording.calls()
    );
    Ok(())
}

/// 没登录时点入口开技能页自己的登录弹层：整窗的一层，盖住侧栏和导航；弹层等着授权，
/// 入口改写「Authorizing…」；Esc 收掉之后入口还在，桥一下都没被碰。（Kit 壳
/// `github_entry_clicked` 托管登录弹层的那一条 + 它对 `GitHubFlowChanged` 的处理）
#[test]
fn a_signed_out_github_entry_opens_the_sign_in_dialog_over_the_shell() -> Result<(), String> {
    let (mut app, recording) = open_with_github(tests::Recording::default());
    app.wait_for("id:sidebar-github-entry")?;
    assert_eq!(label(&app, "id:sidebar-github-status"), "Sign in");
    app.press("id:sidebar-github-entry")?;
    app.wait_for("id:github-sign-in-card")?;
    assert!(
        covered(&mut app, "id:sidebar-settings") && covered(&mut app, "id:nav-decks"),
        "the sign-in dialog covers the sidebar"
    );
    wait_until("the entry follows the sign-in flow", || {
        Ok(label(&app, "id:sidebar-github-status") == "Authorizing\u{2026}")
    })?;
    app.press_keys(&["escape"])?;
    app.wait_for_gone("id:github-sign-in-card", GONE)?;
    assert!(visible(&app, "id:sidebar-github-entry"));
    assert!(
        recording.calls().is_empty(),
        "the sign-in dialog has its own bridge: {:?}",
        recording.calls()
    );
    Ok(())
}

/// 侧栏的四个控件都动壳：「账号」那一层切到账号页、供应商栏画在侧栏里；收起让侧栏变窄；
/// 主题按钮把全局主题换成浅色；设置按钮开弹窗、关闭按钮收掉。（Kit
/// `shell_smoke::sidebar_controls_change_the_shell_state` +
/// `sidebar_accounts_mode_shows_the_accounts_provider_menu`）
#[test]
fn the_sidebar_controls_switch_to_accounts_collapse_toggle_the_theme_and_open_settings(
) -> Result<(), String> {
    let mut app = open_arranged(|pages| pages);
    app.wait_for("id:nav-skills")?;
    app.wait_for("text:theme:dark")?;
    let wide = rect(&app, "id:page-container-my_skills");

    app.press("id:mode-accounts")?;
    wait_until("the Accounts mode shows the accounts page", || {
        shown(&app, "id:page-container-accounts")
    })?;
    app.wait_for("id:rail-codex")?;
    let rail = rect(&app, "id:rail-codex");
    let page = rect(&app, "id:page-container-accounts");
    assert!(
        rail.right() <= page.x && rail.x >= 0.0,
        "the providers sit in the sidebar, clear of the page: {rail:?} vs {page:?}"
    );
    // 侧栏展开：行上是图标、名称和账号数（Kit 的 accounts_rail_view_rows_click_select）。
    app.wait_for("id:rail-name-codex")?;
    app.wait_for("id:rail-count-codex")?;
    app.wait_for("id:accounts-rail-box")?;

    app.press("id:sidebar-collapse")?;
    wait_until("the rail collapses", || {
        Ok(rect(&app, "id:page-container-accounts").x < wide.x - 80.0)
    })?;
    // 收起：每一行只剩图标（Kit 的 accounts_rail_view_collapsed_hides_name_and_count）。
    wait_until("the collapsed rail drops the names and counts", || {
        Ok(app.screen().count("id:rail-name-codex")? == 0
            && app.screen().count("id:rail-count-codex")? == 0)
    })?;
    assert!(visible(&app, "id:rail-codex"), "the collapsed rail still lists the providers");

    app.press("id:sidebar-theme")?;
    app.wait_for("text:theme:paper")?;

    app.press("id:sidebar-settings")?;
    app.wait_for("id:settings-dialog")?;
    app.press("id:settings-close")?;
    wait_until("the close button closes settings", || {
        Ok(!shown(&app, "id:settings-dialog")?)
    })?;
    Ok(())
}

/// 不在前面的页面留着状态：在技能页的搜索框里打了字、切到项目页（技能页不在屏上），切
/// 回来字还在。（Kit `shell_smoke::shell_keeps_inactive_page_containers_mounted_but_hidden`
/// 钉的是「容器还挂在树上、只是藏起来」；nsh 把不在前的页面从布局树里摘掉，留下来的是
/// 页面和它的状态——用户看得见的是这一条。）
#[test]
fn inactive_pages_keep_their_state_while_hidden() -> Result<(), String> {
    let mut app = open()?;
    app.wait_for("id:my-skills-search")?;
    app.type_text("id:my-skills-search", "alp")?;
    enter(&mut app, "nav-projects", "projects")?;
    assert!(!visible(&app, "id:page-container-my_skills"));
    assert!(app.screen().layout("id:my-skills-search")?.is_none());
    enter(&mut app, "nav-skills", "my_skills")?;
    assert_eq!(app.screen().input_text("id:my-skills-search")?, Some("alp"));
    assert!(!visible(&app, "id:page-container-projects"));
    Ok(())
}

/// 品牌标点了打开仓库（测试里只记不开）、不换页；Skills 那一组导航盒和模式开关的运动块
/// 各铺满自己的轨道；收起之后拖动槽在 64–72、品牌标 32 宽，和导航、模式开关同一条
/// 中轴。（Kit `shell_smoke::sidebar_brand_opens_the_repository_and_collapsed_controls_stay_centered`）
#[test]
fn the_brand_mark_opens_the_repository_and_the_collapsed_rail_stays_centered(
) -> Result<(), String> {
    const REPOSITORY: &str = "https://github.com/xxww0098/SkillStar";
    let mut app = open()?;
    app.wait_for("id:nav-skills")?;
    let nav_box = settled_rect(&mut app, "id:skills-nav-box");
    let nav = rect(&app, "id:nav-skills");
    assert!(
        near(nav_box.x, nav.x) && near(nav_box.right(), nav.right()),
        "the nav box is as wide as a nav row: {nav_box:?} vs {nav:?}"
    );
    let motion = settled_rect(&mut app, "id:mode-switch-motion");
    let skills_mode = rect(&app, "id:mode-skills");
    assert!(
        near(motion.x, skills_mode.x) && near(motion.right(), skills_mode.right()),
        "the sliding pill covers the Skills half: {motion:?} vs {skills_mode:?}"
    );
    assert!(app.screen().opened_urls().is_empty());
    app.press("id:sidebar-brand-mark")?;
    wait_until("the brand mark opens the repository", || {
        Ok(app.screen().opened_urls().iter().any(|url| url == REPOSITORY))
    })?;
    assert!(
        shown(&app, "id:page-container-my_skills")?,
        "opening the repository does not navigate"
    );

    app.press("id:sidebar-collapse")?;
    let gutter = settled_rect(&mut app, "id:shell-rail-drag");
    assert!(
        near(gutter.x, 64.0) && near(gutter.right(), 72.0),
        "collapsed: the drag gutter sits at 64–72: {gutter:?}"
    );
    let mark = rect(&app, "id:sidebar-brand-mark");
    assert!(near(mark.w, 32.0), "the mark keeps its 32: {mark:?}");
    let decks = rect(&app, "id:nav-decks");
    let mode = rect(&app, "id:mode-skills");
    let axis = mark.x + mark.w / 2.0;
    assert!(
        near(axis, decks.x + decks.w / 2.0) && near(axis, mode.x + mode.w / 2.0),
        "mark, nav and mode share one axis: {mark:?} {decks:?} {mode:?}"
    );
    Ok(())
}

/// 最小窗口（960×600）下供应商多了只在侧栏那一栏里滚：品牌标、模式开关、GitHub 入口和
/// 设置按钮都不动；滚到底最后一个供应商露出来。（Kit
/// `shell_smoke::minimum_window_scrolls_providers_without_moving_the_brand_or_footer`）
#[test]
fn a_long_provider_list_scrolls_inside_the_rail_without_moving_the_fixed_controls(
) -> Result<(), String> {
    let mut app = open_with_agents(30);
    app.wait_for("id:sidebar-settings")?;
    app.set_viewport(Size::new(Points(960.0), Points(600.0)))?;
    app.wait_for("id:sidebar-github-entry")?;
    let controls = [
        "id:sidebar-brand-mark",
        "id:mode-accounts",
        "id:sidebar-github-entry",
        "id:sidebar-settings",
    ];
    app.press("id:mode-accounts")?;
    app.wait_for("id:rail-example-0")?;
    let fixed: Vec<Rect> = controls.map(|id| rect(&app, id)).to_vec();
    let lane = rect(&app, "id:sidebar-accounts-slot");
    assert!(
        lane.bottom() <= fixed[2].y,
        "the lane ends above the GitHub entry: {lane:?} vs {:?}",
        fixed[2]
    );
    assert!(visible(&app, "id:rail-example-0"));
    assert!(
        !visible(&app, "id:rail-example-29"),
        "the last provider starts off screen"
    );
    app.wheel("id:sidebar-accounts-slot", point(Points(0.0), Points(90_000.0)))?;
    wait_until("the lane scrolls to the last provider", || {
        Ok(visible(&app, "id:rail-example-29"))
    })?;
    let after: Vec<Rect> = controls.map(|id| rect(&app, id)).to_vec();
    assert_eq!(fixed, after, "the fixed controls do not move");
    Ok(())
}

/// 在侧栏点一个供应商就切到它，并把账号页的检索清掉。（Kit
/// `desktop_parity::provider_click_in_shell_resets_account_filters`）
#[test]
fn clicking_a_provider_in_the_rail_switches_to_it_and_clears_the_search(
) -> Result<(), String> {
    let mut app = open_with_agents(6);
    app.wait_for("id:mode-accounts")?;
    app.press("id:mode-accounts")?;
    app.wait_for("id:rail-example-3")?;
    app.type_text("id:acct-search", "old")?;
    assert_eq!(app.screen().input_text("id:acct-search")?, Some("old"));
    app.press("id:rail-example-3")?;
    wait_until("the provider click clears the search", || {
        Ok(app.screen().input_text("id:acct-search")?.is_none_or(str::is_empty))
    })?;
    Ok(())
}

/// 导入弹窗是整窗的一层：开着的时候侧栏按不到、⌘数字换页不动，Esc 收掉之后导航照旧。
/// （Kit `workspace_keys_route_pages_and_dismiss_overlays` 吞导航键的那一半，和壳 `menu_key`
/// 对导入弹窗的 Esc）
#[test]
fn the_import_dialog_swallows_navigation_until_escape() -> Result<(), String> {
    let mut app = open()?;
    app.wait_for("id:my-skills-import")?;
    app.press("id:my-skills-import")?;
    app.wait_for("id:import-modal-card")?;
    assert!(
        covered(&mut app, "id:sidebar-settings") && covered(&mut app, "id:nav-decks"),
        "the import dialog covers the sidebar"
    );
    app.press_keys(&["mod+3"])?;
    std::thread::sleep(Duration::from_millis(120));
    assert!(
        visible(&app, "id:import-modal-card") && shown(&app, "id:page-container-my_skills")?,
        "⌘3 behind the import dialog does nothing"
    );
    app.press_keys(&["escape"])?;
    app.wait_for_gone("id:import-modal-card", GONE)?;
    enter(&mut app, "nav-decks", "skill_cards")?;
    Ok(())
}

/// 最小窗口（960×600）下账号页的工具栏折成两行：顶栏跟着变高，通知带贴到它下沿，不按
/// 一行的高度算；折下去的「添加」那一组还在窗口里。（Kit
/// `desktop_parity::notice_tracks_the_bottom_of_a_wrapped_toolbar`）
#[test]
fn the_notice_band_follows_the_bottom_of_a_wrapped_toolbar() -> Result<(), String> {
    let mut app = test_support::desktop(Root::of::<BandPagesHarness>());
    app.wait_for("id:sidebar-settings")?;
    app.set_viewport(Size::new(Points(960.0), Points(600.0)))?;
    app.press_keys(&["mod+6"])?;
    wait_until("accounts shows", || {
        shown(&app, "id:page-container-accounts")
    })?;
    app.wait_for("id:acct-toolbar-add")?;
    wait_until("the band settles under the wrapped toolbar", || {
        if !(shown(&app, "id:notice-band")? && shown(&app, "id:acct-top-drag")?) {
            return Ok(false);
        }
        let top = rect(&app, "id:acct-top-drag");
        let band = rect(&app, "id:notice-band");
        Ok(top.h > crate::layout::TOOLBAR_H && near(band.y, top.bottom() + 12.0))
    })?;
    let top = rect(&app, "id:acct-top-drag");
    let band = rect(&app, "id:notice-band");
    assert!(
        near(band.x + band.w / 2.0, top.x + top.w / 2.0),
        "the band is centred under the toolbar: band {band:?}, toolbar {top:?}"
    );
    let page = rect(&app, "id:page-container-accounts");
    let add = rect(&app, "id:acct-toolbar-add");
    assert!(
        add.right() <= page.right() + 0.6 && add.bottom() <= top.bottom() + 0.6,
        "the add button stays inside the window: {add:?}, page {page:?}, toolbar {top:?}"
    );
    Ok(())
}

/// Esc 只收开着的那一个菜单：技能页的排序、MCP 的「更多」、账号页的自动刷新与筛选。次序照
/// Kit（`toolbar_keyboard::escape_closes_only_the_open_keyboard_menu`）：点开 → Tab（焦点进
/// 菜单）→ Esc 收起、页面还在 → 回车在触发钮上重开 → Esc 再收。焦点怎么回到触发钮的见
/// `chrome::menu_tests`。
#[test]
fn escape_closes_only_the_open_menu_on_each_page() -> Result<(), String> {
    let mut app = open()?;
    for (nav, page, trigger, panel) in [
        ("", "my_skills", "my-skills-sort-trigger", "my-skills-sort-panel"),
        ("nav-mcp", "mcp", "mcp-btn-more", "mcp-more-menu"),
        (
            "mode-accounts",
            "accounts",
            "acct-auto-refresh-trigger",
            "acct-auto-refresh-panel",
        ),
        ("mode-accounts", "accounts", "acct-filter-trigger", "acct-filter-panel"),
    ] {
        if !nav.is_empty() {
            app.press(&format!("id:{nav}"))?;
            wait_until(&format!("the {page} page shows"), || {
                shown(&app, &format!("id:page-container-{page}"))
            })?;
        }
        app.press(&format!("id:{trigger}"))?;
        app.wait_for(&format!("id:{panel}"))?;
        app.press_keys(&["tab"])?;
        app.press_keys(&["escape"])?;
        wait_until(&format!("Esc closes {panel}"), || {
            Ok(!shown(&app, &format!("id:{panel}"))?)
        })?;
        assert!(
            shown(&app, &format!("id:page-container-{page}"))?,
            "the page stays"
        );
        // 焦点回到触发钮上：回车重开的是这一个菜单。
        app.press_keys(&["enter"])?;
        wait_until(&format!("Enter reopens {panel} from its trigger"), || {
            shown(&app, &format!("id:{panel}"))
        })?;
        app.press_keys(&["escape"])?;
        wait_until(&format!("Esc closes {panel} again"), || {
            Ok(!shown(&app, &format!("id:{panel}"))?)
        })?;
    }
    Ok(())
}

/// 设置弹窗里的键盘链路（Kit `desktop_parity::settings_slash_focus_enter_breadcrumb_and_section_navigation`）：
/// `/` 把焦点交给检索框，打字出命中，回车进命中的分区，面包屑的根回到检索结果，检索框里再打
/// 出清除钮，分区导航照常换分区。
#[test]
fn slash_searches_the_settings_and_enter_opens_the_hit() -> Result<(), String> {
    let mut app = open()?;
    app.press("id:sidebar-settings")?;
    app.wait_for("id:settings-dialog")?;
    app.wait_for("id:settings-search")?;
    app.press_keys(&["/"])?;
    // 焦点在检索框里：不带选择器地打字，字应该落在那儿（命中出来就是证明）。
    for key in ["p", "r", "o", "x", "y"] {
        app.press_key(key)?;
    }
    app.wait_for("id:settings-result-settings.networkProxy")?;
    app.press_key("enter")?;
    app.wait_for("id:proxy-host-editor")?;
    app.press("id:settings-breadcrumb-root")?;
    app.wait_for("id:settings-results")?;
    assert!(
        !shown(&app, "id:settings-breadcrumb-current")?,
        "the root has no current crumb"
    );
    app.press_keys(&["/"])?;
    app.press("id:settings-general")?;
    app.wait_for("id:appearance-paper")?;
    Ok(())
}

/// ⌘F 把键盘焦点交给市场页的搜索框（Kit `desktop_parity::marketplace_shortcut_focuses_search_and_reader_owns_the_whole_window`
/// 的前半，这里不带选择器打字、焦点真落进去才算数）。Kit 的壳只认这一页：在别的页上按了
/// 不动。搜索框早就在屏上，焦点命令经输入框自己的句柄发（`chrome::field`）。
#[test]
fn find_puts_the_keyboard_in_the_marketplace_search_box() -> Result<(), String> {
    let mut app = open()?;
    // 别的页：⌘F 不动（Kit 的壳只认市场页）。
    app.wait_for("id:my-skills-search-editor")?;
    app.press_keys(&["mod+f"])?;
    app.press_key("q")?;
    assert_eq!(app.screen().input_text("id:my-skills-search-editor")?, Some(""));
    app.press_keys(&["mod+2"])?;
    wait_until("⌘2 opens the market", || {
        shown(&app, "id:page-container-marketplace")
    })?;
    app.wait_for("id:mk-search-editor")?;
    app.press_keys(&["mod+f"])?;
    app.press_key("q")?;
    wait_until("⌘F puts the keyboard in the market's search box", || {
        Ok(app.screen().input_text("id:mk-search-editor")? == Some("q"))
    })?;
    Ok(())
}

/// 导入弹窗一开，键盘就在来源输入框里：不带选择器打的字落在那儿；Esc 收掉再开，还是落在
/// 那儿。（Kit `desktop_parity::import_modal_keeps_native_edit_shortcuts` 查的是同一件事，借的是
/// ⌘V 贴进去、⌘A ⌘C 复制出来；系统的编辑快捷键无头引擎不模拟，那一步留给真机。）
#[test]
fn the_import_modal_opens_with_the_keyboard_in_the_source_input() -> Result<(), String> {
    let mut app = open()?;
    for (round, letter) in ["x", "y"].into_iter().enumerate() {
        app.press("id:my-skills-import")?;
        app.wait_for("id:import-modal-card")?;
        app.press_key(letter)?;
        wait_until(&format!("the typed key lands in the source input (open {round})"), || {
            Ok(app.screen().input_text("id:import_url-editor")? == Some(letter))
        })?;
        if round == 0 {
            app.press_keys(&["escape"])?;
            app.wait_for_gone("id:import-modal-card", GONE)?;
        }
    }
    Ok(())
}
