// 凭据种类（OAuth 登录 / API key）在账号页的落点。OpenCode 是第一家两种凭据都收的：
// 种类跟着账号视图过来，卡片上是一枚徽章，添加弹窗的粘贴页对它说「API key」，凭据失效
// 时说「重新粘贴」而不是「重新授权」。两半：纯逻辑（种类判定、两句文案、视图逐列比较、
// 右键菜单、品牌底纹）直接单测；界面借 accounts.test.host.tsx 的假桥装置验证。

import { expect, open, test } from "nsh/test";
import { locale, setLocale } from "../../services/locale";
import { t } from "../../services/translation";
import { dt } from "./addDialogStrings";
import { buildAccountContextMenu } from "./accountContextMenu";
import { BRAND_CARD_ATMOSPHERES, resolveBrandMarkKey } from "./brandBackdrop";
import { BRAND_BACKDROP_URIS } from "./brandBackdropData";
import { accountViewEqual, creditText, isApiKey, reauthCopyKeys } from "./logic";
import type { AccountView, Credits } from "./types";

const HOST = "./accounts.test.host.tsx";

/** 装置里那枚 API key 账号的 Zen 余额：1234 美分。 */
const ZEN: Credits = { label: "Zen", remaining: 1234, unlimited: false, unit: "usd-cents" };

type App = Awaited<ReturnType<typeof open>>;

function view(over: Partial<AccountView>): AccountView {
  return {
    id: "a-1",
    agent: "opencode",
    displayName: "x",
    createdAt: 0,
    requiresReauth: false,
    isActive: false,
    ...over,
  };
}

/** 装置读数行里的一个字段（`start:0`、`dialog:opencode:token:idle`）。 */
function field(app: App, name: string): string {
  const readout = app.texts().find((text) => text.startsWith("list:")) ?? "";
  const match = new RegExp(`(?:^| )${name}:([^ ]*)`).exec(readout);
  return match?.[1] ?? "";
}

// ---- 纯逻辑 ---------------------------------------------------------------------

test("a row is an API key only when it says so, and that decides the two sentences", () => {
  const login = view({});
  const key = view({ credentialKind: "api-key" });
  // 这一项出现之前的视图都是登录得来的。
  expect(isApiKey(login)).toBe(false);
  expect(isApiKey(view({ credentialKind: "oauth" }))).toBe(false);
  expect(isApiKey(key)).toBe(true);

  expect(reauthCopyKeys(login)).toEqual({
    needed: "accountsPage.reauthNeeded",
    action: "accountsPage.reauthorize",
  });
  expect(reauthCopyKeys(key)).toEqual({
    needed: "accountsPage.reauthNeededApiKey",
    action: "accountsPage.rePasteApiKey",
  });
});

test("a changed credential kind is a changed row", () => {
  // 逐列比较：种类换了要算一次变化，否则唯一写口会把新视图当成「没变」丢掉。
  const before = view({});
  expect(accountViewEqual(before, view({ credentialKind: "api-key" }))).toBe(false);
  expect(accountViewEqual(before, view({ credentialKind: "oauth" }))).toBe(true);
});

test("the context menu says re-paste for a key and re-authorize for a login", () => {
  const labels = (account: AccountView) =>
    buildAccountContextMenu({ account, onReauth: () => {} }).flatMap((item) =>
      "label" in item ? [item.label] : [],
    );
  const key = labels(view({ requiresReauth: true, credentialKind: "api-key" }));
  expect(key).toContain(t("accountsPage.rePasteApiKey"));
  expect(key).not.toContain(t("accountsPage.reauthorize"));
  const login = labels(view({ requiresReauth: true }));
  expect(login).toContain(t("accountsPage.reauthorize"));
  expect(login).not.toContain(t("accountsPage.rePasteApiKey"));
});

test("the paste page speaks of keys in both languages, only where the agent takes them", () => {
  expect(locale()).toBe("zh-CN");
  expect(dt("addDialog.apiKeyTab")).toBe("API key / JSON");
  expect(dt("addDialog.apiKeyEntry")).toBe("导入 API key");
  setLocale("en");
  try {
    expect(dt("addDialog.apiKeyEntry")).toBe("Import an API key");
    expect(dt("addDialog.apiKeyEntryHint")).toContain("opencode.ai/console");
    // 两句新文案在共享目录里两种语言都有。
    expect(t("accountsPage.reauthNeededApiKey")).toContain("API key");
    expect(t("accountsPage.importedApiKey")).toContain("API key");
    expect(t("accountsPage.needApiKey")).toContain("API key");
  } finally {
    setLocale("zh-CN");
  }
});

test("opencode has its own brand backdrop like every other managed agent", () => {
  expect(resolveBrandMarkKey("opencode")).toBe("opencode");
  expect(BRAND_BACKDROP_URIS.opencode.startsWith("data:image/jpeg;base64,")).toBe(true);
  expect(BRAND_CARD_ATMOSPHERES.opencode.cardBg).not.toBe(BRAND_CARD_ATMOSPHERES.fallback.cardBg);
  // 别家的键不受影响，认不出的照旧落到兜底。
  expect(resolveBrandMarkKey("qoder")).toBe("qoder-cn");
  expect(resolveBrandMarkKey("no-such-agent")).toBe("fallback");
});

// ---- 界面 ---------------------------------------------------------------------

test("an API key account wears the badge and shows Go's windows with the Zen balance", async () => {
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.host.send("harness", { action: "opencode-key-arrives" });
  await app.waitFor("id:rail-opencode");
  await app.press("rail-opencode");
  await app.waitFor("id:acct-card-opencode-key");

  expect(app.shows("id:acct-credential-opencode-key")).toBe(true);
  expect(app.texts()).toContain("API key");
  expect(app.texts()).toContain("svc example");
  // Go 的三条窗口：已知 key 由页面本地化，牌读上游给的重置时刻。
  for (const label of ["5h", "Weekly", "Monthly"]) {
    expect(app.texts()).toContain(label);
  }
  expect(app.texts()).toContain(creditText(ZEN).text);

  // 登录得来的行不标种类：徽章只属于 API key。
  await app.press("rail-codex");
  await app.waitFor("id:acct-card-codex-main");
  expect(app.shows("id:acct-credential-codex-main")).toBe(false);
});

test("the paste page of an agent that takes keys speaks of keys and never starts a browser login", async () => {
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.waitFor("id:rail-opencode");
  await app.press("rail-opencode");
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-token");
  // 标签页自己先换了说法；默认页仍是浏览器登录。
  expect(app.texts()).toContain(dt("addDialog.apiKeyTab"));
  expect(app.shows("id:acct-add-oauth")).toBe(true);

  await app.press("acct-add-token");
  await app.waitFor("id:acct-add-token-input");
  expect(app.texts()).toContain(dt("addDialog.apiKeyEntry"));
  expect(app.texts()).toContain(dt("addDialog.apiKeyEntryHint"));

  await app.press("acct-add-token-submit");
  expect(app.texts()).toContain(t("accountsPage.needApiKey"));
  expect(app.texts()).not.toContain(t("accountsPage.needToken"));

  await app.type("id:acct-add-token-input", "oc_sk_pasted_0001");
  await app.press("acct-add-token-submit");
  await app.waitUntil(() => app.shows("id:acct-card-opencode-token"));
  // 成功反馈按建出来的那一行说：这是一枚 key，不是令牌。
  expect(app.texts()).toContain(t("accountsPage.importedApiKey"));
  expect(app.texts()).not.toContain(t("accountsPage.importedToken"));
  // 全程没有发起浏览器授权。
  expect(field(app, "start")).toBe("0");
  expect(field(app, "token")).toBe("1");
});

test("an agent without a key leg keeps the token wording", async () => {
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.waitFor("id:rail-cursor");
  await app.press("rail-cursor");
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-token");
  await app.press("acct-add-token");
  await app.waitFor("id:acct-add-token-input");
  expect(app.texts()).toContain(t("accountsPage.tabToken"));
  expect(app.texts()).toContain(t("accountsPage.tokenEntry"));
  expect(app.texts()).not.toContain(dt("addDialog.apiKeyTab"));
  expect(app.texts()).not.toContain(dt("addDialog.apiKeyEntry"));

  await app.press("acct-add-token-submit");
  expect(app.texts()).toContain(t("accountsPage.needToken"));
  expect(app.texts()).not.toContain(t("accountsPage.needApiKey"));
});

test("an expired key is re-pasted, not re-logged-in", async () => {
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.host.send("harness", { action: "opencode-key-arrives" });
  await app.host.send("harness", { action: "opencode-key-expires" });
  await app.waitFor("id:rail-opencode");
  await app.press("rail-opencode");
  await app.waitFor("id:acct-card-opencode-key");

  expect(app.texts()).toContain(t("accountsPage.reauthNeededApiKey"));
  expect(app.texts()).toContain(t("accountsPage.rePasteApiKey"));
  expect(app.texts()).not.toContain(t("accountsPage.reauthNeeded"));

  await app.press("acct-reauth-opencode-key");
  await app.waitFor("id:acct-add-token-input");
  // 停在粘贴页等一枚新的 key：不开浏览器授权。
  expect(app.shows("id:acct-add-oauth")).toBe(false);
  expect(field(app, "start")).toBe("0");
  expect(field(app, "dialog")).toBe("opencode:token:idle");
});

test("an expired login still re-authorizes in the browser", async () => {
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.waitFor("id:rail-cursor");
  await app.press("rail-cursor");
  await app.waitFor("id:acct-card-cursor-1");
  expect(app.texts()).toContain(t("accountsPage.reauthNeeded"));
  expect(app.texts()).toContain(t("accountsPage.reauthorize"));
  expect(app.texts()).not.toContain(t("accountsPage.reauthNeededApiKey"));

  // 登录得来的行照旧直接开浏览器授权：等待面板出来，start 记了一次。
  await app.press("acct-reauth-cursor-1");
  await app.waitFor("id:acct-add-waiting");
  expect(field(app, "start")).toBe("1");
});
