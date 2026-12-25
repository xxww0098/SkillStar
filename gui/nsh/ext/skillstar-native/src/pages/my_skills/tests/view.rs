//! 技能页画出来的东西（骨架 → 卡片 → 检索 → 各弹窗）。随视图批补。

use std::sync::Arc;

use crate::pages::my_skills::filters::{AgentProfileRecord, SkillRecord};
use crate::pages::my_skills::state::MySkillsState;

use super::{Steps, open, open_with_state};

/// 页面挂上就画得出：空库（读完了没技能）→ 空态（标题、描述、「去市场看看」）
/// 和顶栏的范围切换。
#[test]
fn the_empty_library_page_mounts() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(
        &steps,
        MySkillsState {
            loading: false,
            ..Default::default()
        },
    );
    app.wait_for("id:my-skills-empty-title")?;
    app.wait_for("id:my-skills-empty-desc")?;
    app.wait_for("id:my-skills-goto-marketplace")?;
    app.wait_for("id:my-skills-scope-local")?;
    app.wait_for("id:my-skills-scope-channels")?;
    Ok(())
}

/// 库读失败时横幅挂在看板位置（Kit 的 `my_skills_page_empty_states_and_error_banner`
/// 的错误段）。
#[test]
fn a_failed_load_shows_the_error_banner() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(
        &steps,
        MySkillsState {
            loading: false,
            error: Some("boom".into()),
            ..Default::default()
        },
    );
    app.wait_for("id:my-skills-error")?;
    Ok(())
}

/// 还在读（loading）时画的是六块骨架：每块带标题 / 线 / 读数三行，尺寸与技能卡
/// 同框（Kit 的 `my_skills_page_loading_skeleton_matches_card_grid`）。
#[test]
fn the_loading_skeleton_shows_six_blocks() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    app.wait_for("id:skills-skeleton")?;
    for id in [
        "skills-load-0-title",
        "skills-load-0-line",
        "skills-load-0-meta",
        "skills-load-5-title",
        "skills-load-5-meta",
    ] {
        app.wait_for(&format!("id:{id}"))?;
    }
    let screen = app.screen();
    assert_eq!(screen.count("id:skill-skel-6"), Ok(0), "only six blocks mount");
    let block = screen
        .layout("id:skill-skel-0")
        .map_err(|error| error.to_string())?
        .expect("the first block is laid out");
    assert_eq!(
        (block.bounds.size.width.0, block.bounds.size.height.0),
        (
            crate::layout::SKILL_CARD_W,
            crate::layout::SKILL_CARD_H
        ),
        "skeleton blocks share the skill card frame"
    );
    Ok(())
}

/// 有技能时画的是卡片：名字、描述、来源行，和顶栏的刷新 / 导入 / 视图切换；
/// 顶栏、搜索框、内容区、agent 筛选与待更新卡的更新钮都在树上
/// （Kit 的 `my_skills_page_toolbar_ids_and_switch_actions` 的 id 段）。
#[test]
fn the_library_page_shows_cards() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(
        &steps,
        MySkillsState {
            loading: false,
            skills: vec![
                SkillRecord {
                    name: "alpha".into(),
                    ..Default::default()
                },
                SkillRecord {
                    name: "beta".into(),
                    update_available: true,
                    ..Default::default()
                },
            ],
            profiles: vec![AgentProfileRecord {
                id: "agent1".into(),
                display_name: "Agent 1".into(),
                enabled: true,
                targetable: true,
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    app.wait_for("id:my-skills-search")?;
    app.wait_for("id:skills-content")?;
    app.wait_for("id:agent-filter-all")?;
    app.wait_for("id:agent-filter-agent1")?;
    app.wait_for("id:my-skills-sort-trigger")?;
    app.wait_for("id:my-skills-view")?;
    app.wait_for("id:my-skills-view-grid")?;
    app.wait_for("id:my-skills-view-list")?;
    app.wait_for("id:skill-card-alpha")?;
    app.wait_for("id:skill-card-subtitle-alpha")?;
    app.wait_for("id:skill-card-source-alpha")?;
    app.wait_for("id:skill-card-desc-alpha")?;
    app.wait_for("id:skill-slot-alpha-agent1")?;
    app.wait_for("id:skill-card-update-beta")?;
    app.wait_for("id:my-skills-refresh")?;
    app.wait_for("id:my-skills-import")?;
    Ok(())
}
