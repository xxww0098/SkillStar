//! 设置页的「真动作」——把 on_press 的本地状态变更接到 [`SettingsBridge`] 的
//! 保存 API。先改页面状态（界面立刻生效），再写盘；写盘失败发一条错误 toast，
//! 不回滚本地状态。没注入桥（纯单测）时只改本地状态。界面偏好存好之后发
//! [`crate::events::ShellEvent::PrefsChanged`]：壳跟着换语言、主题、Dock 和托盘。

pub(super) mod agents;
pub(super) mod storage;

use nsh_core::prelude::*;

use crate::events::{ShellEvent, ToastTone, toast};
use crate::i18n;
use crate::pages::settings::about_state::UpdateState;
use crate::pages::settings::bridge::{SettingsBridge, update_state_of};
use crate::pages::settings::gh_mirror_state::mirror_order;
use crate::pages::settings::settings_state::{ProxyDto, ProxyPatch, ProxyScheme, commit_proxy};
use crate::pages::settings::view::{PageCx, SettingsPage};

fn report_save_error(error: String) {
    toast(error, ToastTone::Error);
}

/// 存好的界面偏好发给壳（换语言、主题、Dock 与托盘的下一轮同步都读它）。
fn notify_prefs_changed(page: &SettingsPage) {
    let prefs = &page.state.prefs;
    crate::events::publish_shell_event(ShellEvent::PrefsChanged(crate::gui_prefs::GuiPrefs {
        language: prefs.language.clone(),
        background_style: prefs.background_style.clone(),
        background_run: prefs.background_run,
        tray_quota_enabled: prefs.tray_quota_enabled,
        dock_icon: prefs.dock_icon,
    }));
}

impl SettingsPage {
    /// 翻译配置变了（开关、接口、模型、密钥）：计数加一，并告诉留着译文的页面丢掉重来
    /// （技能阅读器、市场卡面与详情）。Kit 的壳盯着这个计数去调各页的重置；nsh 页面之间
    /// 不互相 import，各页自己订阅 `TranslationPrefsChanged`。
    pub(super) fn touch_translation(&mut self) {
        self.translation_revision = self.translation_revision.wrapping_add(1);
        crate::events::publish_shell_event(ShellEvent::TranslationPrefsChanged);
    }

    /// 智能体注册表变了（增删、启停、部署、链接）：技能页重读档案，卡面上的「装在哪些
    /// 智能体上」跟着变。Kit 的壳同样盯着 `agent_revision`，处理完再发一次 `SkillsChanged`。
    pub(super) fn touch_agents(&mut self) {
        self.agent_revision = self.agent_revision.wrapping_add(1);
        crate::events::publish_shell_event(ShellEvent::AgentsChanged);
    }
}

/// 界面语言（ui-lang-zh-CN / ui-lang-en）：写 gui_prefs.json 并同步本页 locale。
pub fn set_language(page: &mut SettingsPage, language: &str) {
    page.state.prefs.language = language.to_string();
    page.locale = i18n::normalize_locale(language);
    if let Some(bridge) = page.bridge.clone()
        && let Err(error) = bridge.save_prefs(&page.state.prefs)
    {
        report_save_error(error);
    }
    notify_prefs_changed(page);
}

/// 背景样式（appearance-paper / appearance-current）：写 gui_prefs.json；壳把
/// 全局主题信号切过去，页面跟着重画。
pub fn set_background_style(page: &mut SettingsPage, style: &str) {
    page.state.prefs.background_style = style.to_string();
    if let Some(bridge) = page.bridge.clone()
        && let Err(error) = bridge.save_prefs(&page.state.prefs)
    {
        report_save_error(error);
    }
    notify_prefs_changed(page);
}

/// 后台运行开关（bg-run-toggle）。
pub fn set_background_run(page: &mut SettingsPage, enabled: bool) {
    page.state.prefs.background_run = enabled;
    if let Some(bridge) = page.bridge.clone()
        && let Err(error) = bridge.save_prefs(&page.state.prefs)
    {
        report_save_error(error);
    }
    notify_prefs_changed(page);
}

/// 托盘额度开关（tray-quota-toggle）：写 gui_prefs.json 的 tray_quota_enabled。
pub fn set_tray_quota_enabled(page: &mut SettingsPage, enabled: bool) {
    page.state.prefs.tray_quota_enabled = enabled;
    if let Some(bridge) = page.bridge.clone()
        && let Err(error) = bridge.save_tray_quota_enabled(enabled)
    {
        report_save_error(error);
    }
    notify_prefs_changed(page);
}

/// Dock 图标开关（dock-icon-toggle）：写 gui_prefs.json 的 dock_icon；壳在下一轮
/// 同步里换激活策略，不必重启。
#[cfg(target_os = "macos")]
pub fn set_dock_icon(page: &mut SettingsPage, enabled: bool) {
    page.state.prefs.dock_icon = enabled;
    if let Some(bridge) = page.bridge.clone()
        && let Err(error) = bridge.save_prefs(&page.state.prefs)
    {
        report_save_error(error);
    }
    notify_prefs_changed(page);
}

/// 技能更新模式（skill-update-mode-manual / skill-update-mode-auto）。
pub fn set_skill_updates_auto_update(page: &mut SettingsPage, auto_update: bool) {
    page.state.skill_updates.auto_update = auto_update;
    if let Some(bridge) = page.bridge.clone()
        && let Err(error) = bridge.save_skill_updates(&page.state.skill_updates)
    {
        report_save_error(error);
    }
}

/// 技能更新频率（skill-update-interval-*）。
pub fn set_skill_updates_interval(page: &mut SettingsPage, minutes: f64) {
    page.state.skill_updates.interval_minutes = minutes;
    if let Some(bridge) = page.bridge.clone()
        && let Err(error) = bridge.save_skill_updates(&page.state.skill_updates)
    {
        report_save_error(error);
    }
}

/// 翻译描述开关（tran-descriptions）。
pub fn toggle_translation_descriptions(page: &mut SettingsPage) {
    page.state.translation.translate_descriptions = !page.state.translation.translate_descriptions;
    save_translation(page);
}

/// 翻译 SKILL.md 开关（tran-skill-md）。
pub fn toggle_translation_skill_md(page: &mut SettingsPage) {
    page.state.translation.translate_skill_md = !page.state.translation.translate_skill_md;
    save_translation(page);
}

pub(super) fn save_translation(page: &mut SettingsPage) {
    // 有桥写盘；写失败不进 revision（页面上的草稿还是旧的）。没桥（单测）
    // 也进 revision：revision 守的是按接口拉模型的轮次，不关落盘。
    if let Some(bridge) = page.bridge.as_ref()
        && let Err(error) = bridge.save_translation(&page.state.translation)
    {
        report_save_error(error);
        return;
    }
    page.touch_translation();
}

/// 代理类型选择（proxy-type-*）：走 `commit_proxy` 的纯计算半边再写 proxy.json。
pub fn set_proxy_type(page: &mut SettingsPage, scheme: ProxyScheme) {
    let next = commit_proxy(
        &page.state.proxy,
        &page.state.proxy_form,
        ProxyPatch {
            enabled: None,
            proxy_type: Some(scheme),
        },
    );
    finish_proxy(page, next);
}

/// 代理总开关（proxy-enabled）。
pub fn set_proxy_enabled(page: &mut SettingsPage, enabled: bool) {
    let next = commit_proxy(
        &page.state.proxy,
        &page.state.proxy_form,
        ProxyPatch {
            enabled: Some(enabled),
            proxy_type: None,
        },
    );
    finish_proxy(page, next);
}

fn finish_proxy(page: &mut SettingsPage, next: ProxyDto) {
    page.state.proxy = next.clone();
    page.state.proxy_type_open = false;
    if let Some(bridge) = &page.bridge {
        page.state.proxy_status = Some(match bridge.save_proxy(&next) {
            Ok(()) => i18n::t(page.locale, "common.saved").to_owned(),
            Err(error) => i18n::tf(page.locale, "settings.connectionFailed", &[("error", &error)]),
        });
    }
}

/// 开关、收起、选中、拖动和输入提交都按当前顺序与地址保存。
pub fn save_mirror_config(page: &mut SettingsPage) {
    if page.state.edit_field.as_deref() == Some("gh-custom-url") {
        page.state.mirror_custom_url = page.state.edit_draft.trim().to_owned();
        page.state.edit_field = None;
        page.state.edit_draft.clear();
    }
    let order = mirror_order(&page.state.mirror_config, &page.state.mirror_presets);
    page.state.mirror_config = crate::pages::settings::gh_mirror_state::next_mirror_config(
        &page.state.mirror_config,
        &order,
        &page.state.mirror_custom_url,
    );
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    page.state.mirror_status = Some(match bridge.save_mirror_config(&page.state.mirror_config) {
        Ok(()) => i18n::t(page.locale, "common.saved").to_string(),
        Err(error) => i18n::tf(page.locale, "settings.connectionFailed", &[("error", &error)]),
    });
}

// ── 存储 / 技能修复 / 关于 / 网络诊断 / 翻译 LLM / 镜像测速 ────────────

/// 一个文件作业：桥带 worker 时阻塞线程上跑、结果回到页面；不带就当场跑完。
/// [`crate::domain_task::run`] 的形状加了「没桥就不跑」。
pub(super) fn file_job<T: Send + 'static>(
    page: &mut SettingsPage,
    cx: &PageCx,
    work: impl FnOnce(&dyn SettingsBridge) -> Result<T, String> + Send + 'static,
    finish: impl FnOnce(&mut SettingsPage, Result<T, String>, &PageCx) + 'static,
) {
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.worker() {
        Some(worker) => crate::domain_task::run(
            cx,
            move || work(worker.as_ref()),
            move |page, result, cx| finish(page, result, cx),
        ),
        None => {
            finish(page, work(bridge.as_ref()), cx);
            cx.notify();
        }
    }
}

pub(super) fn reveal_path(path: &str) {
    if path.is_empty() {
        return;
    }
    // 只是打开文件管理器的便利入口：打不开不影响页面状态，丢掉即可。
    ss_core::infra::fs_ops::open_in_file_manager(std::path::Path::new(path)).ok();
}

/// storage-open-*：在系统文件管理器中打开该目录。
pub fn open_storage_folder(page: &mut SettingsPage, folder: &str) {
    let Some(storage) = page.state.storage.as_ref() else {
        return;
    };
    let path = match folder {
        "hub" => &storage.hub_path,
        "cache" => &storage.cache_path,
        "local" => &storage.local_path,
        "config" => &storage.config_path,
        "history" if storage.skills_data_path.is_empty() => &storage.config_path,
        "history" => &storage.skills_data_path,
        _ => return,
    };
    reveal_path(path);
}

/// backup-reveal-*：打开某份备份所在目录。
pub fn reveal_backup(page: &mut SettingsPage, id: &str) {
    let Some(entry) = page.state.storage_backups.iter().find(|entry| entry.id == id) else {
        return;
    };
    reveal_path(&entry.path);
}

pub(super) fn load_about(page: &mut SettingsPage, cx: &PageCx) {
    page.about_requested = true;
    page.about_pending = true;
    // 先跟上后台下载和后台的版本检查，再读快照：两者之间到的新结果不会
    // 被这份较慢的快照盖掉。
    follow_update(page, cx);
    follow_checks(page, cx);
    file_job(
        page,
        cx,
        |worker| worker.about_snapshot(),
        |page, result, _cx| {
            page.about_pending = false;
            match result {
                Ok(mut snapshot) => {
                    // A manual check can complete while the tools are still being probed.
                    if let Some(record) = page.state.about.release_check.take() {
                        snapshot.release_check = Some(record);
                    }
                    if page.about_update_seen {
                        snapshot.update = page.state.about.update.clone();
                    }
                    page.state.about = snapshot;
                }
                Err(error) => toast(error, ToastTone::Error),
            }
        },
    );
}

/// 跟上安装包的后台下载：状态一变就把它记进快照。只接一次。
fn follow_update(page: &mut SettingsPage, cx: &PageCx) {
    if page.about_update_following {
        return;
    }
    page.about_update_following = true;
    let mut updates = ss_core::infra::release_update::subscribe();
    cx.spawn_with(|cx| async move {
        loop {
            if updates.changed().await.is_err() {
                return;
            }
            let update = update_state_of(&updates.borrow_and_update());
            cx.with(|page, cx| {
                page.about_update_seen = true;
                page.state.about.update = update.clone();
                cx.notify();
            });
        }
    });
}

/// 跟上后台的版本检查：启动后和定时检查写下的记录，要到已经开着的关于页上。
/// 只接一次。
fn follow_checks(page: &mut SettingsPage, cx: &PageCx) {
    if page.about_checks_following {
        return;
    }
    page.about_checks_following = true;
    let mut checks = ss_core::infra::release_check::subscribe();
    cx.spawn_with(|cx| async move {
        loop {
            if checks.changed().await.is_err() {
                return;
            }
            cx.with(reload_release_check);
        }
    });
}

/// 再读一次后台写下的检查记录。手动检查正在跑时不读：要显示的是它自己的
/// 答案，而且额度花光时它拿到的是「稍后自动重试」，盘上没有对应的记录。
fn reload_release_check(page: &mut SettingsPage, cx: &PageCx) {
    if page.state.about_checking {
        return;
    }
    file_job(
        page,
        cx,
        |worker| worker.release_record(),
        |page, result, _cx| {
            // 读盘的这会儿可能点了手动检查，同样不碰。
            if page.state.about_checking {
                return;
            }
            match result {
                Ok(record) => page.state.about.release_check = record,
                // 读不出就留着上一份：原因进日志，不弹提示。
                Err(error) => eprintln!("Read the release check record: {error}"),
            }
        },
    );
}

/// 升级卡的「后台下载」：这份 SkillStar 能自己更新、而下载还没开始时给。
pub fn start_update_download(page: &mut SettingsPage) {
    if let Some(bridge) = page.bridge.clone() {
        bridge.start_update_download(&crate::pages::settings::bridge::product_version());
    }
}

/// 升级卡的「安装并重启」：安装包已校验并暂存在本机时给。
pub fn install_update(page: &mut SettingsPage, cx: &PageCx) {
    if !matches!(page.state.about.update, UpdateState::Ready { .. }) {
        return;
    }
    request_update_restart(cx);
}

/// 「安装并重启」交给壳：弹窗、退出和重新拉起都由壳做。
pub(super) fn request_update_restart(cx: &PageCx) {
    cx.emit(ShellEvent::RestartForUpdate);
}

pub fn check_update(page: &mut SettingsPage, cx: &PageCx) {
    if page.state.about_checking || page.bridge.is_none() {
        return;
    }
    page.state.about_checking = true;
    page.state.about_error = None;
    background(
        page,
        cx,
        |worker| worker.run_release_check(),
        |page, result| {
            page.state.about_checking = false;
            match result {
                Ok(record) => page.state.about.release_check = Some(record),
                Err(error) => page.state.about_error = Some(error),
            }
        },
    );
}

pub fn run_doctor(page: &mut SettingsPage, cx: &PageCx) {
    if page.state.doctor_diagnosing || page.bridge.is_none() {
        return;
    }
    page.state.doctor_diagnosing = true;
    page.state.doctor_error = None;
    page.state.doctor_slow = false;
    // 等久了才亮「还在诊断」：延时任务带代数，新的一轮把旧任务的对不上就丢。
    page.doctor_epoch = page.doctor_epoch.wrapping_add(1);
    let epoch = page.doctor_epoch;
    cx.spawn_with(|cx| async move {
        timer(std::time::Duration::from_millis(crate::delayed_flag::SLOW_MS)).await;
        cx.update(|page| {
            if page.doctor_epoch == epoch && page.state.doctor_diagnosing {
                page.state.doctor_slow = true;
            }
        });
        cx.notify();
    });
    background(
        page,
        cx,
        |worker| worker.diagnose_network(),
        |page, result| {
            page.doctor_epoch = page.doctor_epoch.wrapping_add(1);
            page.state.doctor_slow = false;
            page.state.doctor_diagnosing = false;
            match result {
                Ok(diagnosis) => page.state.doctor_diagnosis = Some(diagnosis),
                Err(error) => page.state.doctor_error = Some(error),
            }
        },
    );
}

/// doctor 面板的关闭动作。
pub fn dismiss_doctor(page: &mut SettingsPage) {
    if page.state.doctor_diagnosing {
        return;
    }
    page.state.doctor_diagnosis = None;
    page.state.doctor_error = None;
}

/// 接口或密钥切换后，旧请求即使最后完成也不能清掉新请求的加载状态。
fn reset_model_source(page: &mut SettingsPage) {
    page.model_request = page.model_request.wrapping_add(1);
    page.state.translation_models_loading = false;
    page.state.translation_models.clear();
    page.state.translation_models_error = None;
    page.state.translation_model_menu_open = false;
    page.state.translation_model_query.clear();
}

/// tran-llm-pull：按当前 base url 拉模型列表。
pub fn pull_llm_models(page: &mut SettingsPage, cx: &PageCx) {
    if page.state.translation_models_loading || page.bridge.is_none() {
        return;
    }
    page.state.translation_models_loading = true;
    page.state.translation_models_error = None;
    let base = page.state.translation.llm_base_url.clone();
    page.model_request = page.model_request.wrapping_add(1);
    let request = page.model_request;
    background(
        page,
        cx,
        move |worker| worker.pull_llm_models(&base),
        move |page, result| finish_model_request(page, request, result),
    );
    cx.notify();
}

fn finish_model_request(page: &mut SettingsPage, request: u64, result: Result<Vec<String>, String>) {
    if page.model_request != request {
        return;
    }
    page.state.translation_models_loading = false;
    match result {
        Ok(models) if models.is_empty() => {
            page.state.translation_models_error =
                Some(i18n::t(page.locale, "settings.tranLlmModelNone").into())
        }
        Ok(models) => {
            page.state.translation_models = models;
            page.state.translation_model_query.clear();
            page.state.translation_model_menu_open = true;
        }
        Err(error) => page.state.translation_models_error = Some(error),
    }
}

/// 模型选择只对当前接口有效。
pub fn pick_llm_model(page: &mut SettingsPage, model: &str) {
    let model = model.trim();
    if model.is_empty() {
        return;
    }
    page.state.translation_model_menu_open = false;
    if page.state.translation.llm_model_pinned && model == page.state.translation.llm_model {
        return;
    }
    page.state.translation.llm_model = model.to_string();
    page.state.translation.llm_model_pinned = true;
    save_translation(page);
}

/// tran-llm-model-button：开/关模型下拉。打开时把列表的滚动句柄挂上
/// （监听器里建，归页面的生命周期）。
pub fn toggle_llm_model_menu(page: &mut SettingsPage) {
    page.state.translation_model_query.clear();
    if !page.state.translation_model_menu_open {
        let _ = page.model_scroll.get_or_insert_with(element_ref);
    }
    page.state.translation_model_menu_open = !page.state.translation_model_menu_open;
}

/// tran-llm-key-clear：清掉已存的翻译密钥。
pub fn clear_llm_key(page: &mut SettingsPage) {
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.save_llm_key("") {
        Ok(()) => {
            page.touch_translation();
            reset_model_source(page);
            page.state.llm_key_saved = false;
            page.state.llm_key_draft.clear();
        }
        Err(error) => report_save_error(error),
    }
}

/// 提交一处文本编辑（enter 调）——按 edit_field 落盘。
pub fn commit_text_edit(page: &mut SettingsPage) {
    let Some(field) = page.state.edit_field.clone() else {
        return;
    };
    let draft = if field == "proxy-pass" {
        page.state.edit_draft.clone()
    } else {
        page.state.edit_draft.trim().to_string()
    };
    match field.as_str() {
        "proxy-host" => {
            page.state.proxy_form.host = draft.clone();
            commit_proxy_form(page);
        }
        "proxy-port" => {
            page.state.proxy_form.port = draft.clone();
            commit_proxy_form(page);
        }
        "proxy-user" => {
            page.state.proxy_form.user = draft.clone();
            commit_proxy_form(page);
        }
        "proxy-pass" => {
            page.state.proxy_form.pass = draft.clone();
            commit_proxy_form(page);
        }
        "proxy-bypass" => {
            page.state.proxy_form.bypass = draft.clone();
            commit_proxy_form(page);
        }
        "tran-llm-base-url" => {
            if page.state.translation.llm_base_url != draft {
                reset_model_source(page);
                page.state.translation.llm_base_url = draft;
                save_translation(page);
            }
        }
        "tran-llm-model-input" => pick_llm_model(page, &draft),
        "tran-llm-key" if draft.is_empty() => {}
        "tran-llm-key" => {
            let Some(bridge) = page.bridge.clone() else {
                return;
            };
            match bridge.save_llm_key(&draft) {
                Ok(()) => {
                    page.touch_translation();
                    reset_model_source(page);
                    page.state.llm_key_saved = !draft.is_empty();
                    page.state.llm_key_draft.clear();
                }
                Err(error) => report_save_error(error),
            }
        }
        "gh-custom-url" => save_mirror_config(page),
        _ => {}
    }
    page.state.edit_field = None;
    page.state.edit_draft.clear();
}

/// 把 proxy_form 的五个文本字段合成 ProxyDto 并写盘（proxy 的文本输入提交路径）。
pub fn commit_proxy_form(page: &mut SettingsPage) {
    let next = commit_proxy(&page.state.proxy, &page.state.proxy_form, ProxyPatch::default());
    finish_proxy(page, next);
}

/// gh-mirror-enabled：开/关 GitHub 加速。
pub fn set_mirror_enabled(page: &mut SettingsPage, enabled: bool) {
    page.state.mirror_config.enabled = enabled;
    save_mirror_config(page);
}

/// gh-entry-*：选一个加速源（排到链首）并保存。
pub fn select_mirror_entry(page: &mut SettingsPage, entry_id: &str) {
    let order = mirror_order(&page.state.mirror_config, &page.state.mirror_presets);
    let next_order =
        crate::pages::settings::gh_mirror_state::select_entry_order(&order, entry_id);
    page.state.mirror_config.order = Some(next_order);
    save_mirror_config(page);
}

/// gh-test-*：测速一个加速源（结果进 mirror_test_results）。
pub fn test_mirror(page: &mut SettingsPage, entry_id: &str, url: &str, cx: &PageCx) {
    if page.state.mirror_testing_id.is_some() || page.bridge.is_none() {
        return;
    }
    let entry = entry_id.to_string();
    let address = url.trim().to_string();
    if address.is_empty() {
        return;
    }
    let checked = address.clone();
    page.state.mirror_testing_id = Some(entry.clone());
    background(
        page,
        cx,
        move |worker| worker.test_mirror(&address),
        move |page, result| finish_mirror_test(page, entry, &checked, result),
    );
}

fn finish_mirror_test(
    page: &mut SettingsPage,
    entry: String,
    checked: &str,
    result: Result<u64, String>,
) {
    let state = &mut page.state;
    state.mirror_testing_id = None;
    if entry == crate::pages::settings::gh_mirror_state::CUSTOM_ENTRY_ID {
        let current = if state.edit_field.as_deref() == Some("gh-custom-url") {
            &state.edit_draft
        } else {
            &state.mirror_custom_url
        };
        if current.trim() != checked {
            return;
        }
    }
    state.mirror_test_results.insert(entry, result);
}

/// 后台跑（桥带 worker 时）或当场跑完（纯单测的假桥不带）。
fn background<T: Send + 'static>(
    page: &mut SettingsPage,
    cx: &PageCx,
    work: impl FnOnce(&dyn SettingsBridge) -> Result<T, String> + Send + 'static,
    finish: impl FnOnce(&mut SettingsPage, Result<T, String>) + 'static,
) {
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.worker() {
        Some(worker) => crate::domain_task::run(
            cx,
            move || work(worker.as_ref()),
            move |page, result, _cx| finish(page, result),
        ),
        None => finish(page, work(bridge.as_ref())),
    }
}

#[cfg(test)]
mod mirror_tests {
    use super::*;

    #[test]
    fn late_probe_does_not_overwrite_a_new_draft_or_a_committed_url() {
        let mut page = SettingsPage::default();
        let old = "https://old.example";
        page.state.mirror_custom_url = old.into();
        page.state.edit_field = Some("gh-custom-url".into());
        page.state.edit_draft = " https://new.example ".into();
        page.state.mirror_testing_id = Some("custom".into());
        finish_mirror_test(&mut page, "custom".into(), old, Ok(12));
        assert!(page.state.mirror_testing_id.is_none());
        assert!(page.state.mirror_test_results.is_empty());
        set_mirror_enabled(&mut page, true);
        finish_mirror_test(&mut page, "custom".into(), old, Err("timeout".into()));
        assert!(page.state.mirror_test_results.is_empty());
        finish_mirror_test(&mut page, "custom".into(), "https://new.example", Ok(7));
        assert_eq!(page.state.mirror_test_results.get("custom"), Some(&Ok(7)));
    }
}

#[cfg(test)]
mod translation_tests {
    use super::*;

    #[test]
    fn old_model_list_does_not_finish_a_new_request() {
        let mut page = SettingsPage::default();
        page.state.translation_models_loading = true;
        page.state.translation_models = vec!["cached".into()];
        page.state.translation_model_menu_open = true;
        let old = page.model_request;
        page.state.edit_field = Some("tran-llm-base-url".into());
        page.state.edit_draft = " https://example.org/v1 ".into();
        commit_text_edit(&mut page);
        assert!(!page.state.translation_models_loading);
        assert!(page.state.translation_models.is_empty());
        assert!(!page.state.translation_model_menu_open);
        page.state.translation_models_loading = true;
        let new = page.model_request;
        finish_model_request(&mut page, old, Ok(vec!["old".into()]));
        assert!(page.state.translation_models_loading);
        assert!(page.state.translation_models.is_empty());
        finish_model_request(&mut page, new, Ok(vec!["new".into()]));
        finish_model_request(&mut page, old, Err("late".into()));
        assert_eq!(page.state.translation_models, ["new"]);
        assert!(page.state.translation_model_menu_open);
        assert!(page.state.translation_models_error.is_none());
        assert!(!page.state.translation_models_loading);
    }

    #[test]
    fn model_commit_trims_and_pins_but_an_empty_edit_restores_the_saved_model() {
        let mut page = SettingsPage::default();
        for text in ["  custom-model  ", "   ", "custom-model"] {
            page.state.edit_field = Some("tran-llm-model-input".into());
            page.state.edit_draft = text.into();
            commit_text_edit(&mut page);
            assert_eq!(page.state.translation.llm_model, "custom-model");
            assert!(page.state.translation.llm_model_pinned);
            assert_eq!(page.translation_revision, 1);
            assert!(page.state.edit_field.is_none());
        }
    }
}

