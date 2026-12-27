//! 阅读器与描述翻译：读一次到 Ready、抽屉「译」记选择补 fill、批量译、
//! 未译正文分批与逐段重试（Kit 的阅读器用例）。

use std::sync::Arc;

use crate::{
    pages::my_skills::{
        filters::SkillRecord,
        residual_actions::DrawerTranslationReport,
        skill_reader_state::ReaderPhase,
        state::MySkillsState,
    },
    test_support::Steps,
};

use super::super::open_with_state;
use super::fixtures::*;

/// 抽屉「阅读 SKILL.md」读一次到 Ready；失败相的重试再读一次
/// （Kit 的 `my_skills_reader_open_wiring`）。
#[test]
fn reader_open_wiring() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut app = open_with_state(&steps, state);
    let slots = Slots::default();
    install_residual(&steps, &mut app, slots.clone());
    app.press("id:drawer-view-skill-md")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.reader_open.clone(),
            page.reader_phase.clone(),
            page.reader_revealed,
        )
    });
    assert_eq!(state.0.as_deref(), Some("alpha"));
    assert_eq!(
        state.1,
        ReaderPhase::Ready {
            markdown: "# Hello".into()
        }
    );
    assert!(state.2);
    assert_eq!(lines(&slots.log), ["read:alpha".to_string()]);
    steps.step(&mut app, |page, cx| {
        page.reader_phase = ReaderPhase::Failed {
            error: "boom".into(),
        };
        cx.notify();
    });
    app.press("id:skill-md-retry")?;
    let phase = steps.step(&mut app, |page, _cx| page.reader_phase.clone());
    assert_eq!(
        phase,
        ReaderPhase::Ready {
            markdown: "# Hello".into()
        }
    );
    assert_eq!(lines(&slots.log), ["read:alpha", "read:alpha"]);
    Ok(())
}

/// 抽屉的「译」记一次选择并补一次 fill，译文落 lookup
/// （Kit 的 `my_skills_drawer_translate_wiring`）。
#[test]
fn drawer_translate_wiring() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            description: "hello world".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut app = open_with_state(&steps, state);
    let slots = Slots::default();
    set_slot(
        &slots.fill,
        Ok(DrawerTranslationReport {
            done: vec![("hello world".into(), "你好世界".into())],
            rejection: None,
        }),
    );
    install_residual(&steps, &mut app, slots.clone());
    app.press("id:drawer-translate")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.drawer_show_translation,
            page.drawer_lookup.get("hello world").cloned(),
        )
    });
    assert!(state.0);
    assert_eq!(state.1.as_deref(), Some("你好世界"));
    assert_eq!(
        lines(&slots.log),
        ["choice:alpha:true".to_string(), "fill:hello world".to_string()]
    );
    Ok(())
}

/// 批量「译」把选中的可译描述各记一次选择、fill 只带未决的文案，选择保留
/// （Kit 的 `selected_descriptions_share_requests_and_keep_selection`）。
#[test]
fn selected_descriptions_share_requests_and_keep_selection() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let state = MySkillsState {
        loading: false,
        selected_batch: ["a".into(), "b".into(), "c".into()].into(),
        skills: [
            ("a", " hello "),
            ("b", "hello"),
            ("c", "中文"),
            ("d", "ignored"),
        ]
        .into_iter()
        .map(|(name, text)| SkillRecord {
            name: name.into(),
            description: text.into(),
            ..Default::default()
        })
        .collect(),
        ..Default::default()
    };
    let mut app = open_with_state(&steps, state);
    let slots = Slots::default();
    set_slot(
        &slots.fill,
        Ok(DrawerTranslationReport {
            done: vec![("hello".into(), "你好".into())],
            rejection: None,
        }),
    );
    install_residual(&steps, &mut app, slots.clone());
    for _ in 0..2 {
        app.press("id:batch-translate-btn")?;
    }
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.state.selected_batch.len(),
            page.state.description_choices.len(),
            page.drawer_lookup.get("hello").cloned(),
            page.batch_translating,
        )
    });
    assert_eq!(state.0, 3);
    assert_eq!(state.1, 2);
    assert_eq!(state.2.as_deref(), Some("你好"));
    assert!(!state.3);
    assert_eq!(
        lines(&slots.log),
        [
            "choice:a:true".to_string(),
            "choice:b:true".to_string(),
            "fill:hello".to_string(),
        ]
    );
    Ok(())
}

/// 阅读器只对未译过的正文分批（frontmatter 和代码块跳过、重复合并），失败段
/// 逐段重试（Kit 的 `reader_batches_only_distinct_prose_and_retries_failed_paragraphs`）。
#[test]
fn reader_batches_distinct_prose_and_retries_failed_paragraphs() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    set_slot(
        &slots.markdown,
        Ok("---\nname: skip\n---\nHello\n\nHello\n\n```rust\nlet skip=1;\n```".into()),
    );
    set_slot(&slots.fill, Err("offline".into()));
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.run_open_skill_reader("alpha", cx)
    });
    app.press("id:skill-md-translate")?;
    app.wait_until(
        "the batch fill lands",
        std::time::Duration::from_secs(2),
        |_| {
            lines(&slots.log) == vec!["read:alpha".to_string(), "fill:Hello".to_string()]
        },
    )?;
    set_slot(
        &slots.fill,
        Ok(DrawerTranslationReport {
            done: vec![("Hello".into(), "你好".into())],
            rejection: None,
        }),
    );
    app.press("id:skill-md-prose-1 >> id:skill-md-paragraph-retry")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.reader_lookup.get("Hello").cloned(),
            page.reader_failed.is_empty(),
            page.reader_inflight.is_empty(),
        )
    });
    assert_eq!(state.0.as_deref(), Some("你好"));
    assert!(state.1);
    assert!(state.2);
    Ok(())
}

/// 并发任务或上一轮把译文落盘后，点重试直接吃进磁盘缓存，不再重复发请求。
#[test]
fn retrying_a_failed_paragraph_uses_a_concurrent_cache_hit() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    set_slot(&slots.markdown, Ok("Hello".into()));
    set_slot(&slots.fill, Err("offline".into()));
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.run_open_skill_reader("alpha", cx)
    });
    app.press("id:skill-md-translate")?;
    app.wait_until(
        "the initial fill fails",
        std::time::Duration::from_secs(2),
        |_| lines(&slots.log) == vec!["read:alpha".to_string(), "fill:Hello".to_string()],
    )?;
    // Another task populated the disk cache while `fill` returns empty `done`.
    *slots.lookup_value.lock().unwrap() = Some("你好".into());
    set_slot(&slots.fill, Ok(DrawerTranslationReport::default()));
    app.press("id:skill-md-prose-0 >> id:skill-md-paragraph-retry")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.reader_lookup.get("Hello").cloned(),
            page.reader_failed.is_empty(),
            page.reader_inflight.is_empty(),
        )
    });
    assert_eq!(state.0.as_deref(), Some("你好"));
    assert!(state.1);
    assert!(state.2);
    assert_eq!(
        lines(&slots.log),
        vec!["read:alpha".to_string(), "fill:Hello".to_string()],
        "cache hit should resolve without issuing another fill request"
    );
    Ok(())
}

/// 关闭译文时点「替代原文」直接触发翻译并持久化显示模式，再次打开阅读器保持替代原文。
#[test]
fn reader_replace_persists_display_mode_and_triggers_fill() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    {
        let mut prefs = slots.reader_prefs.lock().unwrap();
        prefs.enabled = false;
        prefs.display_mode = ss_core::translation::ReaderDisplayMode::Bilingual;
    }
    set_slot(&slots.markdown, Ok("Hello".into()));
    set_slot(
        &slots.fill,
        Ok(DrawerTranslationReport {
            done: vec![("Hello".into(), "你好".into())],
            rejection: None,
        }),
    );
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.run_open_skill_reader("alpha", cx)
    });
    app.wait_for("id:skill-md-replace")?;
    app.press("id:skill-md-replace")?;
    app.wait_until(
        "replace mode persists and translates",
        std::time::Duration::from_secs(2),
        |_| {
            lines(&slots.log)
                == vec![
                    "read:alpha".to_string(),
                    "display_mode:replace".to_string(),
                    "fill:Hello".to_string(),
                ]
        },
    )?;
    // 再次打开阅读器时从 reader_prefs 恢复 Replace。
    steps.step(&mut app, |page, cx| {
        page.run_open_skill_reader("alpha", cx)
    });
    let restored = steps.step(&mut app, |page, _cx| page.reader_display_mode);
    assert_eq!(restored, ss_core::translation::ReaderDisplayMode::Replace);
    Ok(())
}
