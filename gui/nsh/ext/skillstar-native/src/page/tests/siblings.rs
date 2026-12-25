//! 会来去的兄弟与 nsh 的对位规则：它怎么让后面的输入框 / 滚动区被重建，页面模型里的
//! 几种写法怎么挡住（手册 §2.2 第 4 条）。把 nsh 的行为钉在这里：nsh 改了对位规则的话
//! 这里先红，手册跟着改。

use super::*;

/// 夹具：输入行前面有一个会来去的 `view()` 兄弟，四种搭法各一个根。横幅跟着打字出现——
/// 第一个字落进去就置位，模拟校验提示、检测结果这一类。
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum SiblingLayout {
    /// 横幅和输入行是同一个父视图的直接兄弟（会出事的写法）。
    #[default]
    Plain,
    /// 横幅并进它前面那个常驻的格子：格子只有一个，横幅接在格子末尾。
    InCell,
    /// 横幅自己是一个区域（`cx.view`），不参与兄弟对位。
    Region,
    /// 输入行钉了键。
    Keyed,
}

#[derive(Default)]
struct SiblingPage {
    layout: SiblingLayout,
    banner: bool,
    query: String,
}

#[component]
fn PlainSiblings() -> impl IntoElement {
    sibling_root(SiblingLayout::Plain)
}

#[component]
fn CellSiblings() -> impl IntoElement {
    sibling_root(SiblingLayout::InCell)
}

#[component]
fn RegionSiblings() -> impl IntoElement {
    sibling_root(SiblingLayout::Region)
}

#[component]
fn KeyedSiblings() -> impl IntoElement {
    sibling_root(SiblingLayout::Keyed)
}

fn sibling_root(layout: SiblingLayout) -> impl IntoElement {
    let page = Cx::live(SiblingPage {
        layout,
        ..Default::default()
    });
    test_support::window(move || page.view(sibling_body))
}

fn sibling_banner() -> View {
    view().test_id("banner").child(text("banner"))
}

fn sibling_editor(cx: &Cx<SiblingPage>) -> View {
    view().test_id("input-row").child(
        input()
            .test_id("sib-editor")
            .value(cx.read(|page| page.query.clone()))
            .on_change(cx.listener(|page, cx, text: &str| {
                page.query = text.to_owned();
                page.banner = !text.is_empty();
                cx.notify();
            })),
    )
}

fn sibling_column() -> View {
    view().flex().flex_col().gap(px(12.))
}

fn sibling_body(page: &SiblingPage, cx: &Cx<SiblingPage>) -> AnyElement {
    let banner = page.banner;
    let editor = sibling_editor(cx);
    let title = || view().test_id("title").child(text("title"));
    match page.layout {
        SiblingLayout::Plain => {
            let mut body = sibling_column().child(title());
            if banner {
                body = body.child(sibling_banner());
            }
            body.child(editor).into_element()
        }
        SiblingLayout::InCell => {
            let mut cell = view().flex().flex_col().child(title());
            if banner {
                cell = cell.child(sibling_banner().mt(px(12.)));
            }
            sibling_column().child(cell).child(editor).into_element()
        }
        SiblingLayout::Region => sibling_column()
            .child(title())
            .child(cx.view(|page, _cx| page.banner.then(sibling_banner)))
            .child(editor)
            .into_element(),
        SiblingLayout::Keyed => {
            let mut body = sibling_column().child(title());
            if banner {
                body = body.child(sibling_banner());
            }
            body.child(editor.key("input-row")).into_element()
        }
    }
}

/// 会来去的 `view()` 兄弟排在输入行前面：直接做兄弟时，它一出现输入框就被配到别的节点上
/// ——节点号变了、焦点没了，后面走焦点的按键落空。这是 nsh 的对位规则，页面模型不替你挡。
/// 三种写法挡得住，版面和直接做兄弟时一样（横幅没出、出了，输入行各在同一个位置）：并进
/// 前面那一块自己的格子里、自己做一个区域、给输入行钉键。注意「格子」指前面那一块本来
/// 就在的格子：单起一个空格子会占掉一份间距。
#[test]
fn a_sibling_that_comes_and_goes_remakes_what_follows_unless_it_stays_out_of_the_pairing(
) -> Result<(), String> {
    // 会出事的写法：把 nsh 的行为钉住。nsh 改了对位规则的话这里先红，手册 §2.2 第 4 条跟着改。
    let mut app = desktop(nsh_engine::Root::of::<PlainSiblings>());
    app.wait_for("id:sib-editor")?;
    let before = node_id(&app, "id:sib-editor")?;
    let top = y(&app, "id:input-row");
    app.type_text("id:sib-editor", "a")?;
    app.wait_for("id:banner")?;
    assert_ne!(
        node_id(&app, "id:sib-editor")?,
        before,
        "a plain sibling that comes remakes the input after it"
    );
    app.press_keys(&["b"])?;
    assert_eq!(
        app.screen()
            .input_text("id:sib-editor")
            .map_err(|error| error.to_string())?,
        Some("a"),
        "the remade input has no focus: a key that goes by the focus lands nowhere"
    );
    let shown = y(&app, "id:input-row");

    macro_rules! kept {
        ($root:ident) => {{
            let mut app = desktop(nsh_engine::Root::of::<$root>());
            app.wait_for("id:sib-editor")?;
            let before = node_id(&app, "id:sib-editor")?;
            assert_eq!(
                y(&app, "id:input-row"),
                top,
                "{}: with no banner to show, the empty cell / region takes no room",
                stringify!($root)
            );
            app.type_text("id:sib-editor", "a")?;
            app.wait_for("id:banner")?;
            assert_eq!(
                node_id(&app, "id:sib-editor")?,
                before,
                "{}: the banner does not remake the input",
                stringify!($root)
            );
            assert_eq!(
                y(&app, "id:input-row"),
                shown,
                "{}: with the banner showing, the input sits where plain siblings put it",
                stringify!($root)
            );
            app.press_keys(&["b"])?;
            assert_eq!(
                app.screen()
                    .input_text("id:sib-editor")
                    .map_err(|error| error.to_string())?,
                Some("ab"),
                "{}: the input keeps the focus",
                stringify!($root)
            );
        }};
    }
    kept!(CellSiblings);
    kept!(RegionSiblings);
    kept!(KeyedSiblings);
    Ok(())
}

#[derive(Default)]
struct ScrollPage {
    banner: bool,
}

#[component]
fn ScrollPastPlain() -> impl IntoElement {
    let page = Cx::live(ScrollPage::default());
    test_support::window(move || page.view(|page, cx| scroll_body(page, cx, SiblingLayout::Plain)))
}

#[component]
fn ScrollPastRegion() -> impl IntoElement {
    let page = Cx::live(ScrollPage::default());
    test_support::window(move || page.view(|page, cx| scroll_body(page, cx, SiblingLayout::Region)))
}

/// 一列：按钮、（横幅）、滚动区、底栏。按钮一按横幅出现。
fn scroll_body(page: &ScrollPage, cx: &Cx<ScrollPage>, layout: SiblingLayout) -> AnyElement {
    let banner = page.banner;
    let toggle = view()
        .test_id("sib-toggle")
        .child(text("toggle"))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.banner = true;
            cx.notify();
        }));
    let scroll = crate::chrome::scroller().test_id("sib-scroll").h(px(120.)).child(text("rows"));
    let mut body = view().flex().flex_col().gap(px(12.)).child(toggle);
    body = match layout {
        SiblingLayout::Plain if banner => body.child(sibling_banner()),
        SiblingLayout::Plain => body,
        _ => body.child(cx.view(|page, _cx| page.banner.then(sibling_banner))),
    };
    body.child(scroll).child(view().test_id("sib-footer").child(text("footer"))).into_element()
}

/// 种类不同也挡不住：横幅是普通视图、滚动区不是，照理认不走它——可对位是「往后找第一个
/// 同类」，横幅认走的是排在滚动区**后面**的底栏，游标越过滚动区，滚动区找不到自己的旧节点，
/// 照样整块重来（滚回顶上）。所以别按「种类不同」放过：会来去的一律不参与对位。
#[test]
fn a_coming_sibling_remakes_even_a_scroll_of_another_kind_when_a_view_follows_it() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<ScrollPastPlain>());
    app.wait_for("id:sib-scroll")?;
    let before = node_id(&app, "id:sib-scroll")?;
    app.press("id:sib-toggle")?;
    app.wait_for("id:banner")?;
    assert_ne!(
        node_id(&app, "id:sib-scroll")?,
        before,
        "the banner took the footer's node and the cursor passed the scroll"
    );

    let mut app = desktop(nsh_engine::Root::of::<ScrollPastRegion>());
    app.wait_for("id:sib-scroll")?;
    let before = node_id(&app, "id:sib-scroll")?;
    let footer = node_id(&app, "id:sib-footer")?;
    app.press("id:sib-toggle")?;
    app.wait_for("id:banner")?;
    assert_eq!(node_id(&app, "id:sib-scroll")?, before, "a region's banner leaves the scroll alone");
    assert_eq!(node_id(&app, "id:sib-footer")?, footer, "and the footer");
    Ok(())
}
