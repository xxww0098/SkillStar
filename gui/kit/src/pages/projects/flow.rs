//! 项目域操作及其结果处理。页面负责把耗时调用交给后台线程。
use super::bridge::{ProjectsBridge, SaveAndSyncResult};
use super::model::CopyRecord;
use crate::i18n::{self, Locale};
use crate::pages::projects::model::CopyStateTag;
use crate::pages::projects::state::ProjectsState;

/// registerFailed 无插值槽，整句接错误链。
pub fn failure_message(locale: Locale, key: &str, reason: &str) -> String {
    if key == "projects.registerFailed" {
        format!("{}\n{}", i18n::tf(locale, key, &[]), reason)
    } else {
        i18n::tf(locale, key, &[("err", reason)])
    }
}

/// `activate`（skillsList 回包后的同步段）。
pub fn activate(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    entry: &crate::pages::projects::model::ProjectEntry,
) -> Result<(), String> {
    let list = bridge.skills_list(&entry.name)?;
    state.activate_with_skills_list(entry.clone(), list);
    refresh_pending_plan(state, bridge);
    Ok(())
}

/// 选中项目的未过期 MCP 计划（可选桥）。
pub fn refresh_pending_plan(state: &mut ProjectsState, bridge: &dyn ProjectsBridge) {
    let Some(current) = state.selected.clone() else {
        state.pending_plan = None;
        state.plan_approving = false;
        state.plan_error = None;
        return;
    };
    state.plan_error = None;
    state.pending_plan = bridge.pending_project_skill_plan(&current.path);
}

/// 批准只对提交时的那一份计划生效。通知和状态变更都在窗口线程执行。
pub(super) fn finish_approval(
    state: &mut ProjectsState,
    result: Result<Option<super::model::ProjectPlanApprovalRecord>, String>,
    locale: Locale,
) -> bool {
    match result {
        Ok(Some(record)) => {
            let Some(plan) = state.pending_plan.as_mut() else {
                return false;
            };
            if plan.plan_id != record.plan_id || plan.plan_hash != record.plan_hash {
                return false;
            }
            plan.approved = true;
            plan.approval_source = Some(record.source);
            crate::events::toast(
                crate::pages::projects::strings::ptf(
                    locale,
                    "projects.plan.approveDone",
                    &[("id", &record.plan_id)],
                ),
                crate::events::ToastTone::Success,
            );
            true
        }
        Err(error) => {
            state.plan_error = Some(format!(
                "{}: {}",
                crate::pages::projects::strings::pt(locale, "projects.plan.approveFailed"),
                error
            ));
            false
        }
        Ok(None) => false,
    }
}

/// busy 门 → activate → refreshCopyStatus。
pub fn select_project(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    entry: &crate::pages::projects::model::ProjectEntry,
) -> Result<(), String> {
    if state.busy {
        return Ok(());
    }
    activate(state, bridge, entry)?;
    refresh_copy_status(state, bridge);
    Ok(())
}

/// `upkeep.rs refresh_copy_status` 的同步版：锁下观测 → 回填。
pub fn refresh_copy_status(state: &mut ProjectsState, bridge: &dyn ProjectsBridge) {
    let Some(current) = state.selected.clone() else {
        state.copy_records.clear();
        state.copy_loading = false;
        state.copy_error = None;
        return;
    };
    state.copy_loading = true;
    state.copy_error = None;
    match bridge.copy_status(&current.name) {
        Ok(snapshot) => state.apply_copy_status_snapshot(snapshot),
        Err(error) => {
            state.copy_loading = false;
            state.copy_error = Some(error);
        }
    }
}

/// `begin_mutation` → 跑 job → 成功清状态 / 失败落
/// `failure_message` 并刷新副本。
pub fn run_dialog_mutation<T>(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    locale: Locale,
    failure_key: &str,
    job: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    state.begin_mutation();
    state.status_message = Some(i18n::tf(locale, "projects.operationRunning", &[]));
    match job() {
        Ok(value) => {
            state.busy = false;
            state.status_message = None;
            state.status_is_error = false;
            Ok(value)
        }
        Err(error) => {
            let message = failure_message(locale, failure_key, &error);
            state.busy = false;
            state.status_is_error = true;
            state.status_message = Some(message.clone());
            refresh_copy_status(state, bridge);
            Err(message)
        }
    }
}

/// 注册 → 入列（同名替换）→ activate。
pub fn commit_register(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    locale: Locale,
    path: &str,
) -> Result<crate::pages::projects::model::ProjectEntry, String> {
    let entry = run_dialog_mutation(state, bridge, locale, "projects.registerFailed", || {
        bridge.register(path)
    })?;
    if let Some(existing) = state
        .projects
        .iter_mut()
        .find(|item| item.name == entry.name)
    {
        *existing = entry.clone();
    } else {
        state.projects.push(entry.clone());
    }
    activate(state, bridge, &entry)?;
    refresh_copy_status(state, bridge);
    Ok(entry)
}

/// 改路径 → 按名 refresh。
pub fn commit_update_path(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    locale: Locale,
    name: &str,
    path: &str,
) -> Result<(), String> {
    run_dialog_mutation(state, bridge, locale, "projects.pathFailed", || {
        bridge.update_path(name, path)
    })?;
    refresh(state, bridge, Some(name))
}

/// 移除 → 删掉行 → 若删的是选中项就激活首个剩余
/// （无剩余则 clear_selection）。
pub fn commit_remove(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    locale: Locale,
    name: &str,
) -> Result<(), String> {
    run_dialog_mutation(state, bridge, locale, "projects.removeFailed", || {
        bridge.remove(name)
    })?;
    state.projects.retain(|entry| entry.name != name);
    if state
        .selected
        .as_ref()
        .is_some_and(|entry| entry.name == name)
    {
        if let Some(first) = state.projects.first().cloned() {
            activate(state, bridge, &first)?;
            refresh_copy_status(state, bridge);
        } else {
            state.clear_selection();
        }
    }
    Ok(())
}

/// `mod.rs refresh`：重读注册表，按名字保选择（不存在则退回首项）。
pub fn refresh(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    prefer_name: Option<&str>,
) -> Result<(), String> {
    let snapshot = match bridge.registry() {
        Ok(snapshot) => snapshot,
        Err(error) => {
            state.ready = true;
            crate::events::toast(error.clone(), crate::events::ToastTone::Error);
            return Err(error);
        }
    };
    let target_name = prefer_name
        .map(str::to_string)
        .or_else(|| state.selected.as_ref().map(|entry| entry.name.clone()));
    state.apply_registry_snapshot(snapshot.clone());
    let next = target_name
        .and_then(|name| {
            snapshot
                .projects
                .iter()
                .find(|entry| entry.name == name)
                .cloned()
        })
        .or_else(|| snapshot.projects.first().cloned());
    let result = match next {
        Some(entry) => activate(state, bridge, &entry),
        None => {
            state.clear_selection();
            Ok(())
        }
    };
    if let Err(error) = &result {
        crate::events::toast(error.clone(), crate::events::ToastTone::Error);
    }
    refresh_copy_status(state, bridge);
    state.ready = true;
    result
}

/// 门 → beginMutation → bridge → 状态行 → 副本刷新。
pub fn save_and_sync(state: &mut ProjectsState, bridge: &dyn ProjectsBridge, locale: Locale) {
    if state.busy || (!state.dirty && !state.needs_deploy()) {
        return;
    }
    let Some(project) = state.selected.clone() else {
        return;
    };
    state.begin_mutation();
    let result = bridge.save_and_sync(&project.path, &state.agent_skills, &state.deploy_modes);
    finish_save(state, locale, result);
    refresh_copy_status(state, bridge);
}

pub(super) fn finish_save(
    state: &mut ProjectsState,
    locale: Locale,
    result: Result<SaveAndSyncResult, String>,
) {
    state.busy = false;
    match result {
        Ok(result) => {
            state.dirty = false;
            state.status_is_error = false;
            state.status_message = Some(i18n::tf(
                locale,
                "projects.deploySuccess",
                &[("count", &result.count.to_string())],
            ));
        }
        Err(error) => {
            state.status_is_error = true;
            state.status_message = Some(failure_message(locale, "projects.deployFailed", &error));
        }
    }
}

/// 成功看有无非 current 记录决定文案。
pub fn retry_copies(state: &mut ProjectsState, bridge: &dyn ProjectsBridge, locale: Locale) {
    if state.busy || state.dirty {
        return;
    }
    let Some(project) = state.selected.clone() else {
        return;
    };
    state.begin_mutation();
    state.copy_loading = true;
    finish_retry(state, locale, bridge.retry_copies(&project.name));
    refresh_copy_status(state, bridge);
}

pub(super) fn finish_retry(
    state: &mut ProjectsState,
    locale: Locale,
    result: Result<Vec<CopyRecord>, String>,
) {
    state.busy = false;
    state.copy_loading = false;
    match result {
        Ok(records) => {
            let pending = records
                .iter()
                .any(|record| record.state != CopyStateTag::Current);
            state.copy_error = None;
            state.copy_records = records;
            state.status_is_error = false;
            state.status_message = Some(i18n::tf(
                locale,
                if pending {
                    "projects.copiesNeedAttention"
                } else {
                    "projects.copiesCurrent"
                },
                &[],
            ));
        }
        Err(error) => {
            state.status_is_error = true;
            state.status_message = Some(failure_message(locale, "projects.retryFailed", &error));
        }
    }
}

/// 只清记录不动文件（busy/dirty/选中不许）。
pub fn forget_copy(
    state: &mut ProjectsState,
    bridge: &dyn ProjectsBridge,
    locale: Locale,
    project_name: &str,
    rel: &str,
    skill: &str,
) {
    if state.busy
        || state.dirty
        || state.selected.as_ref().map(|entry| entry.name.as_str()) != Some(project_name)
    {
        return;
    }
    state.begin_mutation();
    match bridge.forget_copy(project_name, rel, skill) {
        Ok(()) => {
            state.busy = false;
            state.dirty = false;
            state.status_is_error = false;
            state.status_message = Some(i18n::tf(locale, "projects.copyForgotten", &[]));
        }
        Err(error) => {
            state.busy = false;
            state.status_is_error = true;
            let message = failure_message(locale, "projects.forgetFailed", &error);
            state.status_message = Some(message.clone());
            crate::events::toast(message, crate::events::ToastTone::Error);
        }
    }
    refresh_copy_status(state, bridge);
}
