// 账号添加弹窗私有双语文案（Kiro Portal/IdC、ZCode Z.ai/BigModel 等能力选项，与收 API key
// 的 agent 的粘贴页说法），
// 不修改共享 services/translation.ts，保持 zh-CN 与 en 严格对齐。

import { locale, type Locale } from "../../services/locale";

const STRINGS: Record<Locale, Record<string, string>> = {
  "zh-CN": {
    "addDialog.oauthModeLabel": "登录方式",
    "addDialog.idcRegionLabel": "AWS Region",
    "addDialog.idcRegionPlaceholder": "us-east-1",
    "addDialog.idcStartUrlLabel": "Start URL（可选）",
    "addDialog.idcStartUrlPlaceholder": "留空使用 AWS Builder ID 默认地址",
    "addDialog.idcStartUrlHint": "企业 IAM Identity Center 填写 https://*.awsapps.com/start",
    // 收 API key 的 agent（OpenCode）：同一个粘贴页，说法从「令牌」换成「API key」。
    "addDialog.apiKeyTab": "API key / JSON",
    "addDialog.apiKeyEntry": "导入 API key",
    "addDialog.apiKeyEntryHint":
      "粘贴在 OpenCode Console（opencode.ai/console）创建的 API key，或官方客户端凭据的 JSON",
    "addDialog.apiKeyLabel": "API key",
    "addDialog.apiKeyPlaceholder": "API key / 凭据 JSON",
    "addDialog.apiKeyHint": "key 在本机核验后写入账号库，不会发到别处。",
  },
  en: {
    "addDialog.oauthModeLabel": "Login Method",
    "addDialog.idcRegionLabel": "AWS Region",
    "addDialog.idcRegionPlaceholder": "us-east-1",
    "addDialog.idcStartUrlLabel": "Start URL (Optional)",
    "addDialog.idcStartUrlPlaceholder": "Leave blank for AWS Builder ID default",
    "addDialog.idcStartUrlHint": "For enterprise IAM Identity Center, enter https://*.awsapps.com/start",
    "addDialog.apiKeyTab": "API key / JSON",
    "addDialog.apiKeyEntry": "Import an API key",
    "addDialog.apiKeyEntryHint":
      "Paste an API key created in the OpenCode Console (opencode.ai/console), or the official client's credential JSON",
    "addDialog.apiKeyLabel": "API key",
    "addDialog.apiKeyPlaceholder": "API key / JSON",
    "addDialog.apiKeyHint":
      "The key is verified on this machine and stored in the account vault; it is not sent anywhere else.",
  },
};

export function dt(key: string): string {
  const cur = locale();
  const alt: Locale = cur === "zh-CN" ? "en" : "zh-CN";
  return STRINGS[cur][key] ?? STRINGS[alt][key] ?? key;
}
