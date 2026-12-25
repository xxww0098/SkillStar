use super::*;
use crate::events::{ToastTone, toast};
use crate::pages::marketplace::read_side::install_affected_names;

fn change_install(bridge: &dyn MarketplaceBridge, skill: &MarketSkill) -> Result<String, String> {
    let source = skill.source.as_deref().unwrap_or_default();
    if skill.installed {
        bridge.uninstall_skill(source, &skill.name)
    } else {
        let url = if skill.git_url.trim().is_empty() {
            source
        } else {
            &skill.git_url
        };
        bridge.install_skill(url, &skill.name)
    }
}

impl MarketplacePage {
    pub(super) fn action_busy(&self, name: &str) -> bool {
        self.state.busy.contains(name) || self.jobs.borrow().active(name)
    }

    pub(super) fn request_install(&mut self, skill: &MarketSkill, cx: &Cx<Self>) {
        if self.action_busy(&skill.name) {
            return;
        }
        if !skill.installed {
            self.toggle_install(skill, cx);
            return;
        }
        let skill = skill.clone();
        crate::dialog::Confirm::uninstall(
            self.locale,
            crate::dialog::uninstall_title_named(self.locale, &skill.name),
        )
        .open(cx, move |page, cx| page.toggle_install(&skill, cx));
    }

    fn toggle_install(&mut self, skill: &MarketSkill, cx: &Cx<Self>) {
        if self.action_busy(&skill.name) {
            return;
        }
        let Some(ticket) =
            crate::pages::marketplace::progress::begin_job(&self.jobs, Job::Install(skill.name.clone()), skill.installed, cx)
        else {
            return;
        };
        self.state.set_busy(&skill.name, true);
        cx.notify();
        if let Some(worker) = self.bridge.as_ref().and_then(|bridge| bridge.worker()) {
            let skill = skill.clone();
            let name = skill.name.clone();
            let install = !skill.installed;
            // 返回上级不再销毁下钻板面（nsh 的板面页常驻），结果照常落回。
            crate::domain_task::run(
                cx,
                move || change_install(worker.as_ref(), &skill),
                move |page, outcome, cx| {
                    crate::pages::marketplace::progress::finish_job(&page.jobs, &ticket, cx);
                    page.finish_install(&name, install, outcome, cx);
                },
            );
        } else if let Some(bridge) = &self.bridge {
            let result = change_install(bridge.as_ref(), skill);
            crate::pages::marketplace::progress::finish_job(&self.jobs, &ticket, cx);
            self.finish_install(&skill.name, !skill.installed, result, cx);
        } else {
            crate::pages::marketplace::progress::finish_job(&self.jobs, &ticket, cx);
            self.state.set_busy(&skill.name, false);
            self.note_install(&skill.name, !skill.installed, cx);
        }
    }

    fn note_install(&mut self, name: &str, installed: bool, cx: &Cx<Self>) {
        self.state.note_installed(name, installed);
        if self.repository.is_some() {
            self.emit_repository_change(RepositoryChange::Installed {
                name: name.to_owned(),
                installed,
            });
        }
        cx.notify();
    }

    fn finish_install(
        &mut self,
        name: &str,
        install: bool,
        result: Result<String, String>,
        cx: &Cx<Self>,
    ) {
        self.state.set_busy(name, false);
        match result {
            Ok(returned) => {
                for affected in install_affected_names(name, &returned) {
                    self.note_install(&affected, install, cx);
                }
                cx.emit(crate::events::ShellEvent::SkillsChanged);
                let key = if install {
                    "marketplace.installedName"
                } else {
                    "marketplace.uninstalledName"
                };
                toast(mtf(self.locale, key, &[("name", name)]), ToastTone::Success);
            }
            Err(error) => {
                let key = if install {
                    "marketplace.installFailedDetail"
                } else {
                    "marketplace.uninstallFailedDetail"
                };
                toast(mtf(self.locale, key, &[("err", &error)]), ToastTone::Error);
            }
        }
        cx.notify();
    }
}
