# 凭据池的夹具

**全是合成的，没有一份来自真实文件。** 开发机两个工具都没装（2026-12-20），这些形状是照两边源码里的结构体写的；令牌、邮箱、账号 id 全是编的。第一次对着真实的 CLIProxyAPI 目录或 sub2api 导出导入，就是它的验证：形状有出入，按真实文件脱敏落盘替换这里，并改 [`crate::pool`](../../../src/pool/mod.rs) 的解析。

| 目录 | 照的是哪个版本 | 各家的形状出自 |
| --- | --- | --- |
| `cli-proxy-api/` | CLIProxyAPI `v8` 分支 `bdfbde680ea9ab11d8d8565cf4dc451234caea05` | 文件是 `sdk/auth/filestore.go` 的 `Save` 摊平的 `Auth.Metadata` 一层；各家的键见 [`src/pool/cli_proxy_api.rs`](../../../src/pool/cli_proxy_api.rs) 模块头的表 |
| `sub2api/` | sub2api `main` `fd2cd2e02eb9d99059b4f32a175a044f060eb21f` | `backend/internal/handler/admin/account_data.go` 的 `DataPayload` / `DataAccount`；前端存下来的文件名是 `sub2api-account-<时间>.json`，内容就是脱了响应信封的载荷（`frontend/src/views/admin/AccountsView.vue` 的 `handleExportData`）；`credentials` 里的键见 [`src/pool/sub2api.rs`](../../../src/pool/sub2api.rs) 模块头的表 |

`cli-proxy-api/` 里一个文件对应真实 auth-dir 里的一个账号；真实文件名是 CPA 自己起的（`codex-<email>.json`、`devin-<user>.json` 这类），用例把它们拷进临时目录时才改名。`gemini.json` 与 `kimi.json` 是带不进来的那两家（gemini 已移除，D-119；kimi 没有对应的客户端）。

`sub2api/export.json` 里有意混着五种能导入的、三种带不进来的（`setup-token`、`gemini`、供应商平台的 API key）和一条没有令牌的；过期时刻两种写法都有（openai / grok 是 RFC 3339，anthropic / antigravity 是 unix 秒的字符串）。

取舍见 [D-143](../../../../../docs/decisions.md#d-143账号可以从第三方凭据池只读导入cli-proxyapi-sub2api)，面向使用者的说明见 [Accounts](../../../../../docs/features/accounts/README.md#从其它工具导入cli-proxyapi-sub2api)。
