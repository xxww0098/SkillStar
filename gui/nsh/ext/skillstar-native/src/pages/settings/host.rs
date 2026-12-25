//! 设置页交给壳的那一面（[`PageHost`]）：壳的设置弹窗挂它的视图；「关于」菜单、
//! `/` 聚焦搜索、Esc 先收模型菜单，以及更新通道（暂存安装包、换包重启）都从这里
//! 交出去。

use nsh_core::prelude::*;

use crate::i18n::Locale;
use crate::page::Cx;
use crate::shell::{Modal, PageHost, UpdateInstaller};

use super::view::{PageCx, SettingsPage};

/// 设置页在壳上的那一位。
pub(crate) struct SettingsHost(PageCx);

impl SettingsHost {
    /// 壳里的设置页：首屏读落盘的设置，装上真桥（存储/代理/翻译/关于的域 API 都
    /// 走阻塞线程）。
    pub(crate) fn new() -> Self {
        let page = Cx::live(SettingsPage::in_shell());
        page.update(|page| {
            page.set_bridge(super::bridge::real_bridge());
            page.agent_loads.live = true;
        });
        Self::with(page)
    }

    /// 已经建好的页面（单测装假桥）。
    pub(crate) fn with(page: PageCx) -> Self {
        Self(page)
    }

    fn page(&self) -> &PageCx {
        &self.0
    }
}

impl PageHost for SettingsHost {
    fn view(&self) -> AnyElement {
        self.page().view_mut(super::view::root)
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.0.dirty_signal()
    }

    fn sync_locale(&self, locale: Locale) {
        self.0.update(|page| page.locale = locale);
        self.0.notify();
    }

    /// 壳把自己那份偏好给设置页：侧栏改了画布（或别的页面存了偏好）时，
    /// 页面的副本跟着对齐。
    fn prefs_changed(&self, prefs: &crate::gui_prefs::GuiPrefs) {
        self.0.update(|page| {
            page.state.prefs = super::settings_state::PrefsDto {
                language: prefs.language.clone(),
                background_style: prefs.background_style.clone(),
                background_run: prefs.background_run,
                tray_quota_enabled: prefs.tray_quota_enabled,
                dock_icon: prefs.dock_icon,
            };
            page.locale = crate::i18n::normalize_locale(&prefs.language);
        });
        self.0.notify();
    }

    /// 设置弹窗开着就有这一页：语言跟着壳走，顶栏高度按刻度。
    fn modal(&self) -> Modal {
        // 设置页自己的小菜单（代理类型、模型列表）是页面内容，不是压窗的弹窗。
        Modal::None
    }

    /// Esc 的次序：页面里开着的模型菜单先收（代理的类型下拉是 popover，Esc
    /// 由它自己吃掉，到不了这里）。
    fn key(&self, key: &str, _shift: bool) -> bool {
        if key != "escape" {
            return false;
        }
        if self.0.update(SettingsPage::escape_consumed) {
            self.0.notify();
            return true;
        }
        false
    }

    /// 设置弹窗里的 `/`：把键盘焦点交给分区检索框。
    fn focus_search(&self) {
        self.0.update(|page| page.focus_search = true);
        self.0.notify();
    }

    /// 应用菜单的「关于」：壳先开设置弹窗，这里落到「关于」那一节。
    fn show_about(&self) {
        self.0.update(SettingsPage::show_about);
        self.0.notify();
    }

    /// 关于页背后的更新通道：暂存安装包，等这个进程退出后换包重启。
    fn update_installer(&self) -> Option<Box<dyn UpdateInstaller + Send>> {
        Some(Box::new(RealInstaller))
    }
}

/// 真更新通道：`ss_core::infra::release_update::prepare_restart`。
struct RealInstaller;

impl UpdateInstaller for RealInstaller {
    fn prepare_restart(&self, current_version: &str) -> Result<(), String> {
        ss_core::infra::release_update::prepare_restart(current_version)
            .map_err(|error| format!("{error:#}"))
    }
}
