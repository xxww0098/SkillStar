// 账号身份区固定两行：用户名优先，拿不到时邮箱顶上（如 Kiro，上游不给用户名），
// 副标题永远在——有独立邮箱写邮箱，主标题已是邮箱时写「暂无用户名」，没有邮箱写「暂无邮箱」。
// 纯逻辑直接单测，三个视图借 accounts.test.host.tsx 的假桥装置各验一遍。

import { expect, open, test } from "nsh/test";
import { t } from "../../services/translation";
import { accountName, accountSubtitle } from "./logic";
import type { AccountView } from "./types";

const HOST = "./accounts.test.host.tsx";
/** 装置里那张 Kiro 卡的邮箱：它的 display_name 回写的就是这一串。 */
const EMAIL = "kiro@example.com";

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

test("the account title prefers the username, then the email, and never a client name or an ID", () => {
  expect(accountName(account({ displayName: "Google User", email: "user@example.com" }))).toBe("Google User");
  // Kiro 的落库形状：display_name 回写的就是邮箱（大小写、首尾空白不同也算）。
  expect(accountName(account({ displayName: " USER@example.com ", email: "user@example.com" }))).toBe(
    "user@example.com",
  );
  expect(accountName(account({ displayName: "Codex", email: "me@example.com" }))).toBe("me@example.com");
  expect(accountName(account({ displayName: "u-99", accountId: "u-99", email: "me@example.com" }))).toBe(
    "me@example.com",
  );
  expect(accountName(account({ displayName: "" }))).toBe("");
  expect(accountName(account({ displayName: "Codex" }))).toBe("");
  expect(accountName(account({ displayName: "u-99", accountId: "u-99" }))).toBe("");

  // 副标题不跟主标题抢同一串：有用户名写邮箱，邮箱顶上时标明缺用户名，没有邮箱标明缺邮箱。
  expect(accountSubtitle(account({ displayName: "Google User", email: "user@example.com" }))).toEqual({
    kind: "email",
    text: "user@example.com",
  });
  expect(accountSubtitle(account({ displayName: "me@example.com", email: "me@example.com" }))).toEqual({
    kind: "missing-username",
  });
  expect(accountSubtitle(account({ displayName: "Codex" }))).toEqual({ kind: "missing-email" });
  expect(accountSubtitle(account({ displayName: "" }))).toEqual({ kind: "missing-email" });
});

test("an account whose only identity is an email shows the email as its title in all three views", async () => {
  const app = await open(HOST, { width: 1280, height: 900 });
  await app.waitFor("id:rail-kiro");
  await app.press("rail-kiro");
  await app.waitFor("id:acct-card-kiro-credits");

  const titleOnly = () => {
    // 邮箱只出现在主标题。副标题仍在，写缺的是用户名，不把同一串邮箱再写一遍。
    expect(app.texts().filter((line) => line === EMAIL)).toHaveLength(1);
    expect(app.shows("id:acct-email-kiro-credits")).toBe(true);
    expect(app.texts()).toContain(t("accountsPage.noUsername"));
    expect(app.texts()).not.toContain(t("accountsPage.noEmail"));
  };

  titleOnly();
  const title = app.spanStyle(`text:${EMAIL}`);
  expect(title.fontSize).toBe(13);
  expect(title.fontWeight).toBe(600);

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  titleOnly();

  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  titleOnly();
});

test("an account with neither a username nor an email still says so on both lines", async () => {
  const app = await open(HOST, { width: 1280, height: 900 });
  await app.waitFor("id:rail-kiro");
  await app.press("rail-kiro");
  await app.waitFor("id:acct-card-kiro-credits");
  await app.host.send("harness", { action: "nameless-account" });
  await app.waitFor("id:acct-card-kiro-nameless");

  expect(app.texts()).toContain(t("accountsPage.noUsername"));
  expect(app.texts()).toContain(t("accountsPage.noEmail"));
  expect(app.shows("id:acct-email-kiro-nameless")).toBe(true);
  // 旁边只有邮箱的那张：主标题仍是邮箱，副标题标明缺用户名，不跟着写成「暂无邮箱」。
  expect(app.shows("id:acct-email-kiro-credits")).toBe(true);
  expect(app.texts().filter((line) => line === EMAIL)).toHaveLength(1);
  expect(app.texts().filter((line) => line === t("accountsPage.noEmail"))).toHaveLength(1);
});
