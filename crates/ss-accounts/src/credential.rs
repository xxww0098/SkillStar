//! 账号拿什么证明自己。
//!
//! 受管账号一直只有一种凭据：一套 OAuth 令牌。OpenCode 是第一家同一张凭据表里
//! 既有 OAuth 登录、又有 API key 的（官方客户端 `opencode` 这一个 integration 挂两种
//! 认证方式：设备授权，与「API key (service account)」）。
//!
//! 种类记在账号记录上，跟着令牌穿过导入、额度读取与切号写回。API key 存在 access
//! token 的位置上：不过期、不刷新，被拒了只能重新粘贴；额度和身份两种各读各的端点
//! （`usage::fetch::opencode`）。

use serde::{Deserialize, Serialize};

/// 这一行账号是一套 OAuth 令牌，还是一枚 API key。
///
/// 序列化成 `"oauth"` 与 `"api-key"`：账号库、桥与界面读的是同一串（kebab-case 的自动
/// 改名会把 `OAuth` 写成 `o-auth`，所以两个名字都写死）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CredentialKind {
    /// OAuth 令牌：会过期，能刷新。这个字段出现之前的每一条记录都是这一种，所以是缺省值。
    #[default]
    #[serde(rename = "oauth")]
    OAuth,
    /// API key：不过期也不刷新，失效了只能重新粘贴。
    #[serde(rename = "api-key")]
    ApiKey,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_row_reads_as_oauth() {
        // 字段出现之前存的记录没有这一项：读出来是 OAuth，不是错误。
        #[derive(serde::Deserialize)]
        struct Row {
            #[serde(default)]
            credential_kind: CredentialKind,
        }
        let row: Row = serde_json::from_str("{}").expect("a row without the field");
        assert_eq!(row.credential_kind, CredentialKind::OAuth);
    }

    #[test]
    fn the_kind_is_spelled_the_way_the_ui_reads_it() {
        let json = serde_json::to_string(&CredentialKind::ApiKey).expect("json");
        assert_eq!(json, "\"api-key\"");
        assert_eq!(serde_json::to_string(&CredentialKind::OAuth).expect("json"), "\"oauth\"");
        let decoded: CredentialKind = serde_json::from_str("\"api-key\"").expect("round trip");
        assert_eq!(decoded, CredentialKind::ApiKey);
    }
}
