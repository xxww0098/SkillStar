//! 量出来的几何：卡片等宽、骨架的注册表尺寸、长列表的滚动与检索、速览窗带出来的卡的落位。
//! （对账基线：Kit 的 account_display_parity 的几何类用例 / accounts_empty_state 的
//! 居中 / virtualized 滚动 / revealed_account 的落位。
//! Kit 的三条 tooltip 用例在 nsh 由 [`crate::chrome`] 的 `tip_max_width` 域用例钉
//! 宽度上限（320 / 340→308），气泡本体无头引擎不渲染悬停路径，见报告的「没验证的」。）

use nsh_core::geometry::{Points, point, Size};
use nsh_testing::Headless;

use super::super::filter::AccountViewMode;
use super::super::types::{AccountView, CredentialKind, UsageSnapshot, UsageUnit, UsageWindow};
use crate::test_support::geom::{Rect, label, near, rect, settled_rect, visible};

use super::{fixture, GONE};

/// 网格卡片等宽（Kit 的 grid 卡片同宽的口径）。
#[test]
fn grid_cards_keep_a_common_width() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.wait_for("id:acct-card-a")?;
    let a = rect(&app, "id:acct-card-a");
    let b = rect(&app, "id:acct-card-b");
    assert!(near(a.w, b.w), "cards drifted apart: {a:?} vs {b:?}");
    Ok(())
}

/// 骨架块的注册表尺寸（Kit 的 `content.rs` 骨架）：卡宽 SKILL_CARD_W=336（紧凑视图
/// 不是网格，用技能卡宽），标题块 0.56 卡宽、额度条 0.86 / 0.68 卡宽、动作块 58。
#[test]
fn skeleton_blocks_use_the_registry_sizes() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::page();
    app.wait_for("id:acct-skel-0-title")?;
    let card_w = 336.0;
    let title = rect(&app, "id:acct-skel-0-title");
    let badge = rect(&app, "id:acct-skel-0-badge");
    let act = rect(&app, "id:acct-skel-0-act");
    let q1 = rect(&app, "id:acct-skel-0-q1");
    let q2 = rect(&app, "id:acct-skel-0-q2");
    assert!(near(title.w, card_w * 0.56), "{title:?}");
    assert!(near(badge.w, 46.0), "{badge:?}");
    assert!(near(act.w, 58.0), "{act:?}");
    assert!(near(q1.w, card_w * 0.86), "{q1:?}");
    assert!(near(q2.w, card_w * 0.68), "{q2:?}");
    // 三张卡等宽。
    let c0 = rect(&app, "id:acct-skel-0");
    let c2 = rect(&app, "id:acct-skel-2");
    assert!(near(c0.w, c2.w), "{c0:?} vs {c2:?}");
    Ok(())
}

/// 空态与 no-match 组都水平居中（Kit 的 empty_state_fills / no_match_state_fills 的
/// 居中断言）。
#[test]
fn empty_and_no_match_groups_center() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    let mut none = super::super::fake_bridge::base_state();
    none.accounts.clear();
    fixture::seed_state(&steps, &mut app, none)?;
    let group = rect(&app, "id:acct-empty");
    let page = rect(&app, "id:acct-page");
    let centered = (group.x - page.x) - (page.right() - group.right());
    assert!(centered.abs() <= 2.0, "the empty group drifts: {group:?} in {page:?}");

    fixture::seed_state(&steps, &mut app, fixture::rich_state())?;
    fixture::search(&mut app, "zzz")?;
    app.wait_for("id:acct-no-match")?;
    let group = rect(&app, "id:acct-no-match");
    let centered = (group.x - page.x) - (page.right() - group.right());
    assert!(centered.abs() <= 2.0, "the no-match group drifts: {group:?} in {page:?}");
    Ok(())
}

/// 长列表：compact 视图 60 行滚到底、检索跨布局过滤（Kit 的
/// virtualized_rows_scroll_reveal_and_filter_across_layouts 的滚动与检索部分）。
#[test]
fn long_lists_scroll_and_search_across_layouts() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state.accounts = (0..60)
            .map(|n| AccountView {
                id: format!("row{n}"),
                agent: "codex".to_string(),
                display_name: format!("Account row{n}"),
                ..Default::default()
            })
            .collect();
    });
    fixture::switch_view(&mut app, "compact")?;
    app.wait_for("id:acct-compact-row-59")?;
    // 滚到底：最后一行进入视口。
    app.wheel("id:acct-scroll", point(Points(0.0), Points(40_000.0)))?;
    assert!(visible(&app, "id:acct-compact-row-59"), "the end of the list is reachable");
    // 检索跨布局过滤：命中 row5 与 row50..row59 共 11 行，行序号按过滤后重排。
    fixture::search(&mut app, "row5")?;
    app.wait_for_gone("id:acct-compact-row-49", GONE)?;
    app.wait_for("id:acct-compact-row-10")?;
    Ok(())
}

/// 一张普通的卡（名册里第 `n` 张的样子，没有用量快照）。
fn numbered(id: &str) -> AccountView {
    AccountView {
        id: id.to_string(),
        agent: "codex".to_string(),
        display_name: format!("user-{id}@example.org"),
        ..Default::default()
    }
}

/// 等一张卡落进视口：`top` 要它贴着视口顶（Kit 把带出来的卡所在的行滚到顶），不要求的话
/// 整张卡在视口里就行（末行够不着顶，停在底上）。落位是布局之后、下一次提交的事，给它
/// 时间，最多 [`GONE`]；回来时量它的框。
fn landed(app: &mut Headless, card: &str, viewport: &str, top: bool) -> Result<Rect, String> {
    let deadline = std::time::Instant::now() + GONE;
    loop {
        let frame = rect(app, card);
        let port = rect(app, viewport);
        let inside = frame.y >= port.y - 0.6 && frame.bottom() <= port.bottom() + 0.6;
        if inside && (!top || near(frame.y, port.y)) {
            return Ok(frame);
        }
        if std::time::Instant::now() >= deadline {
            return Err(format!("{card} never landed in {viewport}: {frame:?} vs {port:?}"));
        }
        app.wait(std::time::Duration::from_millis(16))?;
    }
}

/// 速览窗「需关注」带出来的那张卡落到视口里（Kit 的
/// revealed_account_lands_fully_inside_the_viewport_and_the_landing_settles）：请求赶在头一帧
/// 之前就在状态里；末行够不着顶就停在底上，整张卡都在视口里；落定以后滚回顶部，别的卡
/// 长高了也不被拉回去；再带出中间一张，它落在视口顶上；同一张连着带两次都落；查无此号
/// 的请求当场作废、不动滚动位置。三种视图都过一遍。
#[test]
fn revealed_accounts_land_inside_the_viewport_and_the_landing_settles() -> Result<(), String> {
    for mode in ["grid", "list", "compact"] {
        let (steps, mut app, _bridge) = super::page();
        let viewport = match mode {
            "list" => "id:acct-scroll",
            "grid" => "id:acct-grid-view",
            _ => "id:acct-compact-view",
        };
        let mut state = super::super::fake_bridge::base_state();
        state.view_mode = match mode {
            "list" => AccountViewMode::List,
            "grid" => AccountViewMode::Grid,
            _ => AccountViewMode::Compact,
        };
        // 四十张（三种视图都滚得动），最后一张带重授权条、比别的卡高：行区要画完才向它看齐。
        state.accounts = (0..40).map(|n| numbered(&format!("a{n:02}"))).collect();
        state.accounts[39].requires_reauth = true;
        state.reveal_account_id = Some("a39".to_string());
        fixture::seed_state(&steps, &mut app, state)?;
        landed(&mut app, "id:acct-card-a39", viewport, false)?;

        // 落定以后滚回顶部。
        app.wheel(viewport, point(Points(0.0), Points(-40_000.0)))?;
        landed(&mut app, "id:acct-card-a00", viewport, true)?;
        // 之后别的卡长高了，列表也不能被拉回上次定位的账号。
        let before = rect(&app, "id:acct-card-a00");
        steps.step(&mut app, |page, cx| {
            page.state.accounts[0].requires_reauth = true;
            page.state.accounts[0].usage = Some(UsageSnapshot {
                windows: (0..4)
                    .map(|i| UsageWindow {
                        key: format!("w{i}"),
                        label: format!("Model {i}"),
                        remaining_percent: 50.0,
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            });
            cx.notify();
        });
        // 等它长出来（至多半秒：有的视图里这一行本来就不长高）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while rect(&app, "id:acct-card-a00") == before && std::time::Instant::now() < deadline {
            app.wait(std::time::Duration::from_millis(16))?;
        }
        assert!(
            near(rect(&app, "id:acct-card-a00").y, rect(&app, viewport).y),
            "{mode}: the list was pulled back to the revealed card"
        );
        assert!(!visible(&app, "id:acct-card-a39"), "{mode}: the revealed card is still on screen");

        // 再带出中间一张：它落在视口顶上。
        steps.step(&mut app, |page, cx| {
            page.state.select_agent("codex", Some("a15"));
            cx.notify();
        });
        landed(&mut app, "id:acct-card-a15", viewport, true)?;
        assert_eq!(
            super::read(&steps, &mut app, |page| page.state.reveal_account_id.clone()),
            None,
            "{mode}: the request stays after landing"
        );

        // 同一张再带一次也落：上一次的监听摘掉以后，重新挂上才算新的。
        app.wheel(viewport, point(Points(0.0), Points(-40_000.0)))?;
        landed(&mut app, "id:acct-card-a00", viewport, true)?;
        steps.step(&mut app, |page, cx| {
            page.state.select_agent("codex", Some("a15"));
            cx.notify();
        });
        landed(&mut app, "id:acct-card-a15", viewport, true)?;

        // 查无此号的请求当场作废：不动滚动位置，也不留到以后。
        app.wheel(viewport, point(Points(0.0), Points(-40_000.0)))?;
        landed(&mut app, "id:acct-card-a00", viewport, true)?;
        steps.step(&mut app, |page, cx| {
            page.state.select_agent("codex", Some("nope"));
            cx.notify();
        });
        app.wait(std::time::Duration::from_millis(64))?;
        assert_eq!(
            super::read(&steps, &mut app, |page| page.state.reveal_account_id.clone()),
            None,
            "{mode}: a request for an account that is not there lingers"
        );
        assert!(
            near(rect(&app, "id:acct-card-a00").y, rect(&app, viewport).y),
            "{mode}: a stale request scrolled the list"
        );
    }
    Ok(())
}

/// 速览窗标题上的「需关注」胶囊（页面内挂载的面板）：点了收面板、回到那张卡，卡落进视口
/// （它在名册末位，够不着顶，贴着底）。带出落位请求的产品路径只有这一条
/// （`select_agent(agent, Some(id))`）。
#[test]
fn the_quota_popover_alerts_capsule_lands_its_account_on_the_page() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    let mut state = super::super::fake_bridge::base_state();
    state.view_mode = AccountViewMode::List;
    state.accounts = (0..20).map(|n| numbered(&format!("row{n}"))).collect();
    // 出错的账号在名册最前（速览窗按名册取主账号），建得最早：页面上默认排序排在最后。
    for (index, row) in state.accounts.iter_mut().enumerate() {
        row.created_at = 20 - index as i64;
    }
    state.accounts[0].created_at = 0;
    state.accounts[0].usage = Some(fixture::error_usage_with_action());
    fixture::seed_state(&steps, &mut app, state)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-alerts")?;
    // 点之前这张卡在视口底下（第 20 行）；落位以后贴着视口的底。
    assert!(!visible(&app, "id:acct-card-row0"), "the account is on screen before the jump");
    app.press("id:quota-popover-alerts")?;
    app.wait_for_gone("id:quota-popover-panel", GONE)?;
    let card = landed(&mut app, "id:acct-card-row0", "id:acct-scroll", false)?;
    assert!(
        near(card.bottom(), rect(&app, "id:acct-scroll").bottom()),
        "the list did not scroll to the account: {card:?}"
    );
    Ok(())
}

/// 列表表头 36 高、选择栏不低于 40 高（Kit 的 list 头与选择栏的注册表尺寸）。
#[test]
fn list_header_and_selection_bar_use_the_registry_sizes() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    fixture::switch_view(&mut app, "list")?;
    app.wait_for("id:acct-list-header")?;
    let header = rect(&app, "id:acct-list-header");
    assert!(near(header.h, 36.0), "the header is not 36 tall: {header:?}");
    // 勾两行：选择栏带着已选数回来，min_h 40。
    app.press("id:acct-select-a")?;
    app.press("id:acct-select-b")?;
    app.wait_for("id:acct-selection-bar")?;
    let bar = rect(&app, "id:acct-selection-bar");
    assert!(bar.h + 0.5 >= 40.0, "the selection bar is under 40 tall: {bar:?}");
    Ok(())
}

/// 空态的形状：users 图标 28、按钮 30 高带子 id，没选 agent 就没有按钮
/// （Kit 的 empty_state_details_and_add_button）。
#[test]
fn empty_state_details_and_add_button_use_the_registry_sizes() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    let mut none = super::super::fake_bridge::base_state();
    none.accounts.clear();
    fixture::seed_state(&steps, &mut app, none.clone())?;
    app.wait_for("id:acct-empty")?;
    app.wait_for("id:acct-empty-icon-codex")?;
    app.wait_for("id:acct-add-codex")?;
    app.wait_for("id:acct-add-codex-label")?;
    let add = rect(&app, "id:acct-add-codex");
    assert!(near(add.h, 30.0), "the add button is not 30 tall: {add:?}");
    // 没选 agent：只剩引导组，按钮不画。seed_state 会把 None 兜回 codex，这里直接动页面。
    steps.step(&mut app, |page, cx| {
        page.state.selected = None;
        page.sync_quota(cx);
    });
    app.wait_for("id:acct-empty")?;
    assert!(
        app.screen().layout("id:acct-add-codex")?.is_none(),
        "the add button should not render without an agent"
    );
    Ok(())
}

/// 五个同供应商的账号（a–e）。
fn five() -> Vec<AccountView> {
    ["a", "b", "c", "d", "e"]
        .into_iter()
        .map(|id| AccountView {
            id: id.into(),
            agent: "codex".into(),
            display_name: format!("{id}@example.org"),
            ..Default::default()
        })
        .collect()
}

/// 在 `width` 宽的窗里开账号页（手动时钟），装桥、放五个账号、切到 `mode` 视图。
fn five_in(width: f32, mode: &str) -> Result<nsh_testing::Headless, String> {
    let steps = std::sync::Arc::new(crate::test_support::Steps::new("step"));
    let mut app = super::open_manual_sized(steps.clone(), width, 800.0);
    steps.step(&mut app, {
        let bridge = super::super::fake_bridge::FakeBridge::default();
        move |page, _cx| super::install(page, bridge)
    });
    fixture::seed(&steps, &mut app)?;
    steps.step(&mut app, |page, _cx| page.state.accounts = five());
    app.wait_for("id:acct-card-e")?;
    fixture::switch_view(&mut app, mode)?;
    Ok(app)
}

/// 网格 / 紧凑视图是多列的（Kit `view/list.rs`：一行 `columns` 张、卡定宽 336、缝 16，列数按
/// 行区量到的宽度算）：1286 宽的窗里 a、b、c 同一排，d、e 在下一排；最小窗宽 960 里一排两张。
/// （Kit `desktop_parity::grid_drag_uses_translation_from_header_and_clamps_short_last_row` 开头
/// 那几句几何断言。）
#[test]
fn grid_and_compact_views_fill_each_row_with_as_many_cards_as_fit() -> Result<(), String> {
    let card_w = crate::layout::QUOTA_CARD_W;
    let stride = card_w + crate::layout::CARD_GAP;
    for mode in ["grid", "compact"] {
        let mut app = five_in(1286.0, mode)?;
        app.wait(std::time::Duration::from_millis(120))?;
        let a = rect(&app, "id:acct-card-a");
        let b = rect(&app, "id:acct-card-b");
        let c = rect(&app, "id:acct-card-c");
        let d = rect(&app, "id:acct-card-d");
        let e = rect(&app, "id:acct-card-e");
        assert!(
            near(a.w, card_w) && near(b.x - a.x, stride) && near(c.x - b.x, stride) && near(a.y, c.y),
            "{mode}: three cards fill the first row: {a:?} {b:?} {c:?}"
        );
        assert!(
            near(d.y - a.bottom(), crate::layout::CARD_GAP)
                && near(d.x, a.x)
                && near(e.x, b.x)
                && near(e.y, d.y),
            "{mode}: the short second row starts under the first: {d:?} {e:?}"
        );
    }
    for mode in ["grid", "compact"] {
        let mut app = five_in(960.0, mode)?;
        app.wait(std::time::Duration::from_millis(120))?;
        let a = rect(&app, "id:acct-card-a");
        let b = rect(&app, "id:acct-card-b");
        let c = rect(&app, "id:acct-card-c");
        let d = rect(&app, "id:acct-card-d");
        let e = rect(&app, "id:acct-card-e");
        assert!(
            near(a.y, b.y) && near(b.x - a.x, stride),
            "{mode}: a narrow window fits two per row: {a:?} {b:?}"
        );
        assert!(
            near(c.x, a.x) && near(d.x, b.x) && near(c.y, d.y) && e.y >= c.bottom(),
            "{mode}: the rest wraps, the last one alone: {c:?} {d:?} {e:?}"
        );
    }
    Ok(())
}

/// 错误条、横幅、多选条都插在行区前面，说来就来（后台刷新失败、勾一下卡片）。它们来去时
/// 行区不能被重建——滚动位置要还在，屏上的行只是让新来的那一条往下推一个身位、收走了
/// 再回到原处。nsh 把无键的新元素配给「下一个同类旧兄弟」，直接做兄弟的话行区会被顶到
/// 别的节点上整块重来、滚回顶上（见 [`crate::page::Cx::transient`]）。三种视图都过一遍。
#[test]
fn alerts_and_the_selection_bar_push_the_rows_down_without_remaking_them() -> Result<(), String> {
    for mode in ["list", "compact", "grid"] {
        let (steps, mut app, _bridge) = super::opened()?;
        steps.step(&mut app, |page, _cx| {
            page.state.accounts = (0..120)
                .map(|n| AccountView {
                    id: format!("row{n}"),
                    agent: "codex".to_string(),
                    display_name: format!("Account row{n}"),
                    ..Default::default()
                })
                .collect();
        });
        fixture::switch_view(&mut app, mode)?;
        app.wait_for("id:acct-card-row119")?;
        // 滚到中间（不在底上：贴底的滚动区在视口变矮时跟着底走，量不出「位置没动」）。滚动容器
        // 在列表视图是行区自己（`acct-scroll`），在网格 / 紧凑视图是里面那一层（id 是视图名）。
        let scroll_id = if mode == "list" {
            "id:acct-scroll"
        } else {
            match mode {
                "grid" => "id:acct-grid-view",
                _ => "id:acct-compact-view",
            }
        };
        let content_height = |app: &nsh_testing::Headless| {
            app.screen()
                .layout_nodes()
                .iter()
                .find(|node| node.test_id.as_deref() == Some(scroll_id.trim_start_matches("id:")))
                .and_then(|node| node.scroll.as_ref())
                .and_then(|scroll| scroll.content_size)
                .map(|size| size.height.0)
        };
        // 行区量出内容高度要一轮。
        let mut content = None;
        for _ in 0..50 {
            content = content_height(&app);
            if content.is_some() {
                break;
            }
            app.wait(std::time::Duration::from_millis(16))?;
        }
        let content = content.ok_or_else(|| format!("{mode}: the rows do not scroll"))?;
        let viewport = rect(&app, scroll_id).h;
        assert!(content > viewport + 400.0, "{mode}: too little to scroll: {content} in {viewport}");
        app.wheel(scroll_id, point(Points(0.0), Points((content - viewport) / 2.0)))?;
        app.wait(std::time::Duration::from_millis(64))?;
        let scroller = app.screen().id("id:acct-scroll")?;
        // 盯着视口下半张里最上面的一张卡：它从头到尾都得在屏上，位置只随新来的条变。
        let watched = app
            .screen()
            .layout_nodes()
            .iter()
            .filter(|node| {
                node.test_id.as_deref().is_some_and(|t| t.starts_with("acct-card-row"))
                    && !node.hidden
                    && node.bounds.origin.y.0 > 300.0
            })
            .min_by(|a, b| {
                a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0)
            })
            .map(|node| node.test_id.clone().unwrap_or_default().to_string())
            .ok_or_else(|| format!("{mode}: no card is on screen to watch"))?;
        let start = rect(&app, &watched).y;

        // 勾一行：多选条从上面进来。
        steps.step(&mut app, |page, cx| {
            page.state.toggle_select("row30");
            cx.notify();
        });
        app.wait_for("id:acct-selection-bar")?;
        let bar = rect(&app, "id:acct-selection-bar");
        let pushed = rect(&app, &watched);
        assert_eq!(
            app.screen().id("id:acct-scroll")?,
            scroller,
            "{mode}: ticking a card remade the rows"
        );
        assert!(near(pushed.y - start, bar.h + 12.0), "{mode}: {watched} {start} → {pushed:?}, bar {bar:?}");

        // 后台刷新失败：错误条再来一条。
        steps.step(&mut app, |page, cx| {
            page.state.error = Some("refresh failed".to_string());
            cx.notify();
        });
        app.wait_for("id:acct-error")?;
        let alert = rect(&app, "id:acct-error");
        let pushed_again = rect(&app, &watched);
        assert_eq!(
            app.screen().id("id:acct-scroll")?,
            scroller,
            "{mode}: an error alert remade the rows"
        );
        assert!(
            near(pushed_again.y - pushed.y, alert.h + 12.0),
            "{mode}: {pushed:?} → {pushed_again:?}, alert {alert:?}"
        );

        // 两条都收走：行回到原来的地方。
        steps.step(&mut app, |page, cx| {
            page.state.dismiss_error();
            page.state.selected_ids.clear();
            cx.notify();
        });
        app.wait_for_gone("id:acct-selection-bar", GONE)?;
        let back = rect(&app, &watched);
        assert_eq!(
            app.screen().id("id:acct-scroll")?,
            scroller,
            "{mode}: clearing the alerts remade the rows"
        );
        assert!(near(back.y, start), "{mode}: {watched} did not come back: {back:?}");
    }
    Ok(())
}

/// 在 `width` 宽的窗里开账号页（手动时钟），装桥、放 `rows`、切到列表视图，等行区量到宽度、
/// 页面照它再画一轮；回来的是行区量到的宽度（`board_width`）。
fn listed(rows: Vec<AccountView>, width: f32) -> Result<(f32, nsh_testing::Headless), String> {
    let steps = std::sync::Arc::new(crate::test_support::Steps::new("step"));
    let mut app = super::open_manual_sized(steps.clone(), width, 800.0);
    steps.step(&mut app, {
        let bridge = super::super::fake_bridge::FakeBridge::default();
        move |page, _cx| super::install(page, bridge)
    });
    fixture::seed(&steps, &mut app)?;
    steps.step(&mut app, move |page, _cx| page.state.accounts = rows);
    app.wait_for("id:acct-card-e")?;
    fixture::switch_view(&mut app, "list")?;
    app.wait(std::time::Duration::from_millis(120))?;
    let measured = steps.step(&mut app, |page, _cx| page.board_width.available(false));
    Ok((measured, app))
}

/// 窄列表（行区不足 820 pt）里，带「当前」胶囊的 API key 账号只缩小徽标的间距和内边距，
/// 账号名首尾都留着（Kit `view/card.rs` 的 `crowded`）：胶囊与「API key」徽标的左右内边距
/// 5 → 2，头部图标与账号名的间距 6 → 2。行区够宽、账号不是 API key、或既不在役也没有读取
/// 失败时照旧。列表视图的行区宽度由表格容器量（网格 / 紧凑视图量的是各自的滚动体）。
/// 产品里最小的窗是 960 宽，那时行区已有 862：这一档要到比它更窄的窗口才出现（Kit 同值），
/// 用例里的 900 宽是无头视口，真窗口到不了。
#[test]
fn narrow_list_rows_squeeze_only_the_badges_of_api_key_accounts() -> Result<(), String> {
    let mut rows = five();
    rows[0].is_active = true;
    rows[0].credential_kind = Some(CredentialKind::ApiKey);
    rows[1].is_active = true;
    let (minimum, _app) = listed(rows.clone(), 960.0)?;
    assert!(
        minimum >= 820.0,
        "at the minimum window the list body is already wide enough: {minimum}"
    );
    let (narrow, app) = listed(rows.clone(), 900.0)?;
    assert!(narrow > 0.0 && narrow < 820.0, "the list body should be narrow in a 900 viewport: {narrow}");
    let (wide, mut wide_app) = listed(rows, 1400.0)?;
    assert!(wide >= 820.0, "the list body should be wide in a 1400 window: {wide}");
    wide_app.wait(std::time::Duration::from_millis(120))?;

    for badge in ["acct-current-a", "acct-credential-a"] {
        let squeezed = rect(&app, &format!("id:{badge}"));
        let roomy = settled_rect(&mut wide_app, &format!("id:{badge}"));
        assert!(
            near(roomy.w - squeezed.w, 6.0),
            "{badge}: 2 × (5 − 2) narrower in a narrow list: {squeezed:?} vs {roomy:?}"
        );
    }
    // 不是 API key 的账号：窄列表里也照旧。
    let plain = rect(&app, "id:acct-current-b");
    let plain_wide = settled_rect(&mut wide_app, "id:acct-current-b");
    assert!(near(plain.w, plain_wide.w), "a non-key account keeps its padding: {plain:?} vs {plain_wide:?}");
    // 头部图标与账号名的间距：窄列表里挤到 2，宽列表里是 6。
    let icon = rect(&app, "id:acct-agent-icon-a");
    let name = rect(&app, "id:acct-name-a");
    assert!(near(name.x - icon.right(), 2.0), "crowded head gap: {icon:?} {name:?}");
    let icon_wide = settled_rect(&mut wide_app, "id:acct-agent-icon-a");
    let name_wide = settled_rect(&mut wide_app, "id:acct-name-a");
    assert!(near(name_wide.x - icon_wide.right(), 6.0), "roomy head gap: {icon_wide:?} {name_wide:?}");
    Ok(())
}

/// 网格卡头部的图标与账号名间距是 5（Kit 同值；列表与紧凑视图是 6）。
#[test]
fn grid_card_heads_keep_the_five_point_gap() -> Result<(), String> {
    let mut app = five_in(1286.0, "grid")?;
    app.wait(std::time::Duration::from_millis(120))?;
    let icon = rect(&app, "id:acct-agent-icon-a");
    let name = rect(&app, "id:acct-name-a");
    assert!(near(name.x - icon.right(), 5.0), "grid head gap: {icon:?} {name:?}");
    Ok(())
}

/// 账号名过长时让出身份列（Kit 的 `AccountTitle`：中间省略、首尾各留一半）：名字那一格不撑破
/// 身份列，辅助功能标签仍是完整的账号名。中间省略的样子无头引擎看不出，只有真机看得出。
#[test]
fn long_account_names_yield_to_the_identity_column() -> Result<(), String> {
    let mut rows = five();
    let long = format!("{}@example.org", "a".repeat(80));
    rows[0].display_name = long.clone();
    let (_width, mut app) = listed(rows, 960.0)?;
    app.wait(std::time::Duration::from_millis(120))?;
    let name = settled_rect(&mut app, "id:acct-name-a");
    let quota = settled_rect(&mut app, "id:acct-quota-a");
    assert!(name.w > 0.0 && name.right() <= quota.x + 0.6, "the name must stay in its column: {name:?} {quota:?}");
    assert_eq!(label(&app, "id:acct-name-a"), long);
    Ok(())
}


/// 产品里最小的窗（960 宽）里，列表视图在役的 API key 行照旧排得下：账号名打码前后都不少于
/// 35 宽，「当前」胶囊、凭据、套餐、额度、动作从左到右依次在后、不重叠，整行落在窗里
/// （Kit 的 `minimum_width_preserves_active_key_identity_and_actions`）。
#[test]
fn the_minimum_window_keeps_the_active_key_row_in_order() -> Result<(), String> {
    let mut rows = five();
    rows[0].is_active = true;
    rows[0].credential_kind = Some(CredentialKind::ApiKey);
    rows[0].plan = Some("Ultra".to_string());
    rows[0].display_name = "demo.user@example.org".to_string();
    let steps = std::sync::Arc::new(crate::test_support::Steps::new("step"));
    let mut app = super::open_manual_sized(steps.clone(), 960.0, 800.0);
    steps.step(&mut app, {
        let bridge = super::super::fake_bridge::FakeBridge::default();
        move |page, _cx| super::install(page, bridge)
    });
    fixture::seed(&steps, &mut app)?;
    steps.step(&mut app, move |page, _cx| page.state.accounts = rows);
    app.wait_for("id:acct-card-e")?;
    fixture::switch_view(&mut app, "list")?;
    for (masked, expected) in [(false, "demo.user@example.org"), (true, "demo***@example.org")] {
        steps.step(&mut app, move |page, cx| {
            page.state.privacy_mode = masked;
            cx.notify();
        });
        app.wait(std::time::Duration::from_millis(120))?;
        let name = settled_rect(&mut app, "id:acct-name-a");
        assert_eq!(label(&app, "id:acct-name-a"), expected);
        assert!(name.w >= 35.0, "the name is squeezed: {name:?}");
        let mut edge = name.right();
        for id in [
            "acct-current-a",
            "acct-credential-a",
            "acct-plan-a",
            "acct-quota-a",
            "acct-actions-a",
        ] {
            let bounds = settled_rect(&mut app, &format!("id:{id}"));
            assert!(
                bounds.x >= edge - 0.6,
                "{id} overlaps what comes before it: {bounds:?} from {edge}"
            );
            edge = bounds.right();
        }
        assert!(edge <= 960.0, "the row runs past the window: {edge}");
    }
    Ok(())
}

/// 列表窄下来：读数胶囊先让（裁到 44 为止），带胶囊的窗口名不截（和不带胶囊的同名窗口
/// 一样宽），没有胶囊的长名字截尾；时间牌、百分比、条和匀速线的位置不动
/// （Kit 的 crowded_meter_truncates_counts_before_the_name_and_keeps_time_and_percent）。
#[test]
fn crowded_meter_truncates_counts_before_the_name_and_keeps_time_and_percent() -> Result<(), String> {
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |passed| passed.as_secs()),
    )
    .unwrap_or(0);
    let grant = UsageWindow {
        key: "grant".to_string(),
        label: "GLM-5.4".to_string(),
        remaining_percent: 94.25,
        unit: UsageUnit::Count,
        used: Some(5_744_668.0),
        total: Some(100_000_000.0),
        starts_at: Some(now - 86400),
        resets_at: Some(now + 172800),
        expiring: true,
        ..Default::default()
    };
    let mut account = fixture::rich_account("crowded");
    account.usage = Some(UsageSnapshot {
        windows: vec![
            grant.clone(),
            UsageWindow {
                key: "bare".to_string(),
                label: grant.label.clone(),
                ..Default::default()
            },
            UsageWindow {
                key: "roomy".to_string(),
                label: "5h".to_string(),
                starts_at: None,
                resets_at: None,
                expiring: false,
                ..grant.clone()
            },
            UsageWindow {
                key: "long".to_string(),
                label: "Antigravity · Agent Home Segment Weekly Limit".to_string(),
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    let mut data = super::super::fake_bridge::base_state();
    data.accounts = vec![account];
    for width in [1204.0, 1080.0] {
        let (steps, mut app, _bridge) = super::page();
        app.set_viewport(Size::new(Points(width), Points(800.0)))?;
        fixture::seed_state(&steps, &mut app, data.clone())?;
        fixture::switch_view(&mut app, "list")?;
        app.wait_for("id:acct-chip-grant")?;
        let named = rect(&app, "id:acct-win-label-grant");
        let bare = rect(&app, "id:acct-win-label-bare");
        let chip = rect(&app, "id:acct-chip-grant");
        let chip_roomy = rect(&app, "id:acct-chip-roomy");
        assert!(
            near(named.w, bare.w),
            "{width}: the chip squeezed the name {named:?} against {bare:?}"
        );
        if width == 1204.0 {
            assert!(
                (44.0..chip_roomy.w).contains(&chip.w),
                "{width}: the chip {chip:?} left the 44..roomy {chip_roomy:?} band"
            );
        } else {
            assert!(chip.w > 0.0, "{width}: the chip vanished {chip:?}");
        }
        let plate = rect(&app, "id:acct-plate-grant");
        let pct = rect(&app, "id:acct-pct-grant");
        let track = rect(&app, "id:acct-meter-grant");
        let pace = rect(&app, "id:acct-pace-grant");
        assert!(
            chip.x + chip.w <= plate.x + 0.6 && plate.x + plate.w <= pct.x + 0.6,
            "{width}: {chip:?} {plate:?} {pct:?} {track:?}"
        );
        assert!(pct.x + pct.w <= track.x + track.w + 0.6, "{width}: {pct:?} {track:?}");
        let long = rect(&app, "id:acct-win-label-long");
        let pct_long = rect(&app, "id:acct-pct-long");
        assert!(long.x + long.w <= pct_long.x + 0.6, "{width}: {long:?} {pct_long:?}");
        assert!(near(track.h, 6.0), "{width}: track {track:?}");
        assert!(near(pace.y, track.y - 2.0), "{width}: pace {pace:?} track {track:?}");
        assert!(
            near(pace.y + pace.h, track.y + track.h + 2.0),
            "{width}: pace {pace:?} track {track:?}"
        );
        assert!(visible(&app, "id:acct-plate-clock-grant"), "{width}: no clock plate");
        assert!(app.screen().layout("id:acct-plate-reset-grant")?.is_none());
        assert!(app.screen().layout("id:acct-plate-bare")?.is_none());
    }
    Ok(())
}


/// 毛玻璃图相对井伸出多少：（右伸出，上探）。井自带 1 pt 边框，nsh 的绝对定位从内边距盒的
/// 边算起，所以从边框内缘量——`usage_backdrop` 的 `offset_top` / `inset_right` 就是这两个数。
fn frost_overhang(well: Rect, frost: Rect) -> (f32, f32) {
    (
        frost.right() - (well.right() - 1.0),
        (well.y + 1.0) - frost.y,
    )
}

/// 额度井的毛玻璃层盖满整口井（网格卡的额度区、托盘速览窗的品牌卡）：模糊图上探 34、
/// 右伸出卡片内边距那么宽（网格 12、速览窗 11），左缘也不落在井里——它照井在卡里的缩进
/// 伸出去，才和卡片背后的点阵对得上位。右缘要是缩进井里，井右侧空出的那一条只剩底色加
/// 压暗层，是一条黑边（2026-12-27 托盘额度窗上看到）。压暗后两处差多少只有真机看得出。
#[test]
fn frosted_artwork_covers_the_whole_well() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.wait_for("id:acct-usage-b")?;
    let section = rect(&app, "id:acct-usage-b");
    let frost = rect(&app, "id:acct-usage-frost-b");
    let (right, top) = frost_overhang(section, frost);
    assert!(
        near(top, 34.0) && near(right, 12.0),
        "grid: the frosted artwork is not the well's own inset past its edges \
         ({right} right, {top} up): {frost:?} in {section:?}"
    );
    assert!(frost.x < section.x, "grid: {frost:?} in {section:?}");
    assert!(
        near(frost.w, 336.0) && near(frost.h, 168.0),
        "grid: {frost:?}"
    );

    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.wait_for("id:quota-well-b")?;
    let well = rect(&app, "id:quota-well-b");
    let frost = rect(&app, "id:quota-well-frost-b");
    let (right, top) = frost_overhang(well, frost);
    assert!(
        near(top, 34.0) && near(right, 11.0),
        "popover: the frosted artwork is not the well's own inset past its edges \
         ({right} right, {top} up): {frost:?} in {well:?}"
    );
    assert!(frost.x < well.x, "popover: {frost:?} in {well:?}");
    assert!(
        near(frost.w, 340.0) && near(frost.h, 170.0),
        "popover: {frost:?}"
    );
    Ok(())
}
