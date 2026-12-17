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
    pub(super) fn action_busy(&self, name: &str, cx: &App) -> bool {
        self.state.busy.contains(name)
            || self.jobs.as_ref().is_some_and(|j| j.read(cx).active(name))
    }

    pub(super) fn request_install(
        &mut self,
        skill: &MarketSkill,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.action_busy(&skill.name, cx) {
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
        .open(self.locale, self.mode, window, cx, move |page, cx| {
            page.toggle_install(&skill, cx)
        });
    }
    fn toggle_install(&mut self, skill: &MarketSkill, cx: &mut Context<Self>) {
        if self.action_busy(&skill.name, cx) {
            return;
        }
        let jobs = self.jobs.get_or_insert_with(|| cx.new(|_| Jobs::default()));
        let Some(ticket) = jobs.update(cx, |j, cx| {
            j.begin(Job::Install(skill.name.clone()), skill.installed, cx)
        }) else {
            return;
        };
        self.state.set_busy(&skill.name, true);
        cx.notify();
        if let Some(worker) = self.bridge.as_ref().and_then(|bridge| bridge.worker()) {
            let skill = skill.clone();
            let name = skill.name.clone();
            let install = !skill.installed;
            // 返回上级会释放发布者的仓库视图。保留到域层写入结果送达。
            let owner = cx.entity();
            crate::domain_task::run(
                cx,
                move || change_install(worker.as_ref(), &skill),
                move |page, outcome, cx| {
                    ticket.finish(cx);
                    page.finish_install(&name, install, outcome, cx);
                    drop(owner);
                },
            );
        } else if let Some(bridge) = &self.bridge {
            let result = change_install(bridge.as_ref(), skill);
            ticket.finish(cx);
            self.finish_install(&skill.name, !skill.installed, result, cx);
        } else {
            ticket.finish(cx);
            self.state.set_busy(&skill.name, false);
            self.note_install(&skill.name, !skill.installed, cx);
        }
    }

    fn note_install(&mut self, name: &str, installed: bool, cx: &mut Context<Self>) {
        self.state.note_installed(name, installed);
        if self.repository.is_some() {
            cx.emit(RepositoryChange::Installed {
                name: name.to_owned(),
                installed,
            });
        }
    }

    fn finish_install(
        &mut self,
        name: &str,
        install: bool,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.state.set_busy(name, false);
        match result {
            Ok(returned) => {
                for affected in install_affected_names(name, &returned) {
                    self.note_install(&affected, install, cx);
                }
                if let Some(bus) = &self.bus {
                    bus.update(cx, |_, cx| cx.emit(ShellEvent::SkillsChanged));
                }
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
