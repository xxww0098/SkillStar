//! 「从其它工具导入」页签的动作（D-143）：扫描、逐个导入与收场。
//!
//! 导入串着走，一条一个额度读取，每条都经 [`AccountsBridge::import_pool`]，与粘贴令牌同一条路。
//! 落地的账号先进账号列表；全部导完关弹窗——全成功报一条 toast，有失败的把数量与最后一条
//! 原因放进页面的错误横幅。弹窗中途关掉就停：正在导的那一条照常落地，队列里剩下的不导。

use super::super::add_flow::{BatchOutcome, PoolPick, outcome_of};
use super::super::bridge::dispatch;
use super::super::types::{AccountView, PoolSource};
use super::super::view::{AccountsPage, PageCx};
use crate::events::{ToastTone, toast};

impl AccountsPage {
    /// `acct-pool-scan` / `acct-pool-read`：`ss_accounts::scan_pool`。
    pub(in crate::pages::accounts) fn run_pool_scan(
        &mut self,
        source: PoolSource,
        cx: &PageCx,
    ) {
        if self.add.busy.is_some() {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let input = self.add.batch.pool(source).input.clone();
        self.add.busy = Some(super::super::add_flow::AddBusy::Scan);
        self.add.batch.scanning = Some(source);
        self.add.batch.pool_mut(source).error = None;
        let generation = self.add.generation;
        dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.scan_pool(source, &input),
            move |page, result, cx| {
                // 弹窗关掉又打开过：这份清单不是给它的。
                if page.add.generation != generation {
                    return;
                }
                page.add.busy = None;
                page.add.batch.scanning = None;
                match result {
                    Ok(scan) => page.add.batch.apply_scan(scan),
                    Err(error) => page.add.batch.scan_failed(source, error),
                }
                cx.notify();
            },
        );
    }

    /// `acct-pool-dir-browse` / `acct-pool-export-browse`：系统选择器只交回路径，读文件归域层。
    pub(in crate::pages::accounts) fn browse_pool(
        &mut self,
        source: PoolSource,
        directory: bool,
        cx: &PageCx,
    ) {
        if self.add.busy.is_some() {
            return;
        }
        let this = cx.clone();
        crate::chrome::picker::pick(cx, directory, move |page, path, _| {
            page.add.batch.set_input(source, path);
            let _ = &this;
        });
    }

    /// `acct-pool-import`：把勾选的按清单顺序逐个导进来。
    pub(in crate::pages::accounts) fn run_batch_import(&mut self, cx: &PageCx) {
        if self.add.busy.is_some() || self.bridge.is_none() {
            return;
        }
        let queue = self.add.batch.in_list_order();
        if queue.is_empty() {
            return;
        }
        self.add.batch.queue = queue;
        self.add.batch.done = 0;
        self.add.batch.failed.clear();
        self.add.busy = Some(super::super::add_flow::AddBusy::Batch);
        self.import_next_from_pool(cx);
    }

    fn import_next_from_pool(&mut self, cx: &PageCx) {
        let Some(pick) = self.add.batch.queue.first().cloned() else {
            self.finish_batch_import(cx);
            return;
        };
        let Some(bridge) = self.bridge.clone() else {
            // 桥在半路被摘了（只有测试会这样）：没导的记成失败，照常收场。
            let names: Vec<String> = self
                .add
                .batch
                .queue
                .iter()
                .map(|queued| self.add.batch.name_of(queued))
                .collect();
            self.add.batch.queue.clear();
            self.add.batch.failed.extend(names.into_iter().map(|name| {
                (
                    name,
                    "the account bridge was detached before the import finished".to_string(),
                )
            }));
            self.finish_batch_import(cx);
            return;
        };
        let input = self.add.batch.pool(pick.source).input.clone();
        let name = self.add.batch.name_of(&pick);
        let generation = self.add.generation;
        let settled = pick.clone();
        dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.import_pool(pick.source, &input, &pick.key),
            move |page, result, cx| {
                page.settle_pool_import(generation, settled, name, result, cx)
            },
        );
    }

    /// 一条导入的结果落地，接着导下一条。
    ///
    /// 弹窗关掉又打开过，这一轮到此为止：正在导的这一条成了就落地，队列里剩下的不导——
    /// 没导成的那一条也不报，弹窗是用户自己关的。
    fn settle_pool_import(
        &mut self,
        generation: u64,
        pick: PoolPick,
        name: String,
        result: Result<AccountView, String>,
        cx: &PageCx,
    ) {
        if self.add.generation != generation {
            if let Ok(view) = result {
                self.apply_returned_account(&view, None);
            }
            return;
        }
        match result {
            Ok(view) => {
                self.apply_returned_account(&view, None);
                self.add.batch.done += 1;
            }
            Err(error) => self.add.batch.failed.push((name, error)),
        }
        self.add.batch.queue.retain(|queued| queued != &pick);
        self.import_next_from_pool(cx);
    }

    fn finish_batch_import(&mut self, cx: &PageCx) {
        let done = std::mem::take(&mut self.add.batch.done);
        let failed: Vec<(String, String)> = std::mem::take(&mut self.add.batch.failed);
        self.add.busy = None;
        self.add.close();
        cx.notify();
        let outcome = outcome_of(done, &failed);
        match &outcome {
            BatchOutcome::Imported(_) => toast(outcome.text(self.locale), ToastTone::Success),
            BatchOutcome::Failed { last, .. } => {
                self.action_failed(&outcome.text(self.locale), last.clone());
            }
            BatchOutcome::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::super::super::{
        add_flow::{AddBusy, AddStep, BatchOutcome, PoolPick, outcome_of},
        bridge::AccountsBridge,
        fake_bridge::FakeBridge,
        types::{
            AccountView, ActivateOutcome, LoginStart, PoolSource, RestartOutcome,
            StartLoginOptions, UseResetCardOutcome,
        },
        view::AccountsPage,
    };
    use crate::{i18n::Locale, page::Cx};

    /// 没接凭据池的替身（Kit 的 `OldBridge`）：其余方法转给假桥，`scan_pool` / `import_pool`
    /// 留着 trait 的默认实现。
    struct NoPoolBridge(FakeBridge);

    impl AccountsBridge for NoPoolBridge {
        fn refresh(&self, id: &str) -> Result<AccountView, String> {
            self.0.refresh(id)
        }
        fn activate(&self, id: &str) -> Result<ActivateOutcome, String> {
            self.0.activate(id)
        }
        fn remove(&self, id: &str) -> Result<(), String> {
            self.0.remove(id)
        }
        fn check_in(&self, id: &str) -> Result<AccountView, String> {
            self.0.check_in(id)
        }
        fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String> {
            self.0.set_auto_check_in(id, enabled)
        }
        fn start_login(
            &self,
            agent: &str,
            options: &StartLoginOptions,
        ) -> Result<LoginStart, String> {
            self.0.start_login(agent, options)
        }
        fn submit_login_callback(&self, login_id: &str, text: &str) -> Result<(), String> {
            self.0.submit_login_callback(login_id, text)
        }
        fn finish_login(&self, login_id: &str) -> Result<AccountView, String> {
            self.0.finish_login(login_id)
        }
        fn cancel_login(&self, login_id: &str) {
            self.0.cancel_login(login_id)
        }
        fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String> {
            self.0.add_from_token(agent, payload)
        }
        fn add_from_local(&self, agent: &str) -> Result<AccountView, String> {
            self.0.add_from_local(agent)
        }
        fn restart_client(&self, id: &str) -> Result<RestartOutcome, String> {
            self.0.restart_client(id)
        }
        fn use_reset_card(&self, id: &str, window: &str) -> Result<UseResetCardOutcome, String> {
            self.0.use_reset_card(id, window)
        }
    }

    /// 一个停在「从其它工具导入」页签的页面。
    fn batch_page(bridge: Rc<dyn AccountsBridge>) -> Cx<AccountsPage> {
        let cx = Cx::detached(AccountsPage::default());
        cx.update(|page| {
            page.bridge = Some(bridge);
            page.add.open(Some("codex"));
            page.add.step = AddStep::Batch;
        });
        cx
    }

    fn pick(key: &str) -> PoolPick {
        PoolPick {
            source: PoolSource::CliProxyApi,
            key: key.to_string(),
        }
    }

    /// 桥没接凭据池：点「扫描」在它自己的池子底下明说，不假装扫到了，也不挂着忙状态
    /// （Kit 的同名用例）。
    #[test]
    fn a_bridge_without_pool_support_says_so_instead_of_scanning_nothing() {
        let cx = batch_page(Rc::new(NoPoolBridge(FakeBridge::default())));
        cx.update(|page| {
            page.run_pool_scan(PoolSource::CliProxyApi, &cx.clone());
            assert_eq!(
                page.add.batch.cli_proxy_api.error.as_deref(),
                Some("scan_pool is not wired for this bridge")
            );
            assert!(page.add.busy.is_none());
        });
    }

    /// 导入中途关掉弹窗：正在导的那一条照常落地，队列里剩下的不导、没导成的也不报
    /// （Kit 的同名用例）。
    #[test]
    fn closing_the_dialog_mid_run_stops_after_the_one_in_flight() {
        let cx = batch_page(Rc::new(FakeBridge::default()));
        cx.update(|page| {
            // 第一条正在导（结果还没回来）时用户关了弹窗。
            page.add.busy = Some(AddBusy::Batch);
            let generation = page.add.generation;
            page.add.close();
            assert!(page.add.busy.is_none(), "关弹窗把忙状态也收走");
            let landed = AccountView {
                id: "row-codex-a".to_string(),
                ..Default::default()
            };
            page.settle_pool_import(
                generation,
                pick("codex-a"),
                "codex-a@example.com".to_string(),
                Ok(landed),
                &cx.clone(),
            );
            assert_eq!(page.state.accounts.len(), 1);
            assert!(!page.add.is_open());
            assert!(page.state.banner.is_none());

            // 没导成的那一条同样只停下，不往新弹窗的状态里写。
            page.settle_pool_import(
                generation,
                pick("xai-c"),
                "xai-c@example.com".to_string(),
                Err("cancelled".to_string()),
                &cx.clone(),
            );
            assert!(page.add.batch.failed.is_empty());
            assert!(page.state.banner.is_none());
        });
    }

    /// 收场词条按数量与最后一条原因写（Kit 的同名用例）。
    #[test]
    fn the_closing_line_names_the_count_or_the_failures() {
        assert_eq!(
            BatchOutcome::Imported(3).text(Locale::ZhCn),
            "已导入 3 个账号"
        );
        assert_eq!(
            BatchOutcome::Imported(3).text(Locale::En),
            "Imported 3 accounts"
        );
        let failed = BatchOutcome::Failed {
            count: 2,
            last: "login required: revoked".to_string(),
        };
        assert_eq!(failed.text(Locale::ZhCn), "2 个账号没导入");
        assert_eq!(failed.text(Locale::En), "2 accounts were not imported");
        assert_eq!(outcome_of(0, &[]), BatchOutcome::Nothing);
        let failures = vec![
            ("a@example.com".to_string(), "first".to_string()),
            ("b@example.com".to_string(), "last".to_string()),
        ];
        assert_eq!(
            outcome_of(1, &failures),
            BatchOutcome::Failed {
                count: 2,
                last: "last".to_string()
            }
        );
        assert_eq!(outcome_of(2, &[]), BatchOutcome::Imported(2));
    }
}
