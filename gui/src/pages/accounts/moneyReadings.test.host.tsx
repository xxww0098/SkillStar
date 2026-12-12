// 金额读数的无头测试装置：同一份 DeepSeek 快照画在四个面上——名片卡（AccountCard 整张）、
// 紧凑视图与列表视图共用的读数行（ExtrasLine）、托盘下拉窗的内框（CompactQuotaWell）与备选
// 账号行（AlternateAccountRow）。数字是 2026-12-12 真实回答经域层解析后的原值（SSOT 在
// ss-accounts 的 usage/fetch/deepseek.rs）。不触文件系统、不打真网、不写 $HOME。

import { View, mount, type JSX } from "nsh";
import { AccountCard } from "./card";
import { QuotaArea } from "./meters";
import { AlternateAccountRow } from "./quotaPopoverAlternates";
import { CompactQuotaWell } from "./quotaPopoverMeters";
import type { AccountView, MoneyReading, UsageSnapshot } from "./types";
import { ExtrasLine } from "./views";

const NOW = 1763200000;

/** 三行读数：充值余额 / 赠金余额、累计消费、近 30 天花费与请求数。 */
const READINGS: MoneyReading[] = [
  {
    key: "wallets",
    label: "Top-up / bonus balance",
    amounts: [
      { amount: 1.66084516, currency: "CNY" },
      { amount: 0.015803, currency: "CNY" },
    ],
  },
  { key: "total_spend", label: "Total spent", amounts: [{ amount: 260.46864484, currency: "CNY" }] },
  {
    key: "recent_spend",
    label: "Spent / requests, last 30 days",
    amounts: [{ amount: 0.135, currency: "CNY" }],
    count: 27,
  },
];

const WALLET: UsageSnapshot = { fetchedAt: NOW, windows: [], moneyReadings: READINGS };

/** 一个钱包都没有、用量也读不到的账号：快照里一行读数都没有。 */
const NOTHING: UsageSnapshot = { fetchedAt: NOW, windows: [] };

const noop = (): void => {};

function account(id: string, usage: UsageSnapshot): AccountView {
  return {
    id,
    agent: "deepseek",
    displayName: "dev@example.com",
    email: "dev@example.com",
    plan: null,
    createdAt: 0,
    lastUsedAt: NOW - 600,
    requiresReauth: false,
    isActive: true,
    usage,
  };
}

const WALLET_ACCOUNT = account("wallet", WALLET);

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 18, padding: 18, width: 380 }}>
      <AccountCard
        account={WALLET_ACCOUNT}
        agentName="DeepSeek"
        serving
        busy={false}
        refreshing={false}
        deleting={false}
        selected={false}
        masked={false}
        cardWidth={336}
        onToggleSelect={noop}
        onRefresh={noop}
        onActivate={noop}
        onDelete={noop}
        onReauth={noop}
        onCheckIn={noop}
        onToggleAutoCheckIn={noop}
        onUseResetCard={noop}
      />
      <View testID="extras-compact" style={{ width: 336, padding: 12 }}>
        <ExtrasLine account={() => WALLET_ACCOUNT} separator=" " onDark />
      </View>
      <View testID="extras-list" style={{ width: 336, padding: 12 }}>
        <ExtrasLine account={() => WALLET_ACCOUNT} separator=" · " />
      </View>
      <View testID="popover-well" style={{ width: 336, padding: 12 }}>
        <CompactQuotaWell account={WALLET_ACCOUNT} />
      </View>
      <View testID="popover-alternate" style={{ width: 336 }}>
        <AlternateAccountRow
          account={WALLET_ACCOUNT}
          agentName="DeepSeek"
          masked={false}
          switching={false}
          refreshing={false}
          disabled={false}
          onActivate={noop}
          onRefresh={noop}
          onReauth={noop}
          onOpenAgent={noop}
        />
      </View>
      <View testID="nothing-well" style={{ width: 336 }}>
        <QuotaArea agentId="deepseek" usage={NOTHING} testID="nothing-quota" />
      </View>
    </View>
  );
}

mount(App);
