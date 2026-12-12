//! 受管 Agent 的单一静态描述表（SSOT）。
//!
//! 账号域（`oauth` / `usage` / `switch` / `token_import`）与 GUI 桥元数据
//! （展示名、`supportsOauth`、`localSource`）全部从 [spec] 派发，新增一家
//! agent 时只需按 `Agent` 枚举的穷尽分支在此登记一栏，不再在多个子域维护
//! 平行 `SUPPORTED_AGENTS` 列表与字符串 `match`。

use std::path::PathBuf;

use serde_json::Value;

use crate::checkin;
use crate::checkin::CheckInDispatch;
use crate::error::AccountResult;
use crate::oauth::error::OAuthResult;
use crate::oauth::session::StartOptions;
use crate::oauth::{self, DEFAULT_REFRESH_SKEW_SECONDS, Identity, TokenSet};
use crate::reset_card::{self, ResetCardDispatch};
use crate::switch::paths::PathRoots;
use crate::switch::{self, ClientSnapshot, LocalCredential, SwitchOutcome, SwitchRequest};
use crate::usage::credentials::{Credentials, UsageOutcome};
use crate::usage::error::UsageResult;
use crate::usage::fetch;
use crate::{Agent, identity};

/// 与 `Agent::supported()` 同序的受管 agent registry id 列表。
#[cfg(test)]
pub(crate) const SUPPORTED_IDS: [&str; 12] = [
    "codex",
    "claude-code",
    "cursor",
    "antigravity",
    "grok",
    "kiro",
    "zcode",
    "devin-desktop",
    "workbuddy",
    "qoder-cn",
    "opencode",
    "deepseek",
];

/// OAuth 登录与刷新能力分派。
pub(crate) struct OAuthDispatch {
    pub(crate) supported: bool,
    pub(crate) refresh_skew_seconds: i64,
    pub(crate) start: fn(&str, &StartOptions) -> OAuthResult<oauth::agents::Started>,
    pub(crate) refresh: fn(&TokenSet, Option<&Value>) -> OAuthResult<TokenSet>,
}

/// 本地客户端凭据切换能力分派。
pub(crate) struct SwitchDispatch {
    /// 切号写回做不做。客户端的登录不由 SkillStar 写的 agent 记 `false`：`write` 只会
    /// 拒绝，界面也不出可点的切换。目前每一家都能切（WorkBuddy 自 D-130 起也是），没有
    /// 记 `false` 的；这一位与它派生出的界面入口留作机制。
    pub(crate) supported: bool,
    pub(crate) credential_path: fn(&PathRoots) -> PathBuf,
    pub(crate) write: fn(&PathRoots, &SwitchRequest<'_>) -> AccountResult<SwitchOutcome>,
    pub(crate) read: fn(&PathRoots, switch::ReadPurpose) -> AccountResult<Option<LocalCredential>>,
    pub(crate) snapshot: fn(&PathRoots) -> AccountResult<ClientSnapshot>,
    pub(crate) live_identity: fn(&Identity) -> Option<String>,
    /// 读不出客户端的令牌时，它的存储里明文写着「在服务谁」的那一点身份（WorkBuddy 开着
    /// 凭据保护又读不到主密钥时，只剩 uid）。够给「当前」做记号，不够导入；没有就回
    /// `None`，读不出就是读不出。
    pub(crate) identity_without_tokens: fn(&PathRoots) -> Option<Identity>,
}

/// 只在启动时读凭据的桌面客户端：切号写完它还显示旧账号，要重启才换过来（D-131）。
///
/// 登记在这里的意思是「取证过它确实只在启动时读凭据」。再接一家之前先取证，别按猜测登记：
/// 热加载的客户端不需要重启，给了入口只会白打断用户一次。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DesktopClient {
    /// 提示里叫它什么。
    pub(crate) display_name: &'static str,
    /// macOS 上应用包的名字（`Antigravity.app`）。进程表按它认出从这份包里起来的每一个进程。
    pub(crate) macos_bundle: &'static str,
    /// 应用包里主程序的名字（`Contents/MacOS/` 下那一个）。
    pub(crate) macos_executable: &'static str,
}

/// Antigravity 的桌面端：2.x 只在启动时读系统凭据里的会话（常驻 sidecar `language_server`
/// 的内存），运行中还会把旧会话写回去（D-120 的背景里取证）。
const ANTIGRAVITY_DESKTOP: DesktopClient = DesktopClient {
    display_name: "Antigravity",
    macos_bundle: "Antigravity.app",
    macos_executable: "Antigravity",
};

/// 单个受管 Agent 的完整能力与子域描述符。
pub(crate) struct AgentSpec {
    pub(crate) id: &'static str,
    pub(crate) display_name: &'static str,
    pub(crate) local_source: &'static str,
    /// 这一家除了登录还有「粘贴一枚 API key」这条路（[`crate::CredentialKind::ApiKey`]）。
    /// 没有的 agent 只有 OAuth 令牌一种凭据。
    pub(crate) api_key: bool,
    pub(crate) oauth: OAuthDispatch,
    pub(crate) usage: fn(&Credentials) -> UsageResult<UsageOutcome>,
    pub(crate) switch: SwitchDispatch,
    pub(crate) provider_account_id: fn(&str, Option<&str>) -> Option<String>,
    /// 每日签到：查今天的状态与领取。没有的 agent 不出签到行。
    pub(crate) check_in: Option<CheckInDispatch>,
    /// 花掉一张重置卡。没有的 agent 只读展示卡的数量与到期时刻（Antigravity 仍只读：
    /// 领取要带每张卡自己的 id，读取链路还没记它，也没有真实样本）。
    pub(crate) reset_card: Option<ResetCardDispatch>,
    /// 只在启动时读凭据的桌面客户端：切号后给「重启客户端」的入口（D-131）。没有的
    /// agent 切号写完就生效，或者根本没有要重启的桌面端。
    pub(crate) desktop: Option<DesktopClient>,
}

/// 按 [Agent] 返回唯一的静态描述符（穷尽匹配，新增枚举项时由编译器强制补齐）。
pub(crate) fn spec(agent: Agent) -> AgentSpec {
    match agent {
        Agent::Codex => AgentSpec {
            id: "codex",
            display_name: "Codex",
            api_key: false,
            local_source: "~/.codex/auth.json",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::codex::start,
                refresh: |tokens, _| oauth::agents::codex::refresh(tokens),
            },
            usage: fetch::codex::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::codex::credential_path,
                write: switch::codex::write,
                read: |roots, _| switch::codex::read(roots),
                snapshot: switch::codex::snapshot,
                live_identity: switch::codex::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: codex_account_id,
            desktop: None,
            check_in: None,
            // 后端挑下一张可用的卡，回满全部限额（`reset_card::codex`）。
            reset_card: Some(ResetCardDispatch {
                spend: reset_card::codex::spend,
            }),
        },
        Agent::ClaudeCode => AgentSpec {
            id: "claude-code",
            display_name: "Claude Code",
            api_key: false,
            local_source: "~/.claude/.credentials.json",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::claude_code::start,
                refresh: |tokens, _| oauth::agents::claude_code::refresh(tokens),
            },
            usage: fetch::claude_code::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::claude_code::credential_path,
                write: switch::claude_code::write,
                read: |roots, _| switch::claude_code::read(roots),
                snapshot: switch::claude_code::snapshot,
                live_identity: switch::claude_code::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: no_account_id,
            desktop: None,
            check_in: None,
            reset_card: None,
        },
        Agent::Cursor => AgentSpec {
            id: "cursor",
            display_name: "Grok Build",
            api_key: false,
            local_source: "Grok Build state.vscdb",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::cursor::start,
                refresh: |tokens, _| oauth::agents::cursor::refresh(tokens),
            },
            usage: fetch::cursor::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::cursor::credential_path,
                write: switch::cursor::write,
                read: switch::cursor::read_for,
                snapshot: switch::cursor::snapshot,
                live_identity: switch::cursor::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: |access_token, _| identity::jwt_subject_tail(access_token),
            desktop: None,
            check_in: None,
            reset_card: None,
        },
        Agent::Antigravity => AgentSpec {
            id: "antigravity",
            display_name: "Antigravity",
            api_key: false,
            local_source: "Antigravity Keychain / state.vscdb",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: oauth::agents::antigravity::REFRESH_SKEW_SECONDS,
                start: oauth::agents::antigravity::start,
                refresh: |tokens, _| oauth::agents::antigravity::refresh(tokens),
            },
            usage: fetch::antigravity::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::antigravity::credential_path,
                write: switch::antigravity::write,
                read: |roots, _| switch::antigravity::read(roots),
                snapshot: switch::antigravity::snapshot,
                live_identity: switch::antigravity::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: no_account_id,
            desktop: Some(ANTIGRAVITY_DESKTOP),
            check_in: None,
            reset_card: None,
        },
        Agent::Grok => AgentSpec {
            id: "grok",
            display_name: "Grok",
            api_key: false,
            local_source: "~/.grok/auth.json",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::grok::start,
                refresh: |tokens, _| oauth::agents::grok::refresh(tokens),
            },
            usage: fetch::grok::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::grok::credential_path,
                write: switch::grok::write,
                read: |roots, _| switch::grok::read(roots),
                snapshot: switch::grok::snapshot,
                live_identity: switch::grok::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: grok_account_id,
            desktop: None,
            check_in: None,
            reset_card: None,
        },
        Agent::Kiro => AgentSpec {
            id: "kiro",
            display_name: "Kiro",
            api_key: false,
            local_source: "~/.aws/sso/cache/kiro-auth-token.json",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: oauth::agents::kiro::REFRESH_SKEW_SECONDS,
                start: oauth::agents::kiro::start,
                refresh: oauth::agents::kiro::refresh,
            },
            usage: fetch::kiro::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::kiro::credential_path,
                write: switch::kiro::write,
                read: |roots, _| switch::kiro::read(roots),
                snapshot: switch::kiro::snapshot,
                live_identity: switch::kiro::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: kiro_account_id,
            desktop: None,
            check_in: None,
            reset_card: None,
        },
        Agent::Zcode => AgentSpec {
            id: "zcode",
            display_name: "ZCode",
            api_key: false,
            local_source: "~/.zcode/v2/credentials.json",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::zcode::start,
                refresh: oauth::agents::zcode::refresh,
            },
            usage: fetch::zcode::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::zcode::credential_path,
                write: switch::zcode::write,
                read: |roots, _| switch::zcode::read(roots),
                snapshot: switch::zcode::snapshot,
                live_identity: switch::zcode::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: no_account_id,
            desktop: None,
            check_in: None,
            // 两类卡各回满一个窗口：5 小时或周，由用户点的时候挑（`reset_card::zcode`）。
            reset_card: Some(ResetCardDispatch {
                spend: reset_card::zcode::spend,
            }),
        },
        Agent::DevinDesktop => AgentSpec {
            id: "devin-desktop",
            display_name: "Devin",
            api_key: false,
            local_source: "~/.local/share/devin/credentials.toml",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::devin::start,
                refresh: |tokens, _| oauth::agents::devin::refresh(tokens),
            },
            usage: fetch::devin::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::devin::credential_path,
                write: switch::devin::write,
                read: |roots, _| switch::devin::read(roots),
                snapshot: switch::devin::snapshot,
                live_identity: switch::devin::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            provider_account_id: no_account_id,
            desktop: None,
            check_in: None,
            reset_card: None,
        },
        Agent::Workbuddy => AgentSpec {
            id: "workbuddy",
            display_name: "Workbuddy CN",
            api_key: false,
            local_source: "CodeBuddyExtension auth/workbuddy-desktop.info",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::workbuddy::start,
                // 刷新即轮换 refresh token：客户端若拿着同一套会话，刷完要把新令牌交给它
                // （D-130）。每条刷新 WorkBuddy 令牌的路径都从这里过。
                refresh: switch::workbuddy::refresh,
            },
            usage: fetch::workbuddy::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::workbuddy::credential_path,
                write: switch::workbuddy::write,
                read: |roots, _| switch::workbuddy::read(roots),
                snapshot: switch::workbuddy::snapshot,
                live_identity: switch::workbuddy::live_identity,
                identity_without_tokens: switch::workbuddy::sealed_identity,
            },
            provider_account_id: workbuddy_account_id,
            desktop: None,
            // 「Buddy 加油站」每天的签到：请求头与额度读取同一份，不带官方的设备令牌。
            check_in: Some(CheckInDispatch {
                status: checkin::workbuddy::status,
                claim: checkin::workbuddy::claim,
            }),
            reset_card: None,
        },
        Agent::QoderCn => AgentSpec {
            id: "qoder-cn",
            display_name: "Qoder CN",
            api_key: false,
            local_source: "~/.qoder-cn/qoder_oauth_creds.json",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::qoder_cn::start,
                refresh: |tokens, _| oauth::agents::qoder_cn::refresh(tokens),
            },
            usage: fetch::qoder_cn::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::qoder_cn::credential_path,
                write: switch::qoder_cn::write,
                read: |roots, _| switch::qoder_cn::read(roots),
                snapshot: switch::qoder_cn::snapshot,
                live_identity: switch::qoder_cn::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            // 设备令牌（`dt-…`）是不透明的，账号 id 只来自上游的答复。
            provider_account_id: no_account_id,
            desktop: None,
            check_in: Some(CheckInDispatch {
                status: checkin::qoder_cn::status,
                claim: checkin::qoder_cn::claim,
            }),
            reset_card: None,
        },
        Agent::Opencode => AgentSpec {
            id: "opencode",
            display_name: "OpenCode",
            local_source: "~/.local/share/opencode/opencode.db",
            api_key: true,
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::opencode::start,
                refresh: oauth::agents::opencode::refresh,
            },
            usage: fetch::opencode::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::opencode::credential_path,
                write: switch::opencode::write,
                read: switch::opencode::read_for,
                snapshot: switch::opencode::snapshot,
                live_identity: switch::opencode::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            // 令牌与 key 都是不透明的，账号 id 只来自上游的答复（`/api/user`、`/api/v2/me`）。
            provider_account_id: no_account_id,
            desktop: None,
            check_in: None,
            reset_card: None,
        },
        Agent::Deepseek => AgentSpec {
            id: "deepseek",
            display_name: "DeepSeek",
            api_key: false,
            local_source: "~/.dsh/.credentials.yaml",
            oauth: OAuthDispatch {
                supported: true,
                refresh_skew_seconds: DEFAULT_REFRESH_SKEW_SECONDS,
                start: oauth::agents::deepseek::start,
                // 登录换到的令牌不过期：手上有就原样交回，没有就要重新登录。
                refresh: |tokens, _| oauth::agents::deepseek::refresh(tokens),
            },
            usage: fetch::deepseek::fetch,
            switch: SwitchDispatch {
                supported: true,
                credential_path: switch::deepseek::credential_path,
                write: switch::deepseek::write,
                read: |roots, _| switch::deepseek::read(roots),
                snapshot: switch::deepseek::snapshot,
                live_identity: switch::deepseek::live_identity,
                identity_without_tokens: switch::no_identity_without_tokens,
            },
            // 令牌是不透明的，账号 id 只来自平台的答复（`users/current`）。
            provider_account_id: no_account_id,
            // 官方客户端监视着凭据文件、防抖后重读：切号写完就生效，不用重启。
            desktop: None,
            check_in: None,
            reset_card: None,
        },
    }
}

/// WorkBuddy 的 access token 是 JWT，`sub` 就是账号的 uid（2026-12-06 真机核对）：
/// 粘贴进来的裸令牌据此认出账号，与浏览器登录进来的同一个 uid 落在同一行。
fn workbuddy_account_id(access_token: &str, _id_token: Option<&str>) -> Option<String> {
    identity::jwt_claim(access_token, "sub")
}

fn no_account_id(_access_token: &str, _id_token: Option<&str>) -> Option<String> {
    None
}

fn grok_account_id(access_token: &str, id_token: Option<&str>) -> Option<String> {
    jwt_account_id(access_token, id_token, &["user_id", "sub", "principal_id"])
}

fn kiro_account_id(access_token: &str, id_token: Option<&str>) -> Option<String> {
    jwt_account_id(access_token, id_token, &["sub", "userId", "user_id"])
}

fn jwt_account_id(access_token: &str, id_token: Option<&str>, keys: &[&str]) -> Option<String> {
    id_token
        .into_iter()
        .chain(std::iter::once(access_token))
        .find_map(|token| {
            keys.iter()
                .find_map(|key| identity::jwt_claim(token, key))
        })
}

fn codex_account_id(access_token: &str, id_token: Option<&str>) -> Option<String> {
    id_token
        .and_then(|token| {
            identity::jwt_nested_claim(token, "https://api.openai.com/auth", "chatgpt_account_id")
        })
        .or_else(|| {
            identity::jwt_nested_claim(
                access_token,
                "https://api.openai.com/auth",
                "chatgpt_account_id",
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn specs_match_supported_agents_order_and_uniqueness() {
        let ids: Vec<&str> = Agent::supported().iter().map(|agent| agent.id()).collect();
        assert_eq!(ids, SUPPORTED_IDS);

        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "duplicate agent ids");

        for agent in Agent::supported() {
            assert_eq!(Agent::from_id(agent.id()).expect("roundtrip"), *agent);
            assert!(!agent.display_name().is_empty(), "{}", agent.id());
            assert!(!agent.local_source().is_empty(), "{}", agent.id());
        }
    }

    #[test]
    fn qoder_cn_and_workbuddy_have_a_check_in() {
        let checking_in: Vec<&str> = Agent::supported()
            .iter()
            .filter(|agent| agent.supports_check_in())
            .map(|agent| agent.id())
            .collect();
        assert_eq!(checking_in, ["workbuddy", "qoder-cn"]);
    }

    #[test]
    fn codex_and_zcode_can_spend_a_reset_card() {
        // 能花的只有这两家；Antigravity 读得到卡但不能花（领取要带每张卡自己的 id），
        // 没有重置卡的那几家更不能。
        let spending: Vec<&str> = Agent::supported()
            .iter()
            .filter(|agent| agent.supports_reset_card())
            .map(|agent| agent.id())
            .collect();
        assert_eq!(spending, ["codex", "zcode"]);
    }

    #[test]
    fn workbuddy_refreshes_through_the_hand_back() {
        // 这一家刷新即轮换：注册表里的刷新必须是「换到新令牌后交还客户端」的那一层，不是
        // 裸的协议刷新——少了交还，共用一套会话的客户端下一次刷新就会被拒。
        let hands_back: fn(&TokenSet, Option<&Value>) -> OAuthResult<TokenSet> =
            switch::workbuddy::refresh;
        assert!(std::ptr::fn_addr_eq(
            spec(Agent::Workbuddy).oauth.refresh,
            hands_back
        ));
    }

    #[test]
    fn opencode_is_the_one_agent_with_an_api_key_leg() {
        // 只有它的官方客户端在同一张凭据表里收 API key；别家都只有 OAuth 令牌一种凭据。
        let keyed: Vec<&str> = Agent::supported()
            .iter()
            .filter(|agent| agent.supports_api_key())
            .map(|agent| agent.id())
            .collect();
        assert_eq!(keyed, ["opencode"]);
    }

    #[test]
    fn every_agent_can_be_switched() {
        // WorkBuddy 自 D-130 起也写回客户端：现在没有记「切不了」的 agent。新增一家客户端的
        // 登录不由 SkillStar 写的，把这里改成点名它的清单。
        let unswitchable: Vec<&str> = Agent::supported()
            .iter()
            .filter(|agent| !agent.supports_switch())
            .map(|agent| agent.id())
            .collect();
        assert!(unswitchable.is_empty(), "{unswitchable:?}");
    }

    #[test]
    fn antigravity_is_the_one_client_that_needs_a_restart_after_a_switch() {
        // 只有取证过「桌面端只在启动时读凭据」的那一家才登记（D-131）。再接一家之前先取证。
        let restartable: Vec<&str> = Agent::supported()
            .iter()
            .filter(|agent| spec(**agent).desktop.is_some())
            .map(|agent| agent.id())
            .collect();
        assert_eq!(restartable, ["antigravity"]);

        let desktop = spec(Agent::Antigravity).desktop.expect("antigravity");
        assert_eq!(desktop.display_name, "Antigravity");
        assert_eq!(desktop.macos_bundle, "Antigravity.app");
        assert_eq!(desktop.macos_executable, "Antigravity");
    }
}
