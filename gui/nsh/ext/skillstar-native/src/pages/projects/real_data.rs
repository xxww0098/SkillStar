//! 首次打开项目页才读取注册表。离开页面后保留编辑状态。
use super::{ProjectsPage, view::PageCx};
use crate::{domain_task, events, pages::projects::model::RegistrySnapshot};

impl ProjectsPage {
    pub(super) fn load_registry(&mut self, cx: &PageCx) {
        if self.registry_loading {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.registry_loading = true;
        self.candidates_dirty = false;
        if let Some(worker) = bridge.worker() {
            domain_task::run(cx, move || worker.registry(), Self::finish_registry);
        } else {
            self.finish_registry(bridge.registry(), cx);
        }
    }

    fn finish_registry(&mut self, result: Result<RegistrySnapshot, String>, cx: &PageCx) {
        self.registry_loading = false;
        self.state_mut().ready = true;
        match result {
            Ok(snapshot) => {
                self.state_mut().apply_registry_snapshot(snapshot);
                if self.candidates_dirty && self.page_active {
                    self.refresh_candidates(cx);
                }
                if let Some(first) = self.state().projects.first().cloned() {
                    self.choose_project(&first, cx);
                }
            }
            Err(error) => events::toast(error, events::ToastTone::Error),
        }
        cx.notify();
    }
}
