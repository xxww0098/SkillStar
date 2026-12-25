//! 添加账号的表单状态与常量。

use crate::i18n::{Locale, tf};
use crate::pages::accounts::types::{AgentRow, LoginStart, PoolCandidate, PoolScan, PoolSource};

pub const FORM_NEED_CALLBACK: &str = "accountsPage.needCallback";
pub const FORM_NEED_TOKEN: &str = "accountsPage.needToken";
pub const FORM_NEED_API_KEY: &str = "accountsPage.needApiKey";

pub fn is_form_error(message: Option<&str>) -> bool {
    matches!(message, Some(m) if m == FORM_NEED_CALLBACK || m == FORM_NEED_TOKEN || m == FORM_NEED_API_KEY)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AddStep {
    #[default]
    OAuth,
    Token,
    Local,
    /// 从其它工具导入（凭据池，D-143）：跨客户端，不属于抬头点名的那一个。
    Batch,
}

impl AddStep {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OAuth => "oauth",
            Self::Token => "token",
            Self::Local => "local",
            Self::Batch => "batch",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddBusy {
    Start,
    Callback,
    Finish,
    Import,
    Token,
    /// 正在扫一个凭据池。
    Scan,
    /// 正在把勾选的账号逐个从凭据池导进来。
    Batch,
}

impl AddBusy {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Callback => "callback",
            Self::Finish => "finish",
            Self::Import => "import",
            Self::Token => "token",
            Self::Scan => "scan",
            Self::Batch => "batch",
        }
    }
}

/// 清单里的一条：哪个池子的哪个句柄。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolPick {
    pub source: PoolSource,
    pub key: String,
}

/// 「从其它工具导入」页签里一个池子的那一块：输入框与扫描结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchPool {
    pub input: String,
    pub scan: Option<PoolScan>,
    pub error: Option<String>,
}

/// 「从其它工具导入」页签的状态（D-143）：两个池子各自的输入与清单，勾选，导入进度。
///
/// 清单只认扫描时的那一份输入——句柄是「哪个文件 / 第几条」，输入换了就对不上，
/// 所以输入框一变，清单与这一池的勾选一起作废。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchImportState {
    pub cli_proxy_api: BatchPool,
    pub sub2api: BatchPool,
    /// 勾选了的，顺序就是导入的顺序。
    pub selected: Vec<PoolPick>,
    /// 用户亲手取消勾选的：重新扫描时不再替他勾回来。
    pub unchecked: Vec<PoolPick>,
    pub scanning: Option<PoolSource>,
    /// 还没导完的（队首正在导），与已经导完的条数、没导进去的。
    pub queue: Vec<PoolPick>,
    pub done: usize,
    pub failed: Vec<(String, String)>,
}

impl Default for BatchImportState {
    fn default() -> Self {
        Self {
            cli_proxy_api: BatchPool {
                input: Self::DEFAULT_CLI_PROXY_API_INPUT.to_string(),
                ..BatchPool::default()
            },
            sub2api: BatchPool::default(),
            selected: Vec::new(),
            unchecked: Vec::new(),
            scanning: None,
            queue: Vec::new(),
            done: 0,
            failed: Vec::new(),
        }
    }
}

impl BatchImportState {
    /// CLIProxyAPI 自己的默认 `auth-dir`，也是输入框的初值。
    pub const DEFAULT_CLI_PROXY_API_INPUT: &'static str = "~/.cli-proxy-api";

    pub fn pool(&self, source: PoolSource) -> &BatchPool {
        match source {
            PoolSource::CliProxyApi => &self.cli_proxy_api,
            PoolSource::Sub2Api => &self.sub2api,
        }
    }

    pub fn pool_mut(&mut self, source: PoolSource) -> &mut BatchPool {
        match source {
            PoolSource::CliProxyApi => &mut self.cli_proxy_api,
            PoolSource::Sub2Api => &mut self.sub2api,
        }
    }

    /// 弹窗重开：清单、勾选与进度清空，输入框里填过的留着。
    pub fn reset(&mut self) {
        self.cli_proxy_api.scan = None;
        self.cli_proxy_api.error = None;
        self.sub2api.scan = None;
        self.sub2api.error = None;
        self.selected.clear();
        self.unchecked.clear();
        self.scanning = None;
        self.queue.clear();
        self.done = 0;
        self.failed.clear();
    }

    pub fn set_input(&mut self, source: PoolSource, text: String) {
        if self.pool(source).input != text {
            self.pool_mut(source).scan = None;
            self.pool_mut(source).error = None;
            self.selected.retain(|pick| pick.source != source);
            self.unchecked.retain(|pick| pick.source != source);
        }
        self.pool_mut(source).input = text;
    }

    pub fn scan_failed(&mut self, source: PoolSource, error: String) {
        self.pool_mut(source).error = Some(error);
    }

    /// 新清单落地：还认得的勾选留着；新出现的、库里还没有的默认勾上。
    pub fn apply_scan(&mut self, scan: PoolScan) {
        let source = scan.source;
        let keys: Vec<&str> = scan.candidates.iter().map(|row| row.key.as_str()).collect();
        let listed = |pick: &PoolPick| pick.source != source || keys.contains(&pick.key.as_str());
        self.selected.retain(&listed);
        self.unchecked.retain(&listed);
        for row in &scan.candidates {
            let pick = PoolPick {
                source,
                key: row.key.clone(),
            };
            if !row.already_imported
                && !self.selected.contains(&pick)
                && !self.unchecked.contains(&pick)
            {
                self.selected.push(pick);
            }
        }
        self.pool_mut(source).error = None;
        self.pool_mut(source).scan = Some(scan);
    }

    pub fn is_checked(&self, pick: &PoolPick) -> bool {
        self.selected.contains(pick)
    }

    /// 勾选的按清单顺序排：先 CLIProxyAPI 后 sub2api，各按扫出来的行序。导入走这个顺序，
    /// 不看勾选的先后。
    pub fn in_list_order(&self) -> Vec<PoolPick> {
        let mut ordered = Vec::with_capacity(self.selected.len());
        for source in [PoolSource::CliProxyApi, PoolSource::Sub2Api] {
            for row in self
                .pool(source)
                .scan
                .iter()
                .flat_map(|scan| scan.candidates.iter())
            {
                let pick = PoolPick {
                    source,
                    key: row.key.clone(),
                };
                if self.selected.contains(&pick) {
                    ordered.push(pick);
                }
            }
        }
        // 清单里已经找不到的勾选（清单换过）：排在最后，导的时候由域层报「没有这一条了」。
        let mut stray: Vec<PoolPick> = self
            .selected
            .iter()
            .filter(|pick| !ordered.contains(pick))
            .cloned()
            .collect();
        ordered.append(&mut stray);
        ordered
    }

    pub fn toggle(&mut self, pick: PoolPick, on: bool) {
        self.selected.retain(|kept| kept != &pick);
        if on {
            self.unchecked.retain(|kept| kept != &pick);
            self.selected.push(pick);
        } else if !self.unchecked.contains(&pick) {
            self.unchecked.push(pick);
        }
    }

    pub fn candidate(&self, pick: &PoolPick) -> Option<&PoolCandidate> {
        self.pool(pick.source)
            .scan
            .as_ref()?
            .candidates
            .iter()
            .find(|row| row.key == pick.key)
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    /// 报错用的名字：邮箱/账号名，没有就它在池子里的位置（文件名、账号名），再没有就句柄。
    pub fn name_of(&self, pick: &PoolPick) -> String {
        self.candidate(pick)
            .map(|row| {
                let typed = row.label.trim();
                let origin = row.origin.trim();
                let fallback = if !typed.is_empty() {
                    typed
                } else if !origin.is_empty() {
                    origin
                } else {
                    row.key.as_str()
                };
                fallback.to_string()
            })
            .unwrap_or_else(|| pick.key.clone())
    }

    /// 这一轮导入还剩几条没导完（含正在导的那一条）。
    pub fn remaining(&self) -> usize {
        self.queue.len()
    }
}

#[derive(Clone, Debug, Default)]
pub struct AddDialogState {
    pub generation: u64,
    pub agent: Option<String>,
    pub step: AddStep,
    pub login: Option<LoginStart>,
    pub callback: String,
    pub token: String,
    pub oauth_mode: String,
    pub idc_region: String,
    pub idc_start_url: String,
    pub error: Option<String>,
    pub busy: Option<AddBusy>,
    pub copied: bool,
    pub copied_code: bool,
    pub copy_revision: u64,
    pub batch: BatchImportState,
}

impl AddDialogState {
    pub fn is_open(&self) -> bool {
        self.agent.is_some()
    }

    pub fn open(&mut self, agent: Option<&str>) {
        self.generation = self.generation.wrapping_add(1);
        self.agent = agent.map(str::to_string);
        self.step = AddStep::OAuth;
        self.login = None;
        self.callback.clear();
        self.token.clear();
        self.oauth_mode.clear();
        self.idc_region.clear();
        self.idc_start_url.clear();
        self.error = None;
        self.busy = None;
        self.batch.reset();
        self.clear_copy();
    }

    pub(super) fn clear_copy(&mut self) {
        self.copy_revision = self.copy_revision.wrapping_add(1);
        self.copied = false;
        self.copied_code = false;
    }

    pub fn close(&mut self) {
        self.open(None);
    }

    pub fn select_step(&mut self, step: AddStep) {
        if self.step != step {
            self.generation = self.generation.wrapping_add(1);
            self.busy = None;
            self.login = None;
            self.callback.clear();
        }
        self.step = step;
    }
}

pub fn supports_oauth_for(agent: Option<&AgentRow>) -> bool {
    match agent {
        Some(row) => row.supports_oauth != Some(false),
        None => true,
    }
}

pub fn supports_api_key_for(agent: Option<&AgentRow>) -> bool {
    agent.is_some_and(|row| row.supports_api_key == Some(true))
}

pub fn default_oauth_mode_for(agent: Option<&AgentRow>) -> String {
    agent
        .and_then(|row| row.oauth_modes.as_ref())
        .and_then(|modes| modes.first())
        .map(|mode| mode.id.clone())
        .unwrap_or_default()
}

/// 一轮批量导入怎么收的场。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchOutcome {
    /// 没什么可报的：队列是空的（不该走到收场）。
    Nothing,
    Imported(usize),
    Failed { count: usize, last: String },
}

impl BatchOutcome {
    /// 收场的那句话：成功是 toast；失败是错误横幅的抬头，最后一条原因由横幅另起接在后面。
    pub fn text(&self, locale: Locale) -> String {
        match self {
            Self::Imported(count) => {
                tf(locale, "accountsPage.poolImported", &[("count", &count.to_string())])
            }
            Self::Failed { count, .. } => tf(
                locale,
                "accountsPage.poolImportFailed",
                &[("count", &count.to_string())],
            ),
            Self::Nothing => String::new(),
        }
    }
}

/// 收场话由导成的条数与没导进去的名单定：有失败先报失败。
pub fn outcome_of(done: usize, failed: &[(String, String)]) -> BatchOutcome {
    match failed.last() {
        Some((_, last)) => BatchOutcome::Failed {
            count: failed.len(),
            last: last.clone(),
        },
        None if done > 0 => BatchOutcome::Imported(done),
        None => BatchOutcome::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_error_keys_and_defaults() {
        assert!(is_form_error(Some(FORM_NEED_CALLBACK)));
        assert!(is_form_error(Some(FORM_NEED_API_KEY)));
        assert!(!is_form_error(Some("accountsPage.other")));
        assert!(!is_form_error(None));
        let mut state = AddDialogState::default();
        assert!(!state.is_open());
        state.open(Some("codex"));
        assert!(state.is_open());
        assert_eq!(state.step, AddStep::OAuth);
        state.select_step(AddStep::Token);
        state.close();
        assert!(!state.is_open());
        assert_eq!(state.step, AddStep::OAuth);
    }

    #[test]
    fn supports_flags_and_tabs() {
        let row = AgentRow {
            id: "x".into(),
            display_name: "X".into(),
            supports_oauth: Some(false),
            supports_api_key: Some(true),
            ..Default::default()
        };
        assert!(!supports_oauth_for(Some(&row)));
        assert!(supports_api_key_for(Some(&row)));
    }

    #[test]
    fn a_new_scan_checks_what_is_new_and_keeps_what_the_user_picked() {
        let mut batch = BatchImportState::default();
        assert_eq!(batch.cli_proxy_api.input, "~/.cli-proxy-api");
        assert!(batch.sub2api.input.is_empty());
        let scan = |source: PoolSource, rows: &[(&str, bool)]| PoolScan {
            source,
            candidates: rows
                .iter()
                .map(|(key, already)| PoolCandidate {
                    key: (*key).to_string(),
                    source,
                    already_imported: *already,
                    ..Default::default()
                })
                .collect(),
            skipped: Vec::new(),
        };
        let pick = |key: &str| PoolPick {
            source: PoolSource::CliProxyApi,
            key: key.to_string(),
        };

        batch.apply_scan(scan(PoolSource::CliProxyApi, &[("a", false), ("b", true)]));
        // 库里没有的默认勾上；已经导过的默认不勾。
        assert_eq!(batch.selected, vec![pick("a")]);
        batch.toggle(pick("b"), true);
        batch.toggle(pick("a"), false);
        assert_eq!(batch.selected, vec![pick("b")]);

        // 重新扫描：用户勾的 b 留着，新出现的 c 勾上，不在清单里的勾选丢掉。
        batch.toggle(pick("gone"), true);
        batch.apply_scan(scan(PoolSource::CliProxyApi, &[("a", false), ("b", false), ("c", false)]));
        assert_eq!(batch.selected, vec![pick("b"), pick("c")]);

        // 另一个池子的勾选不受影响。
        batch.apply_scan(scan(PoolSource::Sub2Api, &[("s", false)]));
        assert_eq!(batch.selected_count(), 3);

        // 取消再勾回，勾选的先后变了；导入的顺序不变，仍是清单顺序。
        batch.toggle(pick("c"), false);
        batch.toggle(pick("c"), true);
        assert_eq!(batch.selected.last(), Some(&pick("c")));
        let listed: Vec<(PoolSource, String)> = batch
            .in_list_order()
            .into_iter()
            .map(|pick| (pick.source, pick.key))
            .collect();
        assert_eq!(
            listed,
            [
                (PoolSource::CliProxyApi, "b".to_string()),
                (PoolSource::CliProxyApi, "c".to_string()),
                (PoolSource::Sub2Api, "s".to_string()),
            ]
        );
    }

    #[test]
    fn changing_the_input_drops_that_pools_list_and_picks() {
        let mut state = AddDialogState::default();
        state.batch.apply_scan(PoolScan {
            source: PoolSource::Sub2Api,
            candidates: vec![PoolCandidate {
                key: "0:x".into(),
                source: PoolSource::Sub2Api,
                ..Default::default()
            }],
            skipped: Vec::new(),
        });
        assert_eq!(batch_of(&state).selected_count(), 1);
        state.batch.scan_failed(PoolSource::CliProxyApi, "no directory".into());

        state
            .batch
            .set_input(PoolSource::Sub2Api, "/tmp/export.json".into());
        assert!(state.batch.sub2api.scan.is_none());
        assert_eq!(state.batch.selected_count(), 0);
        // 同一个值再写一遍不算改。
        state.batch.apply_scan(PoolScan {
            source: PoolSource::Sub2Api,
            ..Default::default()
        });
        state
            .batch
            .set_input(PoolSource::Sub2Api, "/tmp/export.json".into());
        assert!(state.batch.sub2api.scan.is_some());
        // 报错留在另一池，输入没动它。
        assert_eq!(
            state.batch.cli_proxy_api.error.as_deref(),
            Some("no directory")
        );
    }

    fn batch_of(state: &AddDialogState) -> &BatchImportState {
        &state.batch
    }

    #[test]
    fn reopening_the_dialog_clears_the_lists_and_keeps_what_was_typed() {
        let mut state = AddDialogState::default();
        state
            .batch
            .set_input(PoolSource::CliProxyApi, "/elsewhere/auth".into());
        state.batch.apply_scan(PoolScan {
            source: PoolSource::CliProxyApi,
            candidates: vec![PoolCandidate::default()],
            skipped: Vec::new(),
        });
        state.batch.queue.push(PoolPick {
            source: PoolSource::CliProxyApi,
            key: "k".into(),
        });
        state.batch.done = 3;
        state.batch.failed.push(("k".into(), "boom".into()));
        state.open(Some("codex"));
        assert_eq!(state.batch.cli_proxy_api.input, "/elsewhere/auth");
        assert!(state.batch.cli_proxy_api.scan.is_none());
        assert!(state.batch.selected.is_empty());
        assert_eq!(state.batch.remaining(), 0);
        assert_eq!(state.batch.done, 0);
        assert!(state.batch.failed.is_empty());
    }
}
