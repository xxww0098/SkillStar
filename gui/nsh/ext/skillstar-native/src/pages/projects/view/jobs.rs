//! 对真实项目的检查和同步在域线程执行。检查期间的表单编辑归当前窗口。
use nsh_core::prelude::*;

use super::{ProjectsPage, PageCx};
use crate::{
    domain_task, events,
    pages::projects::{
        flow,
        model::{ProjectEntry, RegistrySnapshot},
    },
};

impl ProjectsPage {
    pub(in crate::pages::projects) fn set_page_active(&mut self, active: bool, cx: &PageCx) {
        self.page_active = active;
        if !active || self.state.busy || self.bridge.is_none() {
            return;
        }
        if !self.state.ready && self.state.projects.is_empty() {
            self.load_registry(cx);
            return;
        }
        if self.candidates_dirty {
            self.refresh_candidates(cx);
        }
        if self.selecting == Some(self.state.activation_token) {
            return;
        }
        if self.state.selected.is_none()
            && let Some(first) = self.state.projects.first().cloned()
        {
            self.choose_project(&first, cx);
            return;
        }
        self.check_copies(cx);
        if !self.state.plan_approving {
            self.reload_plan(cx);
        }
    }

    pub(super) fn reload_plan(&mut self, cx: &PageCx) {
        let (Some(entry), Some(bridge)) = (self.state.selected.clone(), self.bridge.clone()) else {
            return;
        };
        let epoch = self.state.begin_plan();
        let Some(worker) = bridge.worker() else {
            flow::refresh_pending_plan(&mut self.state, bridge.as_ref());
            cx.notify();
            return;
        };
        let path = entry.path.clone();
        domain_task::run(
            cx,
            move || Ok(worker.pending_project_skill_plan(&path)),
            move |page, result, _cx| {
                let state = &mut page.state;
                if !state.is_current_plan_epoch(epoch) || state.selected.as_ref() != Some(&entry) {
                    return;
                }
                match result {
                    Ok(plan) => {
                        state.pending_plan = plan;
                        state.plan_error = None;
                    }
                    Err(error) => {
                        state.pending_plan = None;
                        state.plan_error = Some(error.clone());
                        events::toast(error, events::ToastTone::Error);
                    }
                }
            },
        );
    }

    pub(in crate::pages::projects) fn approve_plan(&mut self, cx: &PageCx) {
        let (Some(plan), Some(bridge)) = (&self.state.pending_plan, self.bridge.clone()) else {
            return;
        };
        if self.state.busy || self.state.plan_approving || plan.approved {
            return;
        }
        let (id, hash) = (plan.plan_id.clone(), plan.plan_hash.clone());
        let epoch = self.state.begin_plan();
        self.state.plan_approving = true;
        self.state.plan_error = None;
        let apply = move |page: &mut Self, result, cx: &PageCx| {
            if !page.state.is_current_plan_epoch(epoch) {
                return;
            }
            page.state.plan_approving = false;
            if flow::finish_approval(&mut page.state, result, page.locale) {
                page.reload_plan(cx);
            }
            cx.notify();
        };
        if let Some(worker) = bridge.worker() {
            domain_task::run(
                cx,
                move || worker.approve_project_skill_plan(&id, &hash).transpose(),
                apply,
            );
        } else {
            apply(
                self,
                bridge.approve_project_skill_plan(&id, &hash).transpose(),
                cx,
            );
        }
    }

    pub(crate) fn refresh_candidates(&mut self, cx: &PageCx) {
        if !self.page_active || !self.state.ready {
            self.candidates_dirty = true;
            return;
        }
        self.candidates_dirty = false;
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.candidates_epoch = self.candidates_epoch.wrapping_add(1);
        let epoch = self.candidates_epoch;
        let apply = move |page: &mut Self, result: Result<RegistrySnapshot, String>, cx: &PageCx| {
            if page.candidates_epoch != epoch {
                return;
            }
            match result {
                Ok(snapshot) => {
                    page.state.profiles = snapshot.profiles;
                    page.state.hub_skills = snapshot.hub_skills;
                    cx.notify();
                }
                Err(message) => events::toast(message, events::ToastTone::Error),
            }
        };
        if let Some(worker) = bridge.worker() {
            domain_task::run(cx, move || worker.registry(), apply);
        } else {
            apply(self, bridge.registry(), cx);
        }
    }

    pub(in crate::pages::projects) fn check_copies(&mut self, cx: &PageCx) {
        if self.state.busy || self.state.copy_loading {
            return;
        }
        let (Some(project), Some(bridge)) = (self.state.selected.clone(), self.bridge.clone())
        else {
            return;
        };
        let Some(worker) = bridge.worker() else {
            flow::refresh_copy_status(&mut self.state, bridge.as_ref());
            cx.notify();
            return;
        };
        let epoch = self.state.begin_copy_status();
        self.state.copy_loading = true;
        self.state.copy_error = None;
        self.delay_check(epoch, cx);
        domain_task::run(
            cx,
            move || worker.copy_status(&project.name),
            move |page, result, _cx| {
                if !page.state.is_current_copy_epoch(epoch) {
                    return;
                }
                page.probe_visible = false;
                page.state.copy_loading = false;
                match result {
                    Ok(snapshot) => page.state.apply_copy_status_snapshot(snapshot),
                    Err(error) => page.state.copy_error = Some(error),
                }
            },
        );
    }

    /// 副本检查超过一小会儿才亮出「正在检查」：免得读得快时闪一下。
    fn delay_check(&mut self, epoch: u64, cx: &PageCx) {
        self.probe_visible = false;
        cx.spawn_with(|cx| async move {
            timer(std::time::Duration::from_millis(300)).await;
            cx.update(|page| {
                if page.state.is_current_copy_epoch(epoch) && page.state.copy_loading {
                    page.probe_visible = true;
                    cx.notify();
                }
            });
        });
    }

    pub(in crate::pages::projects) fn retry_copies(&mut self, cx: &PageCx) {
        if self.state.mutation_blocked()
            || self.state.copy_loading
            || self.state.copy_records.is_empty()
        {
            return;
        }
        let (Some(project), Some(bridge)) = (&self.state.selected, &self.bridge) else {
            return;
        };
        let Some(worker) = bridge.worker() else {
            flow::retry_copies(&mut self.state, bridge.as_ref(), self.locale);
            cx.notify();
            return;
        };
        let name = project.name.clone();
        self.state.begin_mutation();
        self.state.copy_loading = true;
        self.delay_check(self.state.copy_epoch, cx);
        domain_task::run(
            cx,
            move || worker.retry_copies(&name),
            |page, result, cx| {
                flow::finish_retry(&mut page.state, page.locale, result);
                page.check_copies(cx);
            },
        );
    }

    pub(in crate::pages::projects) fn save_project(&mut self, cx: &PageCx) {
        if self.state.busy || !self.state.can_apply() {
            return;
        }
        let (Some(project), Some(bridge)) = (&self.state.selected, &self.bridge) else {
            return;
        };
        let Some(worker) = bridge.worker() else {
            flow::save_and_sync(&mut self.state, bridge.as_ref(), self.locale);
            cx.notify();
            return;
        };
        let path = project.path.clone();
        let agents = self.state.agent_skills.clone();
        let modes = self.state.deploy_modes.clone();
        self.state.begin_mutation();
        self.probe_visible = false;
        domain_task::run(
            cx,
            move || worker.save_and_sync(&path, &agents, &modes),
            |page, result, cx| {
                flow::finish_save(&mut page.state, page.locale, result);
                page.check_copies(cx);
            },
        );
    }

    pub(in crate::pages::projects) fn choose_project(&mut self, entry: &ProjectEntry, cx: &PageCx) {
        if self.state.busy {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            self.state.selected = Some(entry.clone());
            cx.notify();
            return;
        };
        let token = self.state.begin_activation();
        self.probe_visible = false;
        self.state.copy_loading = false;
        let Some(worker) = bridge.worker() else {
            if let Err(error) = flow::select_project(&mut self.state, bridge.as_ref(), entry) {
                events::toast(error, events::ToastTone::Error);
            }
            cx.notify();
            return;
        };
        let entry = entry.clone();
        self.selecting = Some(token);
        // 读取不占用保存锁。用户可以继续点选，只接受最后一次选择的结果。
        domain_task::run(
            cx,
            move || worker.skills_list(&entry.name).map(|list| (entry, list)),
            move |page, outcome, cx| {
                if page.selecting == Some(token) {
                    page.selecting = None;
                }
                if !page.state.is_current_activation(token) {
                    return;
                }
                match outcome {
                    Ok((entry, list)) => {
                        page.state.activate_with_skills_list(entry, list);
                        page.reload_plan(cx);
                        page.check_copies(cx);
                    }
                    Err(error) => events::toast(error, events::ToastTone::Error),
                }
            },
        );
    }
}
