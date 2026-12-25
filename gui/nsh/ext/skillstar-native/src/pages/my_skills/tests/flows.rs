//! 页面级的纯逻辑用例：落定的更新卡与批次门（Kit 的 update_jobs 用例）、阅读器对
//! 迟到回包的代际丢弃（Kit 的 residual_page 用例）、发布报告的动作按钮，和跨页
//! 订阅的补读。
//!
//! 页面状态里带着要看 reactive 上下文才建得出的滚动记忆（`BoardScroll`），所以
//! 碰页面的用例都走引擎线程的 [`Steps`]，不建纯线程的页面。

use ss_skills::update::SettledUpdate;

use super::{
    install_shell_subscriptions, open,
    reader::{open_reader, reader_state},
};
use crate::{
    events::{
        ToastRequest, subscribe_notify, subscribe_shell_event, unsubscribe_notify,
        unsubscribe_shell_event,
    },
    pages::my_skills::{
        residual_actions::MySkillsResidualActions,
        updates::UpdateReport,
        filters::SkillRecord,
        skill_reader_state::ReaderPhase,
        updates::{
            UpstreamProblemKind, can_arm_batch, effective_upstream_problem,
            show_skill_update_action,
        },
    },
    test_support::Steps,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

use super::open_with_state;

/// 提示落到监听器里留下的两条事实：钉住、带动作。
type NoticeFactSlot = Rc<RefCell<Option<(bool, Option<crate::events::ToastAction>)>>>;

/// 落定的更新只折掉批次里的对应名字、不解锁批次；更新按钮和问题牌跟着即时结果走。
#[test]
fn settled_cards_do_not_reorder_or_unlock_the_active_batch() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, |page, _cx| {
        page.state.skills = ["a", "b", "c", "d"]
            .into_iter()
            .map(|name| SkillRecord {
                name: name.into(),
                update_available: true,
                ..Default::default()
            })
            .collect();
        page.state.updating_batch = page.state.skills.iter().map(|s| s.name.clone()).collect();
        page.state.busy = Some("update_all".into());
        assert!(page.settle_update("b".into(), SettledUpdate::Updated));
        assert!(page.settle_update("c".into(), SettledUpdate::Removed));
        assert!(page.settle_update("a".into(), SettledUpdate::Unchanged));
        assert!(!page.settle_update("b".into(), SettledUpdate::Unchanged));
        assert!(!page.settle_update("other".into(), SettledUpdate::Removed));
        let state = &page.state;
        let results = Some(&state.settled_updates);
        assert!(show_skill_update_action(&state.skills[0], results));
        assert!(!show_skill_update_action(&state.skills[1], results));
        assert_eq!(
            effective_upstream_problem(&state.skills[2], results),
            Some(UpstreamProblemKind::Removed)
        );
        assert!(!can_arm_batch(&["a".into()], state.busy.as_deref()));
        assert_eq!(state.updating_batch.iter().collect::<Vec<_>>(), ["d"]);
    });
}

/// 项目副本失败的提示带着「去项目页处理」的动作，按下发布 `SelectPage(Projects)`
/// （Kit 用壳的总线验证；nsh 直接对事件通道）。动作与日志都留在引擎线程上
/// （`Rc`），过线程的什么也不用带。
#[test]
fn project_failure_action_publishes_select_projects() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, |page, _cx| {
        let slot: NoticeFactSlot = Rc::new(RefCell::new(None));
        let captured = slot.clone();
        let notice_listener = subscribe_notify(Rc::new(move |notice: &ToastRequest| {
            *captured.borrow_mut() = Some((notice.pinned, notice.action.clone()));
        }));
        let pages: Rc<RefCell<Vec<crate::nav::PageId>>> = Rc::new(RefCell::new(Vec::new()));
        let captured_pages = pages.clone();
        let page_listener = subscribe_shell_event(Rc::new(move |event| {
            if let crate::events::ShellEvent::SelectPage(page) = event {
                captured_pages.borrow_mut().push(*page);
            }
        }));
        page.show_update_report(&UpdateReport {
            project_failures: vec!["project".into()],
            ..Default::default()
        });
        let (pinned, action) = slot
            .borrow_mut()
            .take()
            .expect("the notice pins itself and carries the action");
        assert!(pinned);
        let action = action.expect("the notice carries the action");
        (action.run)();
        unsubscribe_notify(notice_listener);
        unsubscribe_shell_event(page_listener);
        assert_eq!(
            pages.borrow().as_slice(),
            &[crate::nav::PageId::Projects][..]
        );
    });
}

/// 同一技能重试或关掉阅读器之后，迟到的读回包不许落上（Kit 的 residual_page 用例）。
#[test]
fn reader_ignores_late_results_after_retry_or_close() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, |page, cx| {
        page.run_open_skill_reader("same", cx);
        let first = page.reader_epoch;
        page.run_open_skill_reader("same", cx);
        let retry = page.reader_epoch;
        page.apply_read(first, Err("stale".into()), cx);
        assert_eq!(page.reader_phase, ReaderPhase::Loading);
        page.apply_read(retry, Ok("current".into()), cx);
        assert_eq!(page.reader_phase.markdown(), "current");
        page.close_reader(cx);
        page.apply_read(retry, Ok("stale".into()), cx);
        assert_eq!(page.reader_phase, ReaderPhase::Loading);
        assert!(page.reader_open.is_none());
    });
}

/// 跨页订阅（`install_shell_subscriptions`）装上后，`SkillsChanged` 会带着
/// `check_after_reload` 补读一次库（Kit 壳的事件处理搬到页面侧后的同款行为）。
#[test]
fn the_skills_changed_event_marks_the_library_for_a_reload() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, |_page, cx| install_shell_subscriptions(cx));
    steps.step(&mut app, |page, _cx| {
        assert!(!page.check_after_reload);
        crate::events::publish_shell_event(crate::events::ShellEvent::SkillsChanged);
    });
    // 没装桥的页面 `reload_after_import` 不动库（`dispatch_action` 早退），但壳
    // 同款地记下了「回头要排一次更新检查」。
    steps.until(&mut app, "the deferred subscription ran", |page| {
        page.check_after_reload.then_some(())
    });
}

/// Kit 壳的 `agents_changed`：设置里改了智能体注册表，技能页重读档案、清掉已经不在册
/// （或停用）的智能体筛选，再当一次「技能库变了」；还在册、开着的筛选留着。
#[test]
fn an_agents_change_rereads_profiles_and_clears_a_stale_agent_filter() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, |_page, cx| install_shell_subscriptions(cx));
    let enabled = super::super::real_data::load_profiles()
        .into_iter()
        .find(|profile| profile.enabled)
        .map(|profile| profile.id);
    steps.step(&mut app, |page, _cx| {
        page.state.agent_filter = Some("not-a-registered-agent".into());
        crate::events::publish_shell_event(crate::events::ShellEvent::AgentsChanged);
    });
    let profiles = steps.until(&mut app, "the registry change ran", |page| {
        (page.check_after_reload && page.state.agent_filter.is_none())
            .then_some(page.state.profiles.len())
    });
    assert_eq!(
        profiles,
        super::super::real_data::load_profiles().len(),
        "the profiles are reread from the registry"
    );
    let Some(id) = enabled else {
        // 这台机器的注册表里没有开着的智能体：筛选留下的一半无从验起。
        return;
    };
    steps.step(&mut app, move |page, _cx| {
        page.state.agent_filter = Some(id);
        page.check_after_reload = false;
        crate::events::publish_shell_event(crate::events::ShellEvent::AgentsChanged);
    });
    steps.until(&mut app, "the live filter survived", |page| {
        (page.check_after_reload && page.state.agent_filter.is_some()).then_some(())
    });
}

/// 翻译配置变了：开着的阅读器丢掉旧译文重来（`reader_epoch` 前进，在飞的旧回包作废）。
/// Kit 的壳盯着设置页的 `translation_revision` 调 `prepare_reader`。
#[test]
fn a_translation_change_prepares_the_open_reader_again() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, reader_state());
    open_reader(&steps, &mut app, "# hi", |page| {
        page.residual_actions = Some(Rc::new(super::residual::fixtures::FakeResidual::default())
            as Rc<dyn MySkillsResidualActions>);
    });
    steps.step(&mut app, |_page, cx| install_shell_subscriptions(cx));
    let before = steps.step(&mut app, |page, _cx| page.reader_epoch);
    steps.step(&mut app, |_page, _cx| {
        crate::events::publish_shell_event(crate::events::ShellEvent::TranslationPrefsChanged);
    });
    steps.until(&mut app, "the reader prepared again", move |page| {
        (page.reader_epoch == before + 1).then_some(())
    });
}
