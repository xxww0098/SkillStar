//! 会来去的一块插在带状态的兄弟前面：市场页的两条横幅（快照出错、识别到直连来源）都在
//! 卡片板面和详情列前面。它们来去时板面不能被重建：滚到的位置要还在。nsh 把无键的新元素
//! 配给「游标之后第一个同类的旧兄弟」，直接做兄弟的话后面的会被顶到别的节点上整块重来
//! （见 [`crate::page::Cx::transient`]）。

use std::sync::Arc;

use nsh_core::{Point, geometry::Points};
use nsh_testing::Headless;

use super::{Steps, install, market_open};
use crate::{
    pages::marketplace::{
        fake_bridge::FakeBridge,
        read_side::{DirectSourceMatch, ReadSideState},
        types::{MarketSkill, SnapshotErrorInfo, SnapshotStatusTag},
    },
    test_support::geom::{near, rect, visible},
};

const GONE: std::time::Duration = std::time::Duration::from_secs(5);

/// 板面上头一张用户看得见的卡（有布局、没被裁）：它从头到尾都得在屏上。
fn first_showing(app: &Headless) -> Result<String, String> {
    (0..300)
        .map(|index| format!("mk-card-s{index}"))
        .find(|id| visible(app, &format!("id:{id}")))
        .ok_or_else(|| "none of the cards is on screen".to_string())
}

/// 板面滚到中间，两条横幅先后进来、再收走：板面还是原来那个节点，屏上的卡只让横幅推下去
/// 一个身位、收走了回原处。
#[test]
fn the_banners_keep_the_board_where_it_was_scrolled() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = market_open(&steps);
    steps.step(&mut app, move |page, cx| {
        *page.state_mut() = ReadSideState {
            loading: false,
            skills: (0..300)
                .map(|index| MarketSkill {
                    name: format!("s{index}"),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        install(page, FakeBridge::default());
        cx.notify();
    });
    app.wait_for("id:mk-card-s0")?;
    // 滚到中间（不在底上：贴底的滚动区在视口变矮时跟着底走，量不出「位置没动」）；滚轮带
    // 惯性，等动画停稳。
    app.wheel("id:mk-scroll", Point::new(Points(0.0), Points(900.0)))?;
    app.catch_up();
    let scroll = app.screen().id("id:mk-scroll")?;
    let watched = first_showing(&app)?;
    let at = rect(&app, &watched).y - rect(&app, "id:mk-scroll").y;

    steps.step(&mut app, |page, cx| {
        page.state_mut().snapshot_error = Some(SnapshotErrorInfo {
            kind: SnapshotStatusTag::RemoteError,
            scope: "s".into(),
            detail: "boom".into(),
        });
        cx.notify();
    });
    app.wait_for("id:mk-snapshot-banner")?;
    assert_eq!(
        app.screen().id("id:mk-scroll")?,
        scroll,
        "the snapshot banner remade the board"
    );
    assert!(
        visible(&app, &watched) && near(rect(&app, &watched).y - rect(&app, "id:mk-scroll").y, at),
        "{watched} moved inside the board"
    );
    steps.step(&mut app, |page, cx| {
        page.state_mut().snapshot_error = None;
        cx.notify();
    });
    app.wait_for_gone("id:mk-snapshot-banner", GONE)?;
    assert_eq!(
        app.screen().id("id:mk-scroll")?,
        scroll,
        "retiring the snapshot banner remade the board"
    );

    steps.step(&mut app, |page, cx| {
        page.state_mut().direct_source = Some(DirectSourceMatch {
            source: "northwind-lab/toolbox".into(),
            raw: "npx skills add northwind-lab/toolbox --skill workflow-guide".into(),
            skills: vec!["workflow-guide".into()],
            was_command: true,
        });
        cx.notify();
    });
    app.wait_for("id:mk-direct-source-banner")?;
    assert_eq!(
        app.screen().id("id:mk-scroll")?,
        scroll,
        "the direct-source banner remade the board"
    );
    assert!(
        visible(&app, &watched) && near(rect(&app, &watched).y - rect(&app, "id:mk-scroll").y, at),
        "{watched} moved inside the board"
    );
    steps.step(&mut app, |page, cx| {
        page.state_mut().direct_source = None;
        cx.notify();
    });
    app.wait_for_gone("id:mk-direct-source-banner", GONE)?;
    assert_eq!(
        app.screen().id("id:mk-scroll")?,
        scroll,
        "retiring the direct-source banner remade the board"
    );
    assert!(
        visible(&app, &watched) && near(rect(&app, &watched).y - rect(&app, "id:mk-scroll").y, at),
        "{watched} moved inside the board"
    );
    Ok(())
}
