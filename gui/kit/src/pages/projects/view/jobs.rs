//! 对真实项目的检查和同步在域线程执行。检查期间的表单编辑归当前窗口。
use super::*;

impl ProjectsPage {
    pub(crate) fn set_page_active(&mut self, active: bool, cx: &mut Context<Self>) {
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
        if self.state.selected.is_none() {
            if let Some(first) = self.state.projects.first().cloned() {
                self.choose_project(&first, cx);
            }
            return;
        }
        self.check_copies(cx);
        if !self.state.plan_approving {
            self.reload_plan(cx);
        }
    }

    fn reload_plan(&mut self, cx: &mut Context<Self>) {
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
        crate::domain_task::run(
            cx,
            move || Ok(worker.pending_project_skill_plan(&path)),
            move |page, result, _| {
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
                        crate::events::toast(error, crate::events::ToastTone::Error);
                    }
                }
            },
        );
    }

    pub(in crate::pages::projects) fn approve_plan(&mut self, cx: &mut Context<Self>) {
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
        let apply = move |page: &mut Self, result, cx: &mut Context<Self>| {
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
            crate::domain_task::run(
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

    pub(crate) fn refresh_candidates(&mut self, cx: &mut Context<Self>) {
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
        let apply = move |page: &mut Self,
                          result: Result<super::super::model::RegistrySnapshot, String>,
                          cx: &mut Context<Self>| {
            if page.candidates_epoch != epoch {
                return;
            }
            match result {
                Ok(snapshot) => {
                    page.state.profiles = snapshot.profiles;
                    page.state.hub_skills = snapshot.hub_skills;
                    cx.notify();
                }
                Err(message) => crate::events::toast(message, crate::events::ToastTone::Error),
            }
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || worker.registry(), apply);
        } else {
            apply(self, bridge.registry(), cx);
        }
    }

    pub(in crate::pages::projects) fn check_copies(&mut self, cx: &mut Context<Self>) {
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
        crate::domain_task::run(
            cx,
            move || worker.copy_status(&project.name),
            move |p, result, _| {
                if !p.state.is_current_copy_epoch(epoch) {
                    return;
                }
                p.probe_visible = false;
                p.state.copy_loading = false;
                match result {
                    Ok(snapshot) => p.state.apply_copy_status_snapshot(snapshot),
                    Err(error) => p.state.copy_error = Some(error),
                }
            },
        );
    }

    fn delay_check(&mut self, epoch: u64, cx: &mut Context<Self>) {
        self.probe_visible = false;
        cx.spawn(async move |p, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            if let Some(p) = p.upgrade() {
                p.update(cx, |page, cx| {
                    if page.state.is_current_copy_epoch(epoch) && page.state.copy_loading {
                        page.probe_visible = true;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(in crate::pages::projects) fn retry_copies(&mut self, cx: &mut Context<Self>) {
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
        crate::domain_task::run(
            cx,
            move || worker.retry_copies(&name),
            |page, result, cx| {
                flow::finish_retry(&mut page.state, page.locale, result);
                page.check_copies(cx);
            },
        );
    }

    pub(in crate::pages::projects) fn save_project(&mut self, cx: &mut Context<Self>) {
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
        crate::domain_task::run(
            cx,
            move || worker.save_and_sync(&path, &agents, &modes),
            |page, result, cx| {
                flow::finish_save(&mut page.state, page.locale, result);
                page.check_copies(cx);
            },
        );
    }

    pub(in crate::pages::projects) fn choose_project(
        &mut self,
        entry: &ProjectEntry,
        cx: &mut Context<Self>,
    ) {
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
                crate::events::toast(error, crate::events::ToastTone::Error);
            }
            cx.notify();
            return;
        };
        let entry = entry.clone();
        self.selecting = Some(token);
        // 读取不占用保存锁。用户可以继续点选，只接受最后一次选择的结果。
        crate::domain_task::run(
            cx,
            move || worker.skills_list(&entry.name).map(|list| (entry, list)),
            move |p, outcome, cx| {
                if p.selecting == Some(token) {
                    p.selecting = None;
                }
                if !p.state.is_current_activation(token) {
                    return;
                }
                match outcome {
                    Ok((entry, list)) => {
                        p.state.activate_with_skills_list(entry, list);
                        p.reload_plan(cx);
                        p.check_copies(cx);
                    }
                    Err(e) => crate::events::toast(e, crate::events::ToastTone::Error),
                }
            },
        );
    }
}
