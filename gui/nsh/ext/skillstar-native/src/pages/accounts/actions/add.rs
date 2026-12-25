use nsh_core::prelude::*;

use std::time::Duration;

use super::super::add_flow;
use super::super::bridge::dispatch;
use super::super::types::{AgentRow, StartLoginOptions};
use super::super::view::{AccountsPage, PageCx};
use super::super::{types::CredentialKind, types::AccountView};
use crate::events::{ToastTone, toast};
use crate::i18n::t;

impl AccountsPage {
    pub(in crate::pages::accounts) fn add_agent(&self) -> Option<&AgentRow> {
        self.state
            .agents
            .iter()
            .find(|row| Some(&row.id) == self.add.agent.as_ref())
    }

    pub(in crate::pages::accounts) fn open_add(&mut self, agent: Option<&str>) {
        if let (Some(login), Some(bridge)) = (&self.add.login, &self.bridge) {
            bridge.cancel_login(&login.login_id);
        }
        if let Some(agent) = agent
            && self.state.selected.as_deref() != Some(agent)
        {
            self.state.select_agent(agent, None);
        }
        self.add.open(agent);
        // Kit 同款：打开弹窗一律先落在 OAuth 页（不支持的 agent 在那页给引导）。
        self.add.step = super::super::add_flow::AddStep::OAuth;
        self.add.oauth_mode = add_flow::default_oauth_mode_for(self.add_agent());
    }

    /// `acct-add-oauth`：`ss_accounts::start_login`，把待办会话存进 add dialog。
    pub fn run_start_login(&mut self, cx: &PageCx) {
        if self.add.busy.is_some() || !add_flow::supports_oauth_for(self.add_agent()) {
            return;
        }
        let Some(agent) = self.add.agent.clone() else {
            return;
        };
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let options = self.build_start_login_options();
        self.add.busy = Some(add_flow::AddBusy::Start);
        self.add.error = None;
        let generation = self.add.generation;
        let pending = bridge.clone();
        dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.start_login(&agent, &options),
            move |page, result, cx| {
                if page.add.generation != generation {
                    if let Ok(start) = result {
                        pending.cancel_login(&start.login_id);
                    }
                    return;
                }
                match result {
                    Ok(start) => {
                        let id = start.login_id.clone();
                        page.add.login = Some(start);
                        page.add.busy = Some(add_flow::AddBusy::Finish);
                        page.open_add_auth_url();
                        // A blocking waiter consumes the receiver once. A pasted
                        // callback only delivers data to that same receiver.
                        if let Some(worker) = pending.worker() {
                            crate::domain_task::run(
                                cx,
                                move || worker.finish_login(&id),
                                move |page, result, _| {
                                    page.finish_add(generation, result, "accountsPage.added")
                                },
                            );
                        }
                    }
                    Err(error) => {
                        page.add.busy = None;
                        page.add.error = Some(error);
                    }
                }
            },
        );
    }

    fn finish_add(&mut self, generation: u64, result: Result<AccountView, String>, label: &str) {
        if let Ok(created) = &result {
            self.apply_returned_account(created, None);
        }
        if self.add.generation != generation {
            return;
        }
        match result {
            Ok(_) => {
                self.add.close();
                toast(t(self.locale, label).to_owned(), ToastTone::Success);
            }
            Err(error) => {
                self.add.login = None;
                self.add.callback.clear();
                self.add.busy = None;
                self.add.error = Some(error);
            }
        }
    }

    fn build_start_login_options(&self) -> StartLoginOptions {
        let Some(agent_id) = self.add.agent.as_deref() else {
            return StartLoginOptions::default();
        };
        let Some(row) = self.state.agents.iter().find(|row| row.id == agent_id) else {
            return StartLoginOptions::default();
        };
        let Some(modes) = row.oauth_modes.as_ref() else {
            return StartLoginOptions::default();
        };
        let current = self.add.oauth_mode.trim();
        let Some(active) = modes
            .iter()
            .find(|mode| mode.id == current)
            .or_else(|| modes.first())
        else {
            return StartLoginOptions::default();
        };
        let mut options = StartLoginOptions::default();
        if active.option_key.as_deref() == Some("provider") {
            options.provider = Some(active.id.clone());
        } else {
            options.leg = Some(active.id.clone());
        }
        let fields = active.fields.as_deref().unwrap_or(&[]);
        if fields.iter().any(|field| field == "idcRegion") {
            let value = self.add.idc_region.trim();
            if !value.is_empty() {
                options.idc_region = Some(value.to_string());
            }
        }
        if fields.iter().any(|field| field == "idcStartUrl") {
            let value = self.add.idc_start_url.trim();
            if !value.is_empty() {
                options.idc_start_url = Some(value.to_string());
            }
        }
        options
    }

    /// Submit either a local callback or a provider-specific paste.
    pub fn run_submit_login_callback(&mut self, cx: &PageCx) {
        let Some(login) = self.add.login.clone() else {
            return;
        };
        if self.add.busy != Some(add_flow::AddBusy::Finish)
            || !super::super::types::flow_takes_paste(login.flow)
        {
            return;
        }
        let text = self.add.callback.trim().to_string();
        if text.is_empty() {
            self.add.error = Some(add_flow::FORM_NEED_CALLBACK.to_owned());
            cx.notify();
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.add.busy = Some(add_flow::AddBusy::Callback);
        self.add.error = None;
        let generation = self.add.generation;
        let id = login.login_id;
        let pending = bridge.clone();
        let callback_id = id.clone();
        dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.submit_login_callback(&callback_id, &text),
            move |page, result, _| {
                if page.add.generation != generation
                    || page
                        .add
                        .login
                        .as_ref()
                        .is_none_or(|login| login.login_id != id)
                {
                    return;
                }
                page.add.busy = Some(add_flow::AddBusy::Finish);
                match result {
                    Err(error) => page.add.error = Some(error),
                    // Inline bridges do not own a background receiver.
                    Ok(()) if pending.worker().is_none() => {
                        page.finish_add(generation, pending.finish_login(&id), "accountsPage.added")
                    }
                    Ok(()) => {}
                }
            },
        );
    }

    /// `acct-add-token-submit`：`ss_accounts::add_from_token`。
    pub fn run_add_from_token(&mut self, cx: &PageCx) {
        if self.add.busy.is_some() {
            return;
        }
        let Some(agent) = self.add.agent.clone() else {
            return;
        };
        let payload = self.add.token.trim().to_string();
        if payload.is_empty() {
            let key = if add_flow::supports_api_key_for(self.add_agent()) {
                add_flow::FORM_NEED_API_KEY
            } else {
                add_flow::FORM_NEED_TOKEN
            };
            self.add.error = Some(key.to_owned());
            cx.notify();
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.add.busy = Some(add_flow::AddBusy::Token);
        self.add.error = None;
        let generation = self.add.generation;
        dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.add_from_token(&agent, &payload),
            move |page, result, _| {
                let key = if result
                    .as_ref()
                    .is_ok_and(|row| row.credential_kind == Some(CredentialKind::ApiKey))
                {
                    "accountsPage.importedApiKey"
                } else {
                    "accountsPage.importedToken"
                };
                page.finish_add(generation, result, key);
            },
        );
    }

    /// `acct-add-local`：`ss_accounts::add_from_local`。
    pub fn run_add_from_local(&mut self, cx: &PageCx) {
        if self.add.busy.is_some() {
            return;
        }
        let Some(agent) = self.add.agent.clone() else {
            return;
        };
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.add.busy = Some(add_flow::AddBusy::Import);
        self.add.error = None;
        let generation = self.add.generation;
        dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.add_from_local(&agent),
            move |page, result, _| {
                page.finish_add(generation, result, "accountsPage.importedLocal");
            },
        );
    }

    /// `acct-add-cancel` / 关闭：丢弃待办登录并关 dialog。
    pub fn close_add_dialog(&mut self, cx: &PageCx) {
        if let Some(login) = self.add.login.as_ref()
            && let Some(bridge) = self.bridge.clone()
        {
            bridge.cancel_login(&login.login_id);
        }
        self.add.close();
        cx.notify();
    }

    pub fn copy_add_auth_url(&mut self, cx: &PageCx) {
        self.copy_login_text(false, cx);
    }

    pub(in crate::pages::accounts) fn copy_login_text(&mut self, code: bool, cx: &PageCx) {
        let Some(login) = &self.add.login else {
            return;
        };
        let text = if code {
            login.user_code.as_deref().unwrap_or_default()
        } else {
            login.link_for_copy().unwrap_or_default()
        }
        .trim();
        if text.is_empty() {
            return;
        }
        let answer = set_clipboard_text(text.to_owned());
        cx.spawn_with(|_cx| async move {
            answer.await;
        });
        self.add.clear_copy();
        self.add.copied = true;
        self.add.copied_code = code;
        let revision = self.add.copy_revision;
        let this = cx.clone();
        cx.spawn_with(|_cx| async move {
            timer(Duration::from_millis(1500)).await;
            this.with(|page, cx| {
                if page.add.copy_revision == revision {
                    page.add.clear_copy();
                    cx.notify();
                }
            });
        });
        cx.notify();
    }

    /// `acct-add-open`：在浏览器打开登录地址。
    pub fn open_add_auth_url(&mut self) {
        let Some(login) = self.add.login.as_ref() else {
            return;
        };
        if let Some(url) = login.browser_link() {
            drop(open_url(url));
        }
    }

    /// 添加弹窗切 tab：换 tab 时取消还没完成的登录。
    pub fn select_add_step(&mut self, step: add_flow::AddStep, cx: &PageCx) {
        if !matches!(self.add.busy, None | Some(add_flow::AddBusy::Finish)) {
            return;
        }
        if self.add.step != step
            && let (Some(login), Some(bridge)) = (&self.add.login, &self.bridge)
        {
            bridge.cancel_login(&login.login_id);
        }
        self.add.clear_copy();
        self.add.error = None;
        self.add.select_step(step);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::types::{AccountView, LoginStart};
    use super::super::super::view::AccountsPage;
    use super::super::super::add_flow::AddBusy;

    /// 晚到的登录结果只更新账号列表，不覆盖新一代的草稿（Kit 的同名用例）。
    #[test]
    fn late_login_results_update_the_account_list_without_replacing_the_new_draft() {
        let mut page = AccountsPage::default();
        page.open_add(Some("codex"));
        let old = page.add.generation;
        page.open_add(Some("kiro"));
        page.add.idc_region = "us-east-1".into();
        page.add.busy = Some(AddBusy::Finish);
        page.add.login = Some(LoginStart {
            login_id: "new".into(),
            ..Default::default()
        });
        page.finish_add(old, Err("cancelled".into()), "accountsPage.added");
        assert!(page.add.error.is_none());
        assert_eq!(page.add.busy, Some(AddBusy::Finish));
        page.finish_add(
            old,
            Ok(AccountView {
                id: "previous".into(),
                agent: "codex".into(),
                ..Default::default()
            }),
            "accountsPage.added",
        );
        assert!(page.state.accounts.iter().any(|a| a.id == "previous"));
        assert_eq!(page.add.agent.as_deref(), Some("kiro"));
        assert_eq!(page.add.idc_region, "us-east-1");
        assert_eq!(
            page.add.login.as_ref().map(|s| s.login_id.as_str()),
            Some("new")
        );
    }

    /// 失败的登录清掉会话，允许重试。
    #[test]
    fn failed_login_clears_the_completed_session_and_allows_retry() {
        let mut page = AccountsPage::default();
        page.open_add(Some("kiro"));
        page.add.busy = Some(AddBusy::Finish);
        page.add.login = Some(LoginStart::default());
        page.add.callback = "sample".into();
        page.add.idc_region = "us-east-1".into();
        page.finish_add(
            page.add.generation,
            Err("offline".into()),
            "accountsPage.added",
        );
        assert!(page.add.is_open());
        assert_eq!(page.add.busy, None);
        assert!(page.add.login.is_none() && page.add.callback.is_empty());
        assert_eq!(page.add.error.as_deref(), Some("offline"));
        assert_eq!(page.add.idc_region, "us-east-1");
    }
}
