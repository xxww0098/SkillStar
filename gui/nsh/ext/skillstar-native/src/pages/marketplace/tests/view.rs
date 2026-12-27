//! 画出来的东西：tab / 排序 / 卡与详情列的几何、空态与骨架、官方发布者表、长板虚拟化、
//! 弹窗、发布者页的主卡与仓库清单。

use std::sync::Arc;

use nsh_core::prelude::*;
use nsh_testing::Headless;

use super::{install, install_publisher, market_open, publisher_open, publisher_open_clocked};
use crate::{
    layout::{PAGE_PAD, SKILL_CARD_H},
    pages::marketplace::{
        MarketplacePage, PublisherPage,
        detail_state::{DetailPhase, SkillDetails},
        fake_bridge::FakeBridge,
        publisher::read_side::PublisherRepoRow,
        read_side::ReadSideState,
        types::{MarketSkill, MarketTabId, PublisherRecord, SnapshotErrorInfo, SnapshotStatusTag},
    },
    test_support::{Steps, WINDOW},
};

fn steps_and_market() -> (Arc<Steps<MarketplacePage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let app = market_open(&steps);
    (steps, app)
}

fn steps_and_publisher() -> (Arc<Steps<PublisherPage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let app = publisher_open(&steps);
    (steps, app)
}

/// 手动时钟的发布者窗口：骨架延时的 `run_for` 只在它上面走。
fn steps_and_publisher_clocked() -> (Arc<Steps<PublisherPage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let app = publisher_open_clocked(&steps);
    (steps, app)
}

fn count(app: &Headless, selector: &str) -> usize {
    app.screen()
        .count(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
}

/// 在不在屏上：布局树里有、且没被隐藏或裁掉（滚出视口的行还在布局树里，别拿
/// `count == 0` 当「没画」）。
fn on_screen(app: &Headless, selector: &str) -> Option<Bounds<Points>> {
    app.screen()
        .layout(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
        .filter(|layout| !layout.hidden && !layout.clipped)
        .map(|layout| layout.bounds)
}

fn bounds(app: &Headless, selector: &str) -> Bounds<Points> {
    on_screen(app, selector).unwrap_or_else(|| panic!("{selector} is not on screen"))
}

/// 弹窗刚挂上的头几帧量出来的不算：等连着两轮一样再量。
fn settled_bounds(app: &Headless, selector: &str) -> Bounds<Points> {
    let mut last: Option<(f32, f32, f32, f32)> = None;
    for _ in 0..12 {
        let next = bounds(app, selector);
        let key = (
            next.origin.x.0,
            next.origin.y.0,
            next.size.width.0,
            next.size.height.0,
        );
        if last == Some(key) {
            return next;
        }
        last = Some(key);
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    bounds(app, selector)
}

/// 看板轨道宽：与 `card_shell` 的算式对齐（Kit 的 cardBoardTrackWidth）。
fn track_width(scroll_width: f32) -> f32 {
    crate::card_shell::card_board_track_width(scroll_width, PAGE_PAD, 0.)
}

/// 装上带一张卡的页面（没有桥：详情停 Loading）。
fn market_with_a_card() -> (Arc<Steps<MarketplacePage>>, Headless) {
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        let skill = MarketSkill {
            name: "a".into(),
            source: Some("src".into()),
            description: "desc".into(),
            git_url: "https://github.com/demo/toolbox".into(),
            ..Default::default()
        };
        *page.state_mut() = ReadSideState {
            loading: false,
            skills: vec![skill.clone()],
            loaded_skills: vec![skill],
            ..Default::default()
        };
        cx.notify();
    });
    (steps, app)
}

/// tab 和排序可点；点卡开详情列（352 宽，头尾收在滚动区里）；关掉、切列表都落状态。
#[test]
fn tabs_sort_skills_and_click_selects() {
    let (steps, mut app) = market_with_a_card();
    app.wait_for("id:mk-tabs").unwrap();
    app.wait_for("id:mk-tab-trending").unwrap();
    app.wait_for("id:mk-count-chip").unwrap();
    app.wait_for("id:mk-card-a").unwrap();

    app.press("id:mk-tab-trending").unwrap();
    app.press("id:mk-sort-updated").unwrap();
    app.press("id:mk-card-a").unwrap();
    steps.until(&mut app, "the card is selected", |page| {
        (page.state().tab == MarketTabId::Trending
            && page.state().sort.as_str() == "updated"
            && page.state().selected.as_ref().map(|s| s.name.as_str()) == Some("a"))
            .then_some(())
    });

    app.wait_for("id:mk-detail-column").unwrap();
    let column = settled_bounds(&app, "id:mk-detail-column");
    assert_eq!(column.size.width.0, 352.0, "the detail column keeps its width");
    let scroll = bounds(&app, "id:mk-detail-scroll");
    let close = bounds(&app, "id:close-market-detail-drawer");
    let install = bounds(&app, "id:mk-detail-install-a");
    assert!(
        close.origin.y.0 + close.size.height.0 <= scroll.origin.y.0 + scroll.size.height.0,
        "the close button sits inside the scroll viewport"
    );
    assert!(install.origin.y.0 >= scroll.origin.y.0);
    app.wait_for("id:mk-detail-source").unwrap();
    app.wait_for("id:mk-detail-description").unwrap();

    app.press("id:close-market-detail-drawer").unwrap();
    app.press("id:mk-view-list").unwrap();
    steps.until(&mut app, "the selection cleared and list mode on", |page| {
        (page.state().selected.is_none() && page.state().view_list).then_some(())
    });
}

/// 数量胶囊用外层容器居中包住文字，避免 `text()` 直接设固定高度时贴顶显示。
#[test]
fn count_chip_centers_its_label_vertically_and_horizontally() {
    let (_steps, mut app) = market_with_a_card();
    app.wait_for("id:mk-count-chip").unwrap();
    app.wait_for("id:mk-count-chip-label").unwrap();

    let chip = settled_bounds(&app, "id:mk-count-chip");
    let label = settled_bounds(&app, "id:mk-count-chip-label");

    assert!(
        (chip.size.height.0 - crate::toolbar::BAR_H).abs() <= 0.6,
        "count chip height should match BAR_H: {chip:?}"
    );
    assert!(
        label.size.height.0 < chip.size.height.0 - 4.0,
        "label should keep its natural line height inside the chip: label={label:?}, chip={chip:?}"
    );

    let chip_cy = chip.origin.y.0 + chip.size.height.0 / 2.0;
    let label_cy = label.origin.y.0 + label.size.height.0 / 2.0;
    assert!(
        (label_cy - chip_cy).abs() <= 1.0,
        "label should be vertically centered inside the chip: label={label:?}, chip={chip:?}"
    );

    let chip_cx = chip.origin.x.0 + chip.size.width.0 / 2.0;
    let label_cx = label.origin.x.0 + label.size.width.0 / 2.0;
    assert!(
        (label_cx - chip_cx).abs() <= 1.0,
        "label should be horizontally centered inside the chip: label={label:?}, chip={chip:?}"
    );
}

/// 骨架、空态、搜索空态和官方表四种板面各画各的。
#[test]
fn skeleton_empty_and_official_states() {
    // 骨架：装载中（未启动装载的页面视作已就绪的骨架）。
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        *page.state_mut() = ReadSideState {
            loading: true,
            ..Default::default()
        };
        install(page, FakeBridge::default());
    
    cx.notify();
    });
    app.wait_for("id:mk-skeletons").unwrap();
    drop(app);

    // 空态 + 同步按钮。
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().loading = false;
        page.state_mut().snapshot_status = SnapshotStatusTag::Miss;
        install(page, FakeBridge::default());
    
    cx.notify();
    });
    app.wait_for("id:mk-empty").unwrap();
    app.wait_for("id:mk-empty-sync").unwrap();
    drop(app);

    // 搜索空态 + 清空按钮。
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().loading = false;
        page.state_mut().query = "zz".into();
        install(page, FakeBridge::default());
    
    cx.notify();
    });
    app.wait_for("id:mk-empty").unwrap();
    app.wait_for("id:mk-empty-clear").unwrap();
    drop(app);

    // 官方发布者表。
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().loading = false;
        page.state_mut().tab = MarketTabId::Official;
        page.state_mut().publishers = vec![PublisherRecord {
            name: "pub".into(),
            ..Default::default()
        }];
        install(page, FakeBridge::default());
    
    cx.notify();
    });
    app.wait_for("id:mk-publishers-count").unwrap();
    app.wait_for("id:pub-card-pub").unwrap();
}

/// 装载骨架六张占位卡：高度 160，宽度跟着滚动轨道算。
#[test]
fn loading_skeleton_matches_card_grid() {
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        *page.state_mut() = ReadSideState {
            loading: true,
            ..Default::default()
        };
        install(page, FakeBridge::default());
    
    cx.notify();
    });
    app.wait_for("id:mk-skel-0-mark").unwrap();
    app.wait_for("id:mk-skel-0-title").unwrap();
    app.wait_for("id:mk-skel-0-line1").unwrap();
    app.wait_for("id:mk-skel-5-line2").unwrap();
    assert_eq!(count(&app, "id:mk-skel-0"), 1);
    assert!(on_screen(&app, "id:mk-skel-6").is_none(), "only six cards");
    let skel = bounds(&app, "id:mk-skel-0");
    assert_eq!(skel.size.height.0, SKILL_CARD_H);
    let scroll = bounds(&app, "id:mk-scroll");
    let expected = track_width(scroll.size.width.0);
    assert!(
        (skel.size.width.0 - expected).abs() <= 1.0,
        "the skeleton card spans the board track: {} vs {}",
        skel.size.width.0,
        expected
    );
}

/// 快照横幅：展开详情、重试成功后错误退场。
#[test]
fn snapshot_banner_detail_toggle_and_retry() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().snapshot_error = Some(SnapshotErrorInfo {
            kind: SnapshotStatusTag::RemoteError,
            scope: "s".into(),
            detail: "boom".into(),
        });
        install(page, bridge.clone());
    
    cx.notify();
    });
    app.wait_for("id:mk-snapshot-banner").unwrap();
    app.wait_for("id:mk-banner-detail-toggle").unwrap();
    app.wait_for("id:mk-banner-retry").unwrap();

    app.press("id:mk-banner-detail-toggle").unwrap();
    app.wait_for("id:mk-banner-detail").unwrap();
    steps.until(&mut app, "the banner detail is open", |page| {
        page.state().snapshot_banner_detail_open.then_some(())
    });

    app.press("id:mk-banner-retry").unwrap();
    steps.until(&mut app, "the banner retired", |page| {
        (page.state().synced_flash
            && !page.state().refreshing
            && page.state().snapshot_error.is_none()
            && !page.state().snapshot_banner_detail_open)
            .then_some(())
    });
}

/// skill-md 弹窗：整卡自己滚、收在窗口 95% × 94% 里；关闭收掉。
#[test]
fn skill_md_overlay_opens_and_closes() {
    let (steps, mut app) = market_with_a_card();
    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-loading").unwrap();
    steps.step(&mut app, move |page, cx| {
        page.detail_mut().phase = DetailPhase::Ready(SkillDetails {
            readme: Some("line1\nline2".into()),
            ..Default::default()
        });
        cx.notify();
    });
    app.wait_for("id:mk-view-skill-md").unwrap();
    app.press("id:mk-view-skill-md").unwrap();

    app.wait_for("id:mk-skill-md-card").unwrap();
    app.wait_for("id:mk-skill-md-body").unwrap();
    let card = settled_bounds(&app, "id:mk-skill-md-card");
    assert_eq!(card.size.width.0, 560.0, "the skill-md card keeps its width");
    assert!(
        card.size.height.0 <= WINDOW.height.0 * 0.78,
        "the card is capped at 78% of the window height (Kit's own cap for this card)"
    );
    steps.until(&mut app, "the overlay is in the page state", |page| {
        page.skill_md().is_some().then_some(())
    });

    app.press("id:mk-skill-md-close").unwrap();
    app.wait_for_gone("id:mk-skill-md-card", std::time::Duration::from_secs(5))
        .unwrap();
    steps.until(&mut app, "the overlay closed", |page| {
        page.skill_md().is_none().then_some(())
    });
}

/// 窄窗口里顶栏折行：页面把量到的高度记进 `bar_height`（壳的通知带和浮层照它让位），
/// 折下去的排序和视图切换还在窗口里。
#[test]
fn the_page_bar_records_its_height_when_it_wraps() {
    // 夹具里页面独占整个窗口（没有侧栏）：窄到 600 顶栏才折行。
    const PAGE_W: f32 = 600.0;
    let (steps, mut app) = steps_and_market();
    app.wait_for("id:mk-refresh").unwrap();
    app.set_viewport(Size::new(Points(PAGE_W), Points(600.0)))
        .unwrap();
    // 窗口改了大小要重画一轮才重排：让页面重画，等到顶栏的宽读回窗口宽。
    steps.step(&mut app, |_page, cx| cx.notify());
    app.wait_until(
        "the bar takes the narrow viewport",
        std::time::Duration::from_secs(5),
        |screen| {
            matches!(screen.layout("id:mk-toolbar"), Ok(Some(bar)) if (bar.bounds.size.width.0 - PAGE_W).abs() <= 0.6)
        },
    )
    .unwrap();
    let bar = settled_bounds(&app, "id:mk-toolbar");
    assert_eq!(
        bar.size.height.0,
        crate::layout::TOOLBAR_H + crate::toolbar::BAR_H + 8.0,
        "the bar wraps onto a second row at {PAGE_W}: {bar:?}"
    );
    let height = bar.size.height.0;
    steps.until(&mut app, "the page recorded the wrapped height", move |page| {
        (page.bar_height == height).then_some(())
    });
    // 折到第二行的是视图切换（它排在最后）；排序段留在第一行（Kit 给它的 `left(2)` 微调照旧）。
    let sort = settled_bounds(&app, "id:mk-sort");
    let switcher = settled_bounds(&app, "id:mk-view-switcher");
    assert!(
        sort.origin.y.0 < bar.origin.y.0 + crate::toolbar::BAR_H
            && sort.origin.y.0 + sort.size.height.0 <= switcher.origin.y.0,
        "the sort segment stays on the first row: {sort:?}, switcher {switcher:?}"
    );
    assert!(
        switcher.origin.y.0 >= bar.origin.y.0 + crate::toolbar::BAR_H
            && switcher.origin.x.0 >= bar.origin.x.0
            && switcher.origin.x.0 + switcher.size.width.0 <= bar.origin.x.0 + PAGE_W
            && switcher.origin.y.0 + switcher.size.height.0 <= bar.origin.y.0 + height,
        "the view switcher wraps to the second row, inside the bar: {switcher:?}, bar {bar:?}"
    );
}

/// 长板只挂视口附近的行；换列表行距 8；官方表行距 16、表头随首行滚走；back-to-top 归顶。
#[test]
fn long_boards_mount_visible_rows_and_reset_on_view_and_tab_changes() {
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        let state = ReadSideState {
            loading: false,
            skills: (0..300)
                .map(|i| MarketSkill {
                    name: format!("s{i}"),
                    ..Default::default()
                })
                .collect(),
            publishers: (0..200)
                .map(|i| PublisherRecord {
                    name: format!("p{i}"),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        *page.state_mut() = state;
        install(page, FakeBridge::default());
    
    cx.notify();
    });
    app.wait_for("id:mk-card-s0").unwrap();
    assert!(
        app.screen().layout("id:mk-card-s250").unwrap().is_none(),
        "rows beyond the viewport are not mounted at all"
    );

    app.wheel("id:mk-scroll", point(Points(0.0), Points(900.0))).unwrap();
    app.wait_for("id:back-to-top").unwrap();
    // 滚轮带惯性：等动画停稳，别让在飞的滚动事件盖过下一步的复位。
    app.catch_up();
    assert!(
        on_screen(&app, "id:mk-card-s0").is_none(),
        "the first row scrolled out of the viewport"
    );

    app.press("id:mk-view-list").unwrap();
    app.catch_up();
    app.wait_for("id:mk-card-s0").unwrap();
    // 切换刚落地的头几帧还在归位：连两轮一样再量行距。
    let first = settled_bounds(&app, "id:mk-card-s0");
    let second = settled_bounds(&app, "id:mk-card-s1");
    assert_eq!(
        (second.origin.y.0 - (first.origin.y.0 + first.size.height.0)),
        8.0,
        "list rows sit 8px apart"
    );
    assert!(on_screen(&app, "id:back-to-top").is_none(), "reset to top");

    app.wheel("id:mk-scroll", point(Points(0.0), Points(900.0))).unwrap();
    app.catch_up();
    app.wait_for("id:mk-card-s6").unwrap();
    assert!(on_screen(&app, "id:mk-card-s0").is_none());

    // 滚轮一路到底：最后一张卡进视口，最前面的滚出去。
    app.wheel("id:mk-scroll", point(Points(0.0), Points(90_000.0))).unwrap();
    app.catch_up();
    app.wait_for("id:mk-card-s299").unwrap();
    // 最后一行可能只露出一部分（被视口裁掉边）：与视口相交即在屏上。
    let last = app
        .screen()
        .layout("id:mk-card-s299")
        .unwrap()
        .filter(|layout| !layout.hidden)
        .map(|layout| layout.bounds)
        .expect("the last card is laid out");
    let board = on_screen(&app, "id:mk-scroll").expect("the board is on screen");
    assert!(
        last.origin.y.0 < board.origin.y.0 + board.size.height.0
            && last.origin.y.0 + last.size.height.0 > board.origin.y.0,
        "the last card sits inside the viewport"
    );
    assert!(on_screen(&app, "id:mk-card-s0").is_none());
    app.press("id:back-to-top").unwrap();
    app.wait_for("id:mk-card-s0").unwrap();

    app.press("id:mk-tab-official").unwrap();
    app.wait_for("id:pub-card-p0").unwrap();
    let header = bounds(&app, "id:mk-publishers-count");
    let p0 = bounds(&app, "id:pub-card-p0");
    let p1 = bounds(&app, "id:pub-card-p1");
    assert!(header.origin.y.0 + header.size.height.0 <= p0.origin.y.0);
    assert_eq!((p1.origin.y.0 - (p0.origin.y.0 + p0.size.height.0)), 16.0);
    assert!(on_screen(&app, "id:pub-card-p150").is_none());

    app.wheel("id:mk-scroll", point(Points(0.0), Points(30_000.0))).unwrap();
    app.catch_up();
    app.wait_for("id:pub-card-p199").unwrap();
    assert!(on_screen(&app, "id:mk-publishers-count").is_none());
    assert!(on_screen(&app, "id:back-to-top").is_some());

    app.press("id:back-to-top").unwrap();
    app.wait_for("id:pub-card-p0").unwrap();
}

/// ⌘F 交下来的焦点落在搜索框上：focus 标志吃一轮渲染，接着的键直接进搜索框。
#[test]
fn focus_search_puts_the_caret_in_the_search_editor() {
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        install(page, FakeBridge::default());
        cx.notify();
    });
    // 壳的 ⌘F 走 host.focus_search()；夹具里等价于置标志并重画一轮。
    steps.step(&mut app, move |page, cx| {
        page.focus_search = true;
        cx.notify();
    });
    // focus 标志吃一轮渲染才把焦点落进编辑器（编辑器一直在屏上，wait_for 等不到
    // 「带了焦点的那一轮」，用 catch_up 把排着的重画跑掉）。
    app.catch_up();
    app.press_keys(&["x"]).unwrap();
    steps.until(&mut app, "the key landed in the focused search editor", |page| {
        (page.state().query == "x").then_some(())
    });
}

/// 发布者页：仓库清单 → 打开仓库 → 选卡出详情列；面包屑逐级退回。
#[test]
fn publisher_opens_a_repo_and_selects_a_skill() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().publisher_name = Some("me".into());
        page.state_mut().repos = vec![PublisherRepoRow {
            repo: "repo".into(),
            source: "src".into(),
            ..Default::default()
        }];
        install_publisher(page, bridge.clone());
    
    cx.notify();
    });
    app.wait_for("id:pd-hero").unwrap();
    app.wait_for("id:pub-repo-row-repo").unwrap();

    app.press("id:pub-repo-row-repo").unwrap();
    steps.until(&mut app, "the repo opened", |page| {
        (page.state().active_repo.as_deref() == Some("src") && page.state().loading_skills)
            .then_some(())
    });

    steps.step(&mut app, move |page, cx| {
        page.state_mut().loading_skills = false;
        page.state_mut().skills = vec![MarketSkill {
            name: "skill".into(),
            description: "d".into(),
            git_url: "https://github.com/owner/repo.git".into(),
            ..Default::default()
        }];
        page.sync_board(cx);
        cx.notify();
    });
    app.wait_for("id:pd-skill-list-row-0").unwrap();
    app.wait_for("id:mk-card-skill").unwrap();
    let hero = bounds(&app, "id:pd-hero");
    let card = bounds(&app, "id:mk-card-skill");
    assert_eq!(
        (card.origin.y.0 - (hero.origin.y.0 + hero.size.height.0)),
        12.0,
        "the first card sits 12px under the hero"
    );

    app.press("id:mk-card-skill").unwrap();
    app.wait_for("id:mk-detail-column").unwrap();
    let hero = bounds(&app, "id:pd-hero");
    let detail = bounds(&app, "id:mk-detail-column");
    assert!(hero.origin.x.0 + hero.size.width.0 <= detail.origin.x.0 + 0.5);
    assert!(detail.origin.y.0 <= hero.origin.y.0 + 0.5);
    app.wait_for("id:mk-detail-name").unwrap();
    app.wait_for("id:mk-detail-git").unwrap();
    app.wait_for("id:mk-detail-meta-source").unwrap();
    app.wait_for("id:mk-detail-source").unwrap();
    app.wait_for("id:mk-detail-install-skill").unwrap();
    steps.until(&mut app, "the skill is selected", |page| {
        (page.state().selected.as_ref().map(|s| s.name.as_str()) == Some("skill")).then_some(())
    });

    app.press("id:pd-crumb-publisher").unwrap();
    app.wait_for("id:pub-repo-row-repo").unwrap();
    assert!(app.screen().layout("id:mk-detail-column").unwrap().is_none());
    app.press("id:pd-crumb-publisher").unwrap();
    app.wait_for("id:pd-none").unwrap();
    steps.until(&mut app, "back to no publisher", |page| {
        (page.state().active_repo.is_none()
            && page.state().publisher_name.is_none()
            && page.state().selected.is_none())
            .then_some(())
    });
}

/// 没选发布者与选了没仓库两种占位；信息卡的两个读数跟着数据走。
#[test]
fn publisher_shows_none_and_empty_states() {
    let (_steps, mut app) = steps_and_publisher();
    app.wait_for("id:pd-none").unwrap();
    drop(app);

    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().publisher_name = Some("me".into());
        install_publisher(page, bridge.clone());
    
    cx.notify();
    });
    app.wait_for("id:pd-empty").unwrap();
    let expected_repos = super::super::market_strings::mtf(
        crate::i18n::Locale::ZhCn,
        "marketplace.repositoriesCount",
        &[("count", "0")],
    );
    let expected_skills = super::super::market_strings::mtf(
        crate::i18n::Locale::ZhCn,
        "marketplace.skillsTotal",
        &[("count", "0")],
    );
    let folder = app
        .screen()
        .accessibility(Some("id:pd-stat-folder"))
        .unwrap()
        .expect("the folder stat is on screen");
    let package = app
        .screen()
        .accessibility(Some("id:pd-stat-package"))
        .unwrap()
        .expect("the package stat is on screen");
    assert_eq!(folder.label.as_deref(), Some(expected_repos.as_str()));
    assert_eq!(package.label.as_deref(), Some(expected_skills.as_str()));
}

/// 发布者装载占位：只给空数据等 300ms 的装载；换层重置计时；数据到位就收。
#[test]
fn publisher_delays_only_empty_loads_and_restarts_delay_for_a_new_scope() {
    let (steps, mut app) = steps_and_publisher_clocked();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().publisher_name = Some("me".into());
        page.state_mut().started = true;
        page.state_mut().loading_repos = true;
        page.sync_skeleton(cx);
        cx.notify();
    });

    app.run_for(std::time::Duration::from_millis(250)).unwrap();
    assert!(on_screen(&app, "id:pd-skeletons").is_none(), "no skeleton yet");
    app.run_for(std::time::Duration::from_millis(120)).unwrap();
    app.wait_for("id:pd-skeletons").unwrap();

    // 换层重置占位计时：不真读域，直接落 open_repo 的状态效果（reload 那步除外）。
    steps.step(&mut app, move |page, cx| {
        page.state_mut().loading_repos = false;
        page.state_mut().open_repo("me/tools");
        page.state_mut().loading_skills = true;
        page.sync_skeleton(cx);
        page.sync_board(cx);
        cx.notify();
    });
    app.run_for(std::time::Duration::from_millis(250)).unwrap();
    assert!(
        on_screen(&app, "id:pd-skeletons").is_none(),
        "the delay restarted for the new scope"
    );
    app.run_for(std::time::Duration::from_millis(120)).unwrap();
    app.wait_for("id:pd-skeletons").unwrap();

    steps.step(&mut app, move |page, cx| {
        page.state_mut().skills = vec![MarketSkill {
            name: "cached".into(),
            ..Default::default()
        }];
        page.sync_board(cx);
        cx.notify();
    });
    app.wait_for_gone("id:pd-skeletons", std::time::Duration::from_secs(5))
        .unwrap();
    app.wait_for("id:mk-card-cached").unwrap();
}

/// 仓库清单长列表虚拟化、卡片宽度跟轨道；搜索非空保持滚动、筛空归顶。
#[test]
fn publisher_repository_grid_renders_visible_rows_and_search_clamps_scroll() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().publisher_name = Some("me".into());
        page.state_mut().repos = (0..240)
            .map(|i| PublisherRepoRow {
                repo: format!("demo-{i}"),
                source: format!("me/demo-{i}"),
                ..Default::default()
            })
            .collect();
        install_publisher(page, bridge.clone());
    
    cx.notify();
    });
    app.wait_for("id:pub-repo-row-demo-0").unwrap();
    let row = settled_bounds(&app, "id:pub-repo-row-demo-0");
    let scroll = bounds(&app, "id:pd-scroll");
    let expected = track_width(scroll.size.width.0);
    assert!((row.size.width.0 - expected).abs() <= 1.0);
    assert!(
        on_screen(&app, "id:pub-repo-row-demo-200").is_none(),
        "rows beyond the viewport are not mounted"
    );
    // 滚轮一路到底：最后一行（240 个仓库、三列 → 第 80 行 demo-237..239）进视口，
    // 最前面的滚出去。最后一行可能只露出一部分（被视口裁掉边）：与视口相交即在屏上。
    app.wheel("id:pd-scroll", point(Points(0.0), Points(90_000.0))).unwrap();
    app.catch_up();
    std::thread::sleep(std::time::Duration::from_millis(120));
    app.catch_up();
    app.wait_for("id:pub-repo-row-demo-239").unwrap();
    let last = app
        .screen()
        .layout("id:pub-repo-row-demo-239")
        .unwrap()
        .filter(|layout| !layout.hidden)
        .map(|layout| layout.bounds)
        .expect("the last repo is laid out");
    let board = on_screen(&app, "id:pd-scroll").expect("the repo scroll is on screen");
    assert!(
        last.origin.y.0 < board.origin.y.0 + board.size.height.0
            && last.origin.y.0 + last.size.height.0 > board.origin.y.0,
        "the last repo sits inside the viewport"
    );
    assert!(on_screen(&app, "id:pub-repo-row-demo-0").is_none());
    app.press("id:back-to-top").unwrap();
    app.wait_for("id:pub-repo-row-demo-0").unwrap();

    // 中段滚一轮（回到 Kit 原钉的状态）：滚着打字不归顶、搜窄归顶。
    app.wheel("id:pd-scroll", point(Points(0.0), Points(1_100.0))).unwrap();
    app.catch_up();
    app.wait_for("id:back-to-top").unwrap();
    assert!(on_screen(&app, "id:pub-repo-row-demo-0").is_none());

    app.type_text("id:pd-search-editor", "demo-").unwrap();
    steps.until(&mut app, "the query filtered", |page| {
        (page.state().query == "demo-").then_some(())
    });
    assert!(on_screen(&app, "id:back-to-top").is_some(), "still scrolled");

    app.type_text("id:pd-search-editor", "200").unwrap();
    steps.until(&mut app, "the query narrowed to one", |page| {
        (page.state().query == "demo-200").then_some(())
    });
    app.wait_for("id:pub-repo-row-demo-200").unwrap();
    assert!(on_screen(&app, "id:back-to-top").is_none(), "clamped to top");
}

/// 仓库里搜索：详情和安装按钮保留；筛空出占位、清空恢复、安装态在。
#[test]
fn repository_search_preserves_detail_and_its_install_action() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            page.state_mut().publisher_name = Some("me".into());
            page.state_mut().active_repo = Some("me/tools".into());
            page.state_mut().skills = ["alpha", "beta"]
                .into_iter()
                .map(|name| MarketSkill {
                    name: name.into(),
                    source: Some("me/tools".into()),
                    ..Default::default()
                })
                .collect();
            install_publisher(page, step_bridge);
            // 卡片画在下钻板面（board 页自己的状态）里：种子落进去后同步一遍。
            page.sync_board(cx);
            cx.notify();
        }
    });

    app.press("id:mk-card-alpha").unwrap();
    app.wait_for("id:mk-detail-column").unwrap();
    app.type_text("id:pd-search-editor", "beta").unwrap();
    steps.until(&mut app, "the query filtered to beta", |page| {
        (page.state().query == "beta").then_some(())
    });
    app.wait_for("id:mk-card-beta").unwrap();
    app.wait_for("id:mk-detail-install-alpha").unwrap();

    app.type_text("id:pd-search-editor", "zzz").unwrap();
    app.wait_for("id:pd-empty").unwrap();
    app.press("id:mk-detail-install-alpha").unwrap();
    let installs = bridge.install_calls.clone();
    let installs2 = installs.clone();
    steps.until(&mut app, "the install landed", move |_| {
        (!installs2.lock().unwrap().is_empty()).then_some(())
    });
    assert_eq!(
        *bridge.install_calls.lock().unwrap(),
        [("me/tools".to_owned(), "alpha".to_owned())]
    );
    steps.until(&mut app, "only alpha is installed", |page| {
        (page.state().skills[0].installed
            && !page.state().skills[1].installed
            && page.state().selected.as_ref().map(|s| s.name.as_str()) == Some("alpha"))
            .then_some(())
    });

    app.press("id:pd-search-clear").unwrap();
    app.wait_for("id:mk-card-alpha").unwrap();
    app.wait_for("id:mk-detail-installed-chip").unwrap();
    app.press("id:mk-card-alpha").unwrap();
    steps.until(&mut app, "the selection toggled off", |page| {
        page.state().selected.is_none().then_some(())
    });
    app.press("id:pd-back-btn").unwrap();
    steps.until(&mut app, "back at the publisher level", |page| {
        page.state().active_repo.is_none().then_some(())
    });
}

/// 仓库里搜索长列表：非空保持滚动、筛空出占位并归顶。
#[test]
fn publisher_skill_search_keeps_scroll_until_results_are_empty() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().publisher_name = Some("me".into());
        page.state_mut().active_repo = Some("me/tools".into());
        page.state_mut().skills = (0..240)
            .map(|i| MarketSkill {
                name: format!("item-{i}"),
                ..Default::default()
            })
            .collect();
        install_publisher(page, bridge.clone());
        page.sync_board(cx);
        cx.notify();
    });
    app.wait_for("id:mk-card-item-0").unwrap();
    app.wheel("id:pd-scroll", point(Points(0.0), Points(1_100.0))).unwrap();
    app.catch_up();
    app.wait_for("id:back-to-top").unwrap();

    app.type_text("id:pd-search-editor", "item").unwrap();
    steps.until(&mut app, "the query filtered", |page| {
        (page.state().query == "item").then_some(())
    });
    assert!(on_screen(&app, "id:back-to-top").is_some(), "still scrolled");

    app.type_text("id:pd-search-editor", "-missing").unwrap();
    app.wait_for("id:pd-empty").unwrap();
    assert!(on_screen(&app, "id:back-to-top").is_none(), "clamped to top");
}

/// 详情就绪后：元信息卡按 Kit 的顺序排（meta 行 → git 行收在卡内 → audits 在卡下方），
/// 三个远程读数上屏；行的值贴行右端（Kit 的 justify_between），全文靠提示条。
#[test]
fn detail_metadata_orders_git_between_meta_and_audits() {
    use crate::pages::marketplace::detail_state::SecurityAudit;
    let (steps, mut app) = market_with_a_card();
    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-loading").unwrap();
    steps.step(&mut app, move |page, cx| {
        page.detail_mut().phase = DetailPhase::Ready(SkillDetails {
            weekly_installs: Some("1.2k".into()),
            github_stars: Some(42.0),
            first_seen: Some("2025-01-01".into()),
            security_audits: vec![SecurityAudit {
                name: "audit".into(),
                result: "pass".into(),
            }],
            ..Default::default()
        });
        cx.notify();
    });
    app.wait_for("id:mk-detail-metadata").unwrap();
    app.wait_for("id:mk-detail-audits").unwrap();
    app.wait_for("id:mk-detail-meta-weekly").unwrap();
    app.wait_for("id:mk-detail-meta-stars").unwrap();
    app.wait_for("id:mk-detail-meta-seen").unwrap();

    let metadata = bounds(&app, "id:mk-detail-metadata");
    let git = bounds(&app, "id:mk-detail-git");
    let audits = bounds(&app, "id:mk-detail-audits");
    assert!(
        metadata.origin.y.0 <= git.origin.y.0
            && git.origin.y.0 + git.size.height.0 <= metadata.origin.y.0 + metadata.size.height.0,
        "the git row stays inside the metadata well: {git:?} in {metadata:?}"
    );
    assert!(
        git.origin.y.0 + git.size.height.0 <= audits.origin.y.0,
        "audits come after the metadata well: git {git:?}, audits {audits:?}"
    );
    // 值贴行右端：本周安装那一行的值与卡内容右缘对齐（卡 p(12) + 边框 1）。
    let weekly = bounds(&app, "id:mk-detail-meta-weekly");
    let expected_right = metadata.origin.x.0 + metadata.size.width.0 - 12.0;
    assert!(
        (weekly.origin.x.0 + weekly.size.width.0 - expected_right).abs() <= 1.5,
        "the value hugs the row's right edge: {weekly:?} vs right {expected_right}"
    );
}

/// 发布者的装载骨架也是六张占位卡：标题/行占位在、只六张、卡宽跟轨道；
/// 等数据时主卡的两个读数是「—」。
#[test]
fn publisher_loading_skeleton_matches_card_grid() {
    let (steps, mut app) = steps_and_publisher_clocked();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().publisher_name = Some("me".into());
        page.state_mut().started = true;
        page.state_mut().loading_repos = true;
        page.sync_skeleton(cx);
        cx.notify();
    });
    app.run_for(std::time::Duration::from_millis(300)).unwrap();
    app.wait_for("id:pd-skeletons").unwrap();
    app.wait_for("id:pd-skel-0-title").unwrap();
    app.wait_for("id:pd-skel-0-line").unwrap();
    app.wait_for("id:pd-skel-5-line").unwrap();
    assert!(on_screen(&app, "id:pd-skel-6").is_none(), "only six cards");
    let skel = bounds(&app, "id:pd-skel-0");
    let scroll = bounds(&app, "id:pd-scroll");
    let expected = track_width(scroll.size.width.0);
    assert!(
        (skel.size.width.0 - expected).abs() <= 1.0,
        "the skeleton card spans the board track: {} vs {}",
        skel.size.width.0,
        expected
    );
    let dash = "—";
    let folder = app
        .screen()
        .accessibility(Some("id:pd-stat-folder"))
        .unwrap()
        .expect("the folder stat is on screen");
    assert!(
        folder.label.as_deref().is_some_and(|label| label.contains(dash)),
        "waiting counts read as a dash: {:?}",
        folder.label
    );
}

/// 快照横幅与直连横幅的几何（Kit 754×540 壳窗口里钉的同几条）：横幅贴面板左上
/// （边框 1 + PAGE_PAD / SKILL_SCROLL_PT），刷新中不画快照状态条，直连横幅整块
/// 53 高、动作按钮在横幅下方、右缘对齐横幅内缘，重试按钮收在横幅里。
#[test]
fn market_banner_geometry_follows_the_pane() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    let input = "npx skills add northwind-lab/toolbox --skill workflow-guide";
    steps.step(&mut app, move |page, cx| {
        page.state_mut().started = true;
        // 先输入（会清横幅），再挂错误与刷新态：Kit 的用例同序。
        page.state_mut().on_search_input(input);
        page.state_mut().refreshing = true;
        page.state_mut().snapshot_error = Some(SnapshotErrorInfo {
            kind: SnapshotStatusTag::RemoteError,
            scope: "leaderboard".into(),
            detail: "long remote error ".repeat(40),
        });
        install(page, bridge.clone());
        cx.notify();
    });
    app.wait_for("id:mk-snapshot-banner").unwrap();

    assert!(
        app.screen()
            .layout("id:mk-snapshot-status")
            .unwrap()
            .is_none(),
        "the refreshing status text stays out of the toolbar"
    );
    let pane = bounds(&app, "id:market-content");
    let snap = bounds(&app, "id:mk-snapshot-banner");
    assert!(
        (snap.origin.x.0 - (pane.origin.x.0 + crate::layout::PAGE_PAD + 1.0)).abs() <= 0.6
            && (snap.origin.y.0 - (pane.origin.y.0 + crate::layout::SKILL_SCROLL_PT + 1.0)).abs()
                <= 0.6,
        "the banner sits at the pane's top-left with the page padding: {snap:?} in {pane:?}"
    );
    assert!(
        snap.size.height.0 <= 44.0,
        "the banner stays one headline tall until expanded: {snap:?}"
    );
    let action = bounds(&app, "id:mk-direct-source-import");
    let direct = bounds(&app, "id:mk-direct-source-banner");
    assert_eq!(direct.size.height.0, 53.0, "the direct banner is 53 tall");
    assert!(
        action.origin.y.0 > snap.origin.y.0 + snap.size.height.0,
        "the direct action sits under the snapshot banner"
    );
    assert!(
        (action.origin.x.0 + action.size.width.0 - (snap.origin.x.0 + snap.size.width.0 - 15.0))
            .abs()
            <= 0.6,
        "the action aligns with the banner's inner right edge"
    );
    let retry = bounds(&app, "id:mk-banner-retry");
    assert!(
        retry.origin.x.0 + retry.size.width.0 < snap.origin.x.0 + snap.size.width.0,
        "the retry button stays inside the banner"
    );
}

/// 横幅的错误详情长了在块里滚（Kit 的块是 `overflow_y_scroll`）：块封顶 122、
/// 文本超出块高，滚到底后文本顶部推出块外。
#[test]
fn the_banner_detail_scrolls_when_long() {
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().snapshot_error = Some(SnapshotErrorInfo {
            kind: SnapshotStatusTag::RemoteError,
            scope: "s".into(),
            detail: "long remote error ".repeat(200),
        });
        install(page, FakeBridge::default());
        cx.notify();
    });
    app.wait_for("id:mk-banner-detail-toggle").unwrap();
    app.press("id:mk-banner-detail-toggle").unwrap();
    app.wait_for("id:mk-banner-detail").unwrap();

    let block = bounds(&app, "id:mk-banner-detail");
    assert!(
        block.size.height.0 <= 122.5,
        "the detail block keeps its 122 cap: {block:?}"
    );
    // 文本被块裁着（clipped），`bounds()` 会把它滤掉：直接取布局。
    let text = app
        .screen()
        .layout("id:mk-banner-detail-text")
        .unwrap()
        .expect("the detail text is laid out")
        .bounds;
    assert!(
        text.size.height.0 > block.size.height.0,
        "the long text overflows the block: text {text:?}, block {block:?}"
    );
    app.wheel("id:mk-banner-detail", point(Points(0.0), Points(10_000.0)))
        .unwrap();
    app.catch_up();
    let scrolled = app
        .screen()
        .layout("id:mk-banner-detail-text")
        .unwrap()
        .expect("the detail text is laid out")
        .bounds;
    assert!(
        scrolled.origin.y.0 < block.origin.y.0,
        "the text scrolled up out of the block: {scrolled:?} vs {block:?}"
    );
}

/// skill.md 阅读器长了在卡里滚（Kit 的卡整卡 `overflow_y_scroll`）：打开一份长文档，
/// 滚到底后结尾标记进视口。
#[test]
fn the_reader_scrolls_inside_its_card() {
    let (steps, mut app) = market_with_a_card();
    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-loading").unwrap();
    steps.step(&mut app, move |page, cx| {
        page.detail_mut().phase = DetailPhase::Ready(SkillDetails {
            readme: Some("## Section\n\nBody\n\n".repeat(60) + "tail-marker-xyz"),
            ..Default::default()
        });
        cx.notify();
    });
    app.wait_for("id:mk-view-skill-md").unwrap();
    app.press("id:mk-view-skill-md").unwrap();
    app.wait_for("id:mk-skill-md-card").unwrap();

    app.wheel("id:mk-skill-md-card", point(Points(0.0), Points(60_000.0)))
        .unwrap();
    app.catch_up();
    let tail = app
        .screen()
        .layout("text:tail-marker-xyz")
        .unwrap()
        .expect("the tail marker is laid out");
    let card = bounds(&app, "id:mk-skill-md-card");
    assert!(
        !tail.hidden && !tail.clipped,
        "the tail marker is on screen after scrolling to the end: {tail:?}"
    );
    assert!(
        tail.bounds.origin.y.0 >= card.origin.y.0
            && tail.bounds.origin.y.0 + tail.bounds.size.height.0
                <= card.origin.y.0 + card.size.height.0,
        "the tail sits inside the card: {tail:?} card {card:?}"
    );
}




