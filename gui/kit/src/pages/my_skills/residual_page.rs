//! my_skills 余项动作桥的页面 `run_*` 方法（task-13）。

use std::rc::Rc;

use gpui_kit::Context;

use crate::i18n::{t, tf};
use crate::pages::my_skills::publish_strings::{pt, ptf};
use crate::pages::my_skills::residual_actions::{MySkillsResidualActions, valid_repo_name};
use crate::pages::my_skills::skill_reader_state::ReaderPhase;
use crate::pages::my_skills::view::MySkillsPage;

impl MySkillsPage {
    /// 注入余项动作桥（测试用假桥；产品入口走 `wire_real_actions`）。
    pub fn set_residual_actions(&mut self, actions: Rc<dyn MySkillsResidualActions>) {
        self.residual_actions = Some(actions);
    }

    /// `drawer-publish-btn`：打开发布弹窗并预检。
    pub fn run_open_publish(&mut self, skill_name: &str, cx: &mut Context<Self>) {
        let trimmed = skill_name.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.publish_phase == "publishing" {
            return;
        }
        if self.publish_epoch == 0 {
            self.publish_private = true;
        }
        self.publish_open = true;
        self.publish_skill_name = trimmed.to_string();
        self.publish_phase = "checking".into();
        self.publish_error.clear();
        self.publish_repo_error.clear();
        self.run_publish_preflight(cx);
    }

    /// 发布预检：`publish_preflight`（checking → not_installed / not_authenticated / ready）。
    pub fn run_publish_preflight(&mut self, cx: &mut Context<Self>) {
        if self.publish_phase == "publishing" {
            return;
        }
        self.publish_epoch += 1;
        self.publish_copied = false;
        self.publish_done_url.clear();
        self.publish_source_folder.clear();
        self.publish_submit_failed = false;
        self.publish_phase = "checking".into();
        self.publish_error.clear();
        let Some(actions) = self.residual_actions.clone() else {
            // 未注入接口的测试可直接进入就绪状态。
            self.publish_phase = "ready".into();
            cx.notify();
            return;
        };
        let name = self.publish_skill_name.clone();
        self.dispatch_publish(
            actions.as_ref(),
            cx,
            move |worker| worker.publish_preflight(&name),
            |page, result, cx| {
                match result {
                    Ok(info) => {
                        page.publish_ready_user =
                            info.username.unwrap_or_else(|| "github".to_owned());
                        page.publish_repo_input = if info.suggested_repo.is_empty() {
                            page.publish_skill_name.clone()
                        } else {
                            info.suggested_repo
                        };
                        page.publish_desc = info.suggested_description;
                        page.publish_git_download_url = info.git_download_url.unwrap_or_default();
                        page.publish_install_instructions = info.git_install_instructions;
                        page.publish_repo_error.clear();
                        page.publish_phase = info.status;
                    }
                    Err(error) => {
                        page.publish_error =
                            ptf(page.locale, "publish.preflightFailed", &[("error", &error)]);
                        page.publish_phase = "error".into();
                    }
                }
                cx.notify();
            },
        );
    }

    pub(crate) fn dismiss_publish(&mut self, cx: &mut Context<Self>) {
        if self.publish_phase != "publishing" {
            self.publish_open = false;
            self.publish_epoch += 1;
            cx.notify();
        }
    }

    fn dispatch_publish<T: Send + 'static>(
        &mut self,
        actions: &dyn MySkillsResidualActions,
        cx: &mut Context<Self>,
        work: impl FnOnce(&dyn MySkillsResidualActions) -> Result<T, String> + Send + 'static,
        apply: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
    ) {
        let epoch = self.publish_epoch;
        if let Some(worker) = actions.worker() {
            crate::domain_task::run(
                cx,
                move || work(worker.as_ref()),
                move |page, result, cx| {
                    if page.publish_epoch == epoch && page.publish_open {
                        apply(page, result, cx);
                    }
                },
            );
        } else {
            apply(self, work(actions), cx);
        }
    }

    /// ready 相「发布」：校验仓库名 → `publish_skill`。
    pub fn run_publish_submit(&mut self, cx: &mut Context<Self>) {
        if self.publish_phase != "ready" {
            return;
        }
        let repo = self.publish_repo_input.trim().to_string();
        if !valid_repo_name(&repo) {
            self.publish_repo_error = pt(self.locale, "publish.repoNameError");
            cx.notify();
            return;
        }
        self.publish_repo_error.clear();
        self.publish_phase = "publishing".into();
        self.publish_error.clear();
        let Some(actions) = self.residual_actions.clone() else {
            cx.notify();
            return;
        };
        let name = self.publish_skill_name.clone();
        let private = self.publish_private;
        let description = self.publish_desc.trim().to_string();
        self.dispatch_publish(
            actions.as_ref(),
            cx,
            move |worker| worker.publish_skill(&name, &repo, private, &description),
            |page, result, cx| {
                match result {
                    Ok(outcome) => {
                        page.publish_done_url = outcome.url;
                        page.publish_source_folder = outcome.source_folder;
                        page.publish_phase = "done".into();
                    }
                    Err(error) => {
                        page.publish_submit_failed = true;
                        page.publish_error = error;
                        page.publish_phase = "error".into();
                    }
                }
                cx.notify();
            },
        );
    }

    pub(crate) fn resume_publish_after_sign_in(&mut self, cx: &mut Context<Self>) {
        if self.publish_open && self.publish_phase == "not_authenticated" {
            self.run_publish_preflight(cx);
        }
    }

    pub fn run_publish_recheck(&mut self, cx: &mut Context<Self>) {
        if self.publish_phase == "error" && self.publish_submit_failed {
            // 推送失败仍保留用户填好的表单，重试按钮本身不推送。
            self.publish_submit_failed = false;
            self.publish_error.clear();
            self.publish_phase = "ready".into();
            cx.notify();
        } else {
            self.run_publish_preflight(cx);
        }
    }

    /// 完成相「在 GitHub 中打开」。
    pub fn run_publish_open_url(&mut self, cx: &mut Context<Self>) {
        if !self.publish_done_url.is_empty() {
            cx.open_url(&self.publish_done_url);
        }
        cx.notify();
    }

    /// 完成相「复制仓库链接」。
    pub fn run_publish_copy_url(&mut self, cx: &mut Context<Self>) {
        if !self.publish_done_url.is_empty() {
            self.publish_copied = true;
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                self.publish_done_url.clone(),
            ));
        }
        cx.notify();
    }

    /// not_installed 相「打开 Git 下载页面」。
    pub fn run_publish_git_download(&mut self, cx: &mut Context<Self>) {
        if !self.publish_git_download_url.is_empty() {
            cx.open_url(&self.publish_git_download_url);
        }
        cx.notify();
    }

    /// `skill-md-retry`：重新读当前 reader 的 SKILL.md。
    pub fn run_reader_retry(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.reader_open.clone() {
            self.run_open_skill_reader(&name, cx);
        }
    }

    pub(crate) fn close_reader(&mut self, cx: &mut Context<Self>) {
        self.reader_epoch = self.reader_epoch.wrapping_add(1);
        self.reader_open = None;
        self.reader_phase = ReaderPhase::Loading;
        self.reader_revealed = false;
        self.reader_style.close();
        self.reader_config_error = false;
        self.reader_notice = None;
        self.reader_inflight.clear();
        cx.notify();
    }

    /// A retry of the same skill must invalidate the first request as well.
    pub fn run_open_skill_reader(&mut self, name: &str, cx: &mut Context<Self>) {
        self.close_reader(cx);
        self.reader_open = Some(name.to_owned());
        let epoch = self.reader_epoch;
        let Some(actions) = self.residual_actions.clone() else {
            return;
        };
        let name = name.to_owned();
        if let Some(worker) = actions.worker() {
            crate::domain_task::run(
                cx,
                move || worker.read_skill_markdown(&name),
                move |page, result, cx| page.apply_read(epoch, result, cx),
            );
        } else {
            self.apply_read(epoch, actions.read_skill_markdown(&name), cx);
        }
    }

    fn apply_read(&mut self, epoch: u64, result: Result<String, String>, cx: &mut Context<Self>) {
        if self.reader_epoch != epoch || self.reader_open.is_none() {
            return;
        }
        match result {
            Ok(markdown) => {
                self.reader_phase = ReaderPhase::Ready { markdown };
                self.prepare_reader(cx);
            }
            Err(error) => self.reader_phase = ReaderPhase::Failed { error },
        }
        self.reader_revealed = true;
        cx.notify();
    }

    /// `drawer-translate`：切描述译文显示，记 per-skill 选择，并按需 fill。
    pub fn run_drawer_translate_toggle(&mut self, name: &str, text: &str, cx: &mut Context<Self>) {
        let showing = self.drawer_show_translation;
        self.drawer_show_translation = self.drawer_translate.apply_choice(showing);
        self.state
            .description_choices
            .insert(name.into(), self.drawer_show_translation);
        if let Some(actions) = self.residual_actions.clone() {
            if let Err(error) = actions.set_description_choice(name, self.drawer_show_translation) {
                crate::events::toast(error, crate::events::ToastTone::Error);
            }
            if self.drawer_show_translation {
                self.run_drawer_translate_ensure(text, cx);
            }
        }
        cx.notify();
    }

    /// 共享翻译缝的 ensure：未命中且可排时 fill 一次并写回 lookup。
    pub fn run_drawer_translate_ensure(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.drawer_show_translation {
            return;
        }
        let Some(actions) = self.residual_actions.clone() else {
            return;
        };
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.drawer_lookup.contains_key(trimmed) {
            return;
        }
        if let Some(cached) = actions.description_lookup(trimmed) {
            self.drawer_lookup.insert(trimmed.to_string(), cached);
            return;
        }
        let blocked = actions.descriptions_blocked();
        let needs = actions.needs_translation(trimmed);
        let Some(source) = self
            .drawer_translate
            .begin_ensure(trimmed, true, blocked, needs, None)
        else {
            return;
        };
        self.fill_async(
            actions.as_ref(),
            vec![source.clone()],
            cx,
            move |page, result| match result {
                Ok(report) => {
                    let crate::pages::my_skills::residual_actions::DrawerTranslationReport {
                        done,
                        rejection,
                    } = report;
                    if let Some(rejection) = rejection {
                        page.drawer_translate.finish_fill(
                            &source,
                            crate::pages::my_skills::drawer_translate::FillOutcome::Rejection(
                                rejection,
                            ),
                        );
                    } else if let Some((_, translated)) =
                        done.into_iter().find(|(item, _)| item == &source)
                    {
                        page.drawer_lookup.insert(source.clone(), translated);
                        page.drawer_translate.finish_fill(
                            &source,
                            crate::pages::my_skills::drawer_translate::FillOutcome::Done,
                        );
                    } else {
                        page.drawer_translate.finish_fill(
                            &source,
                            crate::pages::my_skills::drawer_translate::FillOutcome::Nothing,
                        );
                    }
                }
                Err(_) => page.drawer_translate.fail_transport(&source),
            },
        );
        cx.notify();
    }

    /// `drawer-translate-retry`：清传输失败再 fill 一次。
    pub fn run_drawer_translate_retry(&mut self, text: &str, cx: &mut Context<Self>) {
        let source = self.drawer_translate.retry_transport(text);
        if !source.is_empty() {
            self.run_drawer_translate_ensure(&source, cx);
        }
        cx.notify();
    }

    /// `origin-repo-favorite-{repo}`：翻面并持久化 repo_favorites。
    pub fn run_origin_repo_favorite(&mut self, source: &str, cx: &mut Context<Self>) {
        if self.state.favorites_locked || source.is_empty() {
            return;
        }
        let Some(actions) = self.residual_actions.clone() else {
            crate::pages::my_skills::origin_menu::toggle_favorite(
                &mut self.state.favorite_repos,
                self.state.favorites_locked,
                source,
            );
            cx.notify();
            return;
        };
        match actions.repo_favorite_toggle(source) {
            Ok(outcome) => {
                self.state.favorite_repos = outcome.favorites.into_iter().collect();
                if outcome.locked {
                    self.state.favorites_locked = true;
                    crate::events::toast(
                        t(self.locale, "toolbar.favoriteSourceLocked").to_string(),
                        crate::events::ToastTone::Error,
                    );
                }
            }
            Err(error) => {
                crate::events::toast(
                    format!(
                        "{}: {error}",
                        t(self.locale, "toolbar.favoriteSourceFailed")
                    ),
                    crate::events::ToastTone::Error,
                );
            }
        }
        cx.notify();
    }

    /// `origin-repo-reinstall-{repo}`：按来源全深扫 + 覆盖安装。
    pub fn run_origin_repo_reinstall(&mut self, source: &str, cx: &mut Context<Self>) {
        if self.state.reinstalling_repo.is_some() {
            return;
        }
        let Some(actions) = self.residual_actions.clone() else {
            self.state.reinstalling_repo = Some(source.to_string());
            cx.notify();
            return;
        };
        let donor = self
            .state
            .skills
            .iter()
            .find(|skill| {
                skill.source.as_deref() == Some(source)
                    && skill.skill_type == crate::pages::my_skills::filters::SkillType::Hub
                    && !skill.git_url.is_empty()
            })
            .map(|skill| skill.git_url.clone());
        let Some(url) = donor else {
            crate::events::toast(
                tf(
                    self.locale,
                    "mySkills.reinstallRepoSourceMissing",
                    &[("source", source)],
                ),
                crate::events::ToastTone::Error,
            );
            cx.notify();
            return;
        };
        self.state.reinstalling_repo = Some(source.to_string());
        cx.notify();
        let source = source.to_owned();
        let finish =
            move |page: &mut Self, result: Result<usize, String>, cx: &mut Context<Self>| {
                page.state.reinstalling_repo = None;
                page.reinstall_slow = false;
                page.reinstall_timer = None;
                match result {
                    Ok(count) => {
                        crate::events::toast(
                            tf(
                                page.locale,
                                "mySkills.reinstallRepoSuccess",
                                &[("count", &count.to_string())],
                            ),
                            crate::events::ToastTone::Success,
                        );
                        if let Some(bus) = &page.bus {
                            bus.update(cx, |_, cx| {
                                cx.emit(crate::events::ShellEvent::SkillsChanged)
                            });
                        } else {
                            page.reload_after_import(cx);
                        }
                    }
                    Err(error) => crate::events::toast(
                        format!(
                            "{}\n{error}",
                            tf(
                                page.locale,
                                "mySkills.reinstallRepoFailed",
                                &[("source", &source)]
                            )
                        ),
                        crate::events::ToastTone::Error,
                    ),
                }
                cx.notify();
            };
        if let Some(worker) = actions.worker() {
            self.reinstall_timer = Some(cx.spawn(async move |page, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(
                        crate::delayed_flag::SLOW_MS,
                    ))
                    .await;
                // Closing the window removes the task indicator.
                page.update(cx, |p, cx| {
                    p.reinstall_slow = true;
                    cx.notify();
                })
                .ok();
            }));
            crate::domain_task::run(cx, move || worker.repo_reinstall_source(&url), finish);
        } else {
            finish(self, actions.repo_reinstall_source(&url), cx);
        }
    }

    /// `origin-repo-remove-{repo}`：按来源收集名单后走共享卸载。
    pub fn run_origin_repo_remove(&mut self, source: &str, cx: &mut Context<Self>) {
        if self.state.busy.is_some() {
            return;
        }
        self.state.busy = Some(format!("repo-remove:{source}"));
        let names: Vec<String> = self
            .state
            .skills
            .iter()
            .filter(|skill| skill.source.as_deref() == Some(source))
            .map(|skill| skill.name.clone())
            .collect();
        let Some(actions) = self.actions.clone() else {
            cx.notify();
            return;
        };
        if names.is_empty() {
            self.state.busy = None;
            cx.notify();
            return;
        }
        match actions.uninstall_skills(&names) {
            Ok(()) => self.reload_after_import(cx),
            Err(error) => crate::events::toast(error, crate::events::ToastTone::Error),
        }
        self.state.busy = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{AppContext, TestAppContext};

    #[gpui_kit::test]
    fn reader_ignores_late_results_after_retry_or_close(cx: &mut TestAppContext) {
        let page = cx.new(|_| MySkillsPage::default());
        page.update(cx, |page, cx| {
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
}
