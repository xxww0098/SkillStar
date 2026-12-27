//! 阅读器的无头用例（Kit 的 tests/my_skills_page.rs 里 skill-md 那几条）。

use std::{collections::BTreeMap, sync::Arc};

use crate::{
    pages::my_skills::{filters::SkillRecord, skill_reader_state::ReaderPhase, state::MySkillsState},
    test_support::Steps,
};

use super::open_with_state;

pub(super) fn reader_state() -> MySkillsState {
    MySkillsState {
        loading: false,
        skills: vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// 把页面推到阅读器打开的既定相（Kit 的测试直接构造页面；nsh 的页面在夹具里，
/// 用第一步把阅读器状态换进去）。
pub(super) fn open_reader(
    steps: &Arc<Steps<crate::pages::my_skills::MySkillsPage>>,
    app: &mut nsh_testing::Headless,
    markdown: &str,
    adjust: impl FnOnce(&mut crate::pages::my_skills::MySkillsPage) + Send + 'static,
) {
    let markdown = markdown.to_string();
    steps.step(app, move |page, cx| {
        page.reader_open = Some("alpha".into());
        page.reader_phase = ReaderPhase::Ready {
            markdown: markdown.clone(),
        };
        page.reader_revealed = true;
        adjust(page);
        cx.notify();
    });
}

/// 阅读器本体：卡片按窗口算宽高（1286×800 → 1040×720），frontmatter 拆成前块与正文，
/// 关闭收层（Kit 的 `my_skills_page_reader_host_phases`）。
#[test]
fn reader_host_phases() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    open_reader(&steps, &mut app, "---\ntitle: hi\n---\n# hi", |_| ());
    app.wait_for("id:skill-md-card")?;
    app.wait_until(
        "the card takes its window-derived size",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .layout("id:skill-md-card")
                .ok()
                .flatten()
                .is_some_and(|card| {
                    card.bounds.size.width.0 == 1040.0 && card.bounds.size.height.0 == 720.0
                })
        },
    )?;
    app.wait_for("id:skill-md-title")?;
    app.wait_for("id:skill-md-body")?;
    app.wait_for("id:skill-md-reader")?;
    app.wait_for("id:skill-md-front")?;
    app.wait_for("id:skill-md-rest")?;
    app.press("id:skill-md-close")?;
    let reader_open = steps.step(&mut app, |page, _cx| page.reader_open.clone());
    assert_eq!(reader_open, None);
    app.wait_for_gone("id:skill-md-card", std::time::Duration::from_secs(2))?;
    Ok(())
}

/// 译文栏：原文 + 译名成对出现，样式菜单选「点线」并收起，翻译按钮翻回原文
/// （Kit 的 `my_skills_page_reader_translation_column`）。
#[test]
fn reader_translation_column() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    open_reader(&steps, &mut app, "hello world", |page| {
        page.reader_show_translation = true;
        page.reader_display_mode = ss_core::translation::ReaderDisplayMode::Bilingual;
        page.reader_lookup = BTreeMap::from([("hello world".into(), "你好".into())]);
        page.reader_needs = vec![true];
    });
    app.wait_for("id:skill-md-column")?;
    app.wait_for("id:skill-md-prose-0")?;
    app.wait_for("id:skill-md-translation")?;
    app.wait_for("id:skill-md-translate")?;
    // 不在翻译中：没有转圈的扫把。
    let screen = app.screen();
    assert_eq!(screen.count("id:skill-md-translate-sweep"), Ok(0));
    for id in [
        "skill-md-style",
        "skill-md-replace",
        "skill-md-translate",
        "skill-md-close",
    ] {
        let bounds = screen
            .layout(&format!("id:{id}"))
            .map_err(|error| error.to_string())?
            .expect("the control is laid out")
            .bounds
            .size;
        assert_eq!((bounds.width.0, bounds.height.0), (26.0, 26.0));
    }
    app.press("id:skill-md-style")?;
    app.wait_for("id:skill-md-style-menu")?;
    app.wait_for("id:skill-md-sample-line")?;
    // 样本的三层关系（Kit 同款断言）：线比框窄、标记与线同宽、虚线样本不出菜单底。
    let screen = app.screen();
    let line = screen
        .layout("id:skill-md-sample-line")
        .map_err(|error| error.to_string())?
        .expect("the sample line is laid out")
        .bounds;
    let mark = screen
        .layout("id:skill-md-sample-mark")
        .map_err(|error| error.to_string())?
        .expect("the sample mark is laid out")
        .bounds;
    let framed = screen
        .layout("id:skill-md-sample-box")
        .map_err(|error| error.to_string())?
        .expect("the sample frame is laid out")
        .bounds;
    assert!(
        line.size.width.0 > 0.0 && line.size.width.0 < framed.size.width.0,
        "the line is narrower than its frame"
    );
    assert_eq!(mark.size.width.0, line.size.width.0, "the mark matches the line");
    let fuzzy = screen
        .layout("id:skill-md-sample-fuzzy")
        .map_err(|error| error.to_string())?
        .expect("the fuzzy sample is laid out")
        .bounds;
    let menu = screen
        .layout("id:skill-md-style-menu")
        .map_err(|error| error.to_string())?
        .expect("the style menu is laid out")
        .bounds;
    assert!(
        fuzzy.origin.y.0 + fuzzy.size.height.0 <= menu.origin.y.0 + menu.size.height.0,
        "the fuzzy sample stays inside the menu"
    );
    // 默认的「实线」主题：下划线是文字自己的，译文行底下没有那一道细线。
    assert_eq!(screen.count("id:skill-md-translation-stroke"), Ok(0));
    app.press("id:skill-md-style-dot")?;
    let style = steps.step(&mut app, |page, _cx| {
        (
            page.reader_style.current_theme.clone(),
            page.reader_style.open,
        )
    });
    assert_eq!(style.0, "dot");
    assert!(!style.1, "picking a theme closes the menu");
    // 「点线」：贴着译文行底边横贯整行的一道细线（Kit 用 canvas 画的），不占排版——译文行
    // 的高度和位置不因它变。
    app.wait_for("id:skill-md-translation-stroke")?;
    let screen = app.screen();
    let stroke = screen
        .layout("id:skill-md-translation-stroke")
        .map_err(|error| error.to_string())?
        .expect("the dotted stroke is laid out")
        .bounds;
    let translation = screen
        .layout("id:skill-md-translation")
        .map_err(|error| error.to_string())?
        .expect("the translation line is laid out")
        .bounds;
    let close = |a: f32, b: f32| (a - b).abs() <= 0.6;
    assert!(
        close(stroke.origin.x.0, translation.origin.x.0)
            && close(
                stroke.origin.x.0 + stroke.size.width.0,
                translation.origin.x.0 + translation.size.width.0
            ),
        "the stroke spans the translation line: {stroke:?} {translation:?}"
    );
    assert!(
        close(
            stroke.origin.y.0 + stroke.size.height.0,
            translation.origin.y.0 + translation.size.height.0
        ),
        "the stroke sits on the bottom edge: {stroke:?} {translation:?}"
    );
    // 那一道是照 Kit 的节律铺的小段（点 2 pt、隔 2 pt），不是引擎的虚线边框（1 pt 粗时是
    // 0.5 / 1.5，1 倍屏上会糊成一条淡线）：按 4 pt 一段算，小段铺得满这一行。
    let segments = screen
        .count("id:skill-md-translation-segment")
        .map_err(|error| error.to_string())?;
    assert!(
        segments as f32 * 4.0 >= stroke.size.width.0,
        "the 2 pt dots with 2 pt gaps cover the stroke: {segments} segments over {stroke:?}"
    );
    app.press("id:skill-md-translate")?;
    let showing = steps.step(&mut app, |page, _cx| page.reader_show_translation);
    assert!(!showing, "the translate button flips back to the original");
    Ok(())
}

/// 替代原文模式：默认替代原文并隐藏样式按钮，已译段落原地替换为正文排版（标题层级补回），
/// 未译 / 在途段落保留原文；点击切回双语；再点回替代原文；看原文时点击直接进入替代原文；禁译时报配置错。
#[test]
fn reader_replace_original_toggles_and_replaces_only_translated_prose() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    open_reader(
        &steps,
        &mut app,
        "# Title\n\nhello world\n\n中文段落\n\nPending",
        |page| {
            page.reader_show_translation = true;
            page.reader_lookup = BTreeMap::from([
                ("# Title".into(), "标题".into()),
                ("hello world".into(), "你好".into()),
            ]);
            page.reader_inflight = ["Pending".to_string()].into_iter().collect();
            page.reader_needs = vec![true, true, false, true];
        },
    );
    app.wait_for("id:skill-md-column")?;
    // 默认即处于替代原文模式，样式按钮隐藏。
    let mode = steps.step(&mut app, |page, _cx| page.reader_display_mode);
    assert_eq!(mode, ss_core::translation::ReaderDisplayMode::Replace);
    assert_eq!(app.screen().count("id:skill-md-style"), Ok(0));
    app.wait_for("text:标题")?;
    app.wait_for("text:你好")?;
    app.wait_for("text:中文段落")?;
    app.wait_for("id:skill-md-pending-3")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:skill-md-prose-0 >> id:skill-md-original"), Ok(0));
    assert_eq!(screen.count("id:skill-md-prose-0 >> id:skill-md-translation"), Ok(1));
    assert_eq!(screen.count("id:skill-md-prose-1 >> id:skill-md-original"), Ok(0));
    assert_eq!(screen.count("id:skill-md-prose-1 >> id:skill-md-translation"), Ok(1));
    assert_eq!(screen.count("text:hello world"), Ok(0));
    assert_eq!(screen.count("id:skill-md-prose-2 >> id:skill-md-original"), Ok(1));
    assert_eq!(screen.count("id:skill-md-prose-3 >> id:skill-md-original"), Ok(1));

    // 点击切到双语对照，样式按钮恢复。
    app.press("id:skill-md-replace")?;
    let mode = steps.step(&mut app, |page, _cx| page.reader_display_mode);
    assert_eq!(mode, ss_core::translation::ReaderDisplayMode::Bilingual);
    app.wait_for("id:skill-md-style")?;
    assert_eq!(app.screen().count("id:skill-md-original"), Ok(4));

    // 再次点击切回替代原文，样式按钮隐藏。
    app.press("id:skill-md-replace")?;
    let mode = steps.step(&mut app, |page, _cx| page.reader_display_mode);
    assert_eq!(mode, ss_core::translation::ReaderDisplayMode::Replace);
    app.wait_for_gone("id:skill-md-style", std::time::Duration::from_secs(2))?;

    // 切到原文后再点替代原文，直接开启替代原文译文。
    app.press("id:skill-md-translate")?;
    assert!(!steps.step(&mut app, |page, _cx| page.reader_show_translation));
    app.press("id:skill-md-replace")?;
    let state = steps.step(&mut app, |page, _cx| {
        (page.reader_show_translation, page.reader_display_mode)
    });
    assert_eq!(
        state,
        (true, ss_core::translation::ReaderDisplayMode::Replace)
    );

    // 上游禁译时点替代原文只升配置错误横幅。
    steps.step(&mut app, |page, cx| {
        page.reader_blocked = true;
        page.reader_config_error = false;
        cx.notify();
    });
    app.press("id:skill-md-replace")?;
    assert!(steps.step(&mut app, |page, _cx| page.reader_config_error));
    app.wait_for("id:skill-md-config-error")?;
    Ok(())
}

/// 「翻译中」的骨架条只标在途的那一段
/// （Kit 的 `translation_waits_only_mark_inflight_paragraphs`）。
#[test]
fn translation_pending_marks_only_inflight_paragraphs() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    open_reader(&steps, &mut app, "One\n\nTwo", |page| {
        page.reader_show_translation = true;
        page.reader_needs = vec![true, true];
        page.reader_inflight = ["One".to_string()].into_iter().collect();
    });
    app.wait_for("id:skill-md-column")?;
    app.wait_for("id:skill-md-pending-0")?;
    let screen = app.screen();
    let pending = screen
        .layout("id:skill-md-pending-0")
        .map_err(|error| error.to_string())?
        .expect("the pending bar is on screen");
    assert_eq!(pending.bounds.size.height.0, 14.0, "the pending bar is 14 pt tall");
    assert_eq!(
        screen.count("id:skill-md-pending-1"),
        Ok(0),
        "the settled paragraph shows no pending bar"
    );
    // 在途时翻译按钮带扫光：框 14 pt 见方（Kit `my_skills_page.rs` 断言的同一只），光带只在
    // 系统没开「减少动态效果」时画（夹具开关 `SS_NSH_TEST_REDUCE_MOTION`）。
    let sweep = screen
        .layout("id:skill-md-translate-sweep")
        .map_err(|error| error.to_string())?
        .expect("the in-flight gate sweeps");
    assert_eq!(
        (
            sweep.bounds.size.width.0,
            sweep.bounds.size.height.0
        ),
        (14.0, 14.0),
        "the sweep frame is 14 pt square"
    );
    assert_eq!(
        screen.count("id:translation-sweep-beam"),
        Ok(usize::from(!crate::test_support::reduce_motion())),
        "the beam shows unless motion is reduced"
    );
    Ok(())
}

/// 上游禁译：点翻译按钮只升配置错误横幅，不翻面
/// （Kit 的 `my_skills_page_reader_blocked_translate_sets_config_error`）。
#[test]
fn blocked_translate_sets_config_error() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    open_reader(&steps, &mut app, "hello", |page| {
        page.reader_needs = vec![true];
        page.reader_blocked = true;
    });
    app.wait_for("id:skill-md-translate")?;
    app.press("id:skill-md-translate")?;
    let error = steps.step(&mut app, |page, _cx| page.reader_config_error);
    assert!(error);
    app.wait_for("id:skill-md-config-error")?;
    Ok(())
}

/// 读失败有重试；重试再读一次（Kit 阅读器失败分支的行为）。
#[test]
fn a_failed_read_offers_a_retry() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    steps.step(&mut app, |page, cx| {
        page.reader_open = Some("alpha".into());
        page.reader_phase = ReaderPhase::Failed {
            error: "no such file".into(),
        };
        page.reader_revealed = true;
        cx.notify();
    });
    app.wait_for("id:skill-md-failure")?;
    app.wait_for("id:skill-md-retry")?;
    app.press("id:skill-md-retry")?;
    let phase = steps.step(&mut app, |page, _cx| {
        matches!(page.reader_phase, ReaderPhase::Loading)
    });
    assert!(phase, "the retry restarts the read");
    Ok(())
}

/// 阅读位置不因为正文前面的提示条出现而回顶：滚到中段再点「翻译」（上游禁译，只升配置
/// 错误横幅）。横幅是排在正文前面的条件 `view`，正文（连着阅读器的滚动）不能被它顶得重建。
#[test]
fn a_banner_above_the_body_does_not_send_the_reader_back_to_the_top() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    let markdown = (0..80)
        .map(|at| format!("paragraph {at}\n\n"))
        .collect::<String>();
    open_reader(&steps, &mut app, &markdown, |page| {
        page.reader_needs = vec![true];
        page.reader_blocked = true;
    });
    app.wait_for("id:skill-md-rest")?;
    app.scroll(
        "id:skill-md-reader",
        nsh_engine::geometry::Points(240.0),
    )?;
    let top = y(&app, "id:skill-md-rest");
    let reader = node(&app, "id:skill-md-reader")?;
    app.press("id:skill-md-translate")?;
    app.wait_for("id:skill-md-config-error")?;
    assert_eq!(
        node(&app, "id:skill-md-reader")?,
        reader,
        "the banner does not remake the reader"
    );
    let shift = y(&app, "id:skill-md-rest") - top;
    assert!(
        (0.0..=80.0).contains(&shift),
        "the body only moves down by the banner, it keeps its scroll: {shift}"
    );
    Ok(())
}

fn y(app: &nsh_testing::Headless, selector: &str) -> f32 {
    app.screen()
        .layout(selector)
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("{selector} is on screen"))
        .bounds
        .origin
        .y
        .0
}

fn node(app: &nsh_testing::Headless, selector: &str) -> Result<u32, String> {
    app.screen().id(selector).map_err(|error| error.to_string())
}
