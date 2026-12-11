// 账号身份区统一为单行邮箱优先主标题（移除第二行副标题）：
// - 有邮箱时直接以邮箱为主标题（textOverflow: "ellipsis-middle" 中间省略）；若同时有独立用户名，悬停气泡展示用户名。
// - 无邮箱时依次回退到独立用户名/手机号、上游 accountId；三者皆无时显示「暂无邮箱」。
// 纯逻辑直接单测，三个视图与悬停提示借 accounts.test.host.tsx 的假桥装置验证。

import { expect, open, test } from "nsh/test";
import { t } from "../../services/translation";
import { accountName, accountTitleTip, accountUsername, maskAccountText } from "./logic";
import type { AccountView } from "./types";

const HOST = "./accounts.test.host.tsx";
const KIRO_EMAIL = "kiro@example.com";

function account(over: Partial<AccountView>): AccountView {
  return {
    id: "x",
    agent: "codex",
    displayName: "x",
    createdAt: 0,
    requiresReauth: false,
    isActive: false,
    ...over,
  };
}

test("accountName prefers email, falls back to distinct username then accountId, and accountTitleTip exposes distinct username", () => {
  expect(accountName(account({ displayName: "Google User", email: "user@example.com" }))).toBe(
    "user@example.com",
  );
  expect(accountUsername(account({ displayName: "Google User", email: "user@example.com" }))).toBe(
    "Google User",
  );
  expect(
    accountTitleTip(account({ displayName: "Google User", email: "user@example.com" }), false),
  ).toBe("Google User");
  expect(
    accountTitleTip(account({ displayName: "Google User", email: "user@example.com" }), true),
  ).toBe(maskAccountText("Google User", true));

  // Kiro 的落库形状：display_name 回写的就是邮箱（大小写、首尾空白不同也算），无独立用户名时不重复挂同名提示。
  expect(accountName(account({ displayName: " USER@example.com ", email: "user@example.com" }))).toBe(
    "user@example.com",
  );
  expect(
    accountUsername(account({ displayName: " USER@example.com ", email: "user@example.com" })),
  ).toBe("");
  expect(
    accountTitleTip(account({ displayName: " USER@example.com ", email: "user@example.com" }), false),
  ).toBeNull();

  // 无独立用户名但邮箱超长（>26 字符）时，气泡展示完整邮箱（打码状态同步）。
  const longEmail = "very.long.developer.identity@sub.example.com";
  expect(accountTitleTip(account({ displayName: "Codex", email: longEmail }), false)).toBe(
    longEmail,
  );
  expect(accountTitleTip(account({ displayName: "Codex", email: longEmail }), true)).toBe(
    maskAccountText(longEmail, true),
  );

  // 无邮箱回退链：独立用户名/手机号 -> 上游 accountId -> 空串（视图渲染「暂无邮箱」）。
  expect(accountName(account({ displayName: "Cursor Work", email: null }))).toBe("Cursor Work");
  expect(accountName(account({ displayName: "Codex", accountId: "u-99", email: null }))).toBe(
    "u-99",
  );
  expect(accountName(account({ displayName: "u-99", accountId: "u-99" }))).toBe("u-99");
  expect(accountName(account({ displayName: "" }))).toBe("");
  expect(accountName(account({ displayName: "Codex" }))).toBe("");
});

test("single-line email-first title removes the second-line subtitle across all three views and shows username on hover", async () => {
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.waitFor("id:acct-card-codex-main");

  // 主标题直接显示邮箱，第二行副标题已移除，不把用户名直接铺在卡面上。
  expect(app.texts()).toContain("primary@example.com");
  expect(app.texts()).not.toContain("Primary Codex");
  expect(app.shows("id:acct-email-codex-main")).toBe(false);
  const codexTitle = app.spanStyle("text:primary@example.com");
  expect(codexTitle.fontSize).toBe(13);
  expect(codexTitle.fontWeight).toBe(600);

  // 悬停主标题时，气泡展示独立用户名。
  await app.hover("id:acct-name-codex-main");
  await app.waitUntil(() => app.texts().includes("Primary Codex"));

  await app.press("rail-kiro");
  await app.waitFor("id:acct-card-kiro-credits");

  const assertSingleLineEmailOnly = () => {
    expect(app.texts().filter((line) => line === KIRO_EMAIL)).toHaveLength(1);
    expect(app.shows("id:acct-email-kiro-credits")).toBe(false);
    expect(app.texts()).not.toContain(t("accountsPage.noUsername"));
    expect(app.texts()).not.toContain(t("accountsPage.noEmail"));
  };

  assertSingleLineEmailOnly();
  const title = app.spanStyle(`text:${KIRO_EMAIL}`);
  expect(title.fontSize).toBe(13);
  expect(title.fontWeight).toBe(600);

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  assertSingleLineEmailOnly();

  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  assertSingleLineEmailOnly();
});

test("an account with neither an email nor a distinct username falls back to noEmail on the single title line", async () => {
  const app = await open(HOST, { width: 1280, height: 900 });
  await app.waitFor("id:rail-kiro");
  await app.press("rail-kiro");
  await app.waitFor("id:acct-card-kiro-credits");
  await app.host.send("harness", { action: "nameless-account" });
  await app.waitFor("id:acct-card-kiro-nameless");

  expect(app.shows("id:acct-email-kiro-nameless")).toBe(false);
  expect(app.shows("id:acct-email-kiro-credits")).toBe(false);
  expect(app.texts()).not.toContain(t("accountsPage.noUsername"));
  expect(app.texts().filter((line) => line === KIRO_EMAIL)).toHaveLength(1);
  expect(app.texts().filter((line) => line === t("accountsPage.noEmail"))).toHaveLength(1);
});
