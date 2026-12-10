// 全局额度下拉窗纯计算层 —— 分组过滤、备选号配额排序与
// 屏幕边界防溢出定位。无副作用、不读 signal，可直接单测锁定全部几何与语义。

import type { Bounds, Point } from "nsh";
import { applyAccountOrder, hasActiveAccountOrder } from "./accountOrder";
import {
  accountName,
  hasQuota,
  isServing,
  loginLine,
  maskAccountText,
  overallQuota,
} from "./logic";
import type { AccountView, AgentLive, AgentRow } from "./types";

export const QUOTA_POPOVER_W = 340;
/** 顶栏高度（quotaPopover.tsx 顶栏行高，随样式一起改）。 */
export const QUOTA_POPOVER_HEADER_H = 40;
/**
 * 内容视口上限：卡片列表比它高就交给 <Scroll> 滚动，而不是被面板裁切。
 * 视口框写明确限高，短内容仍收缩到内容高度（面板不会留白）。
 */
export const QUOTA_POPOVER_BODY_MAX_H = 392;
/** 底栏高度（quotaPopover.tsx 底栏行高）。 */
export const QUOTA_POPOVER_FOOTER_H = 34;
/** 面板最大高度 = 顶栏 + 内容视口上限 + 底栏 + 上下各 1px 描边。 */
export const QUOTA_POPOVER_MAX_H =
  QUOTA_POPOVER_HEADER_H + QUOTA_POPOVER_BODY_MAX_H + QUOTA_POPOVER_FOOTER_H + 2;
/** 首次弹出时给系统窗口的估算高度（弹出位置夹紧用）。 */
export const QUOTA_POPOVER_ESTIMATED_H = 420;
const SCREEN_MARGIN = 8;
const TRAY_OFFSET = 6;

/** 下拉窗中一个已配置或本机在役 Agent 的聚合模型。 */
export interface PopoverAgentGroup {
  agentId: string;
  agentName: string;
  /** 当前展示在主槽位的账号（在役优先，无在役时取首张入库账号；仅本机未入库时为 null）。 */
  primary: AccountView | null;
  /** primary 是否真正在本机客户端生效（磁盘真相）。 */
  primaryServing: boolean;
  /** 本机已登录但尚未导入账号库时的身份提示。 */
  untrackedIdentity: string | null;
  /** 除 primary 外的其余入库账号，未自定义排序时按综合剩余配额降序排列，自定义后随工作台同步。 */
  alternates: AccountView[];
  /** 当前 Agent 的备选列表是否正在使用自定义顺序。 */
  customAccountOrder: boolean;
  /** 该 Agent 入库总账号数。 */
  totalCount: number;
  /**
   * 主账号的账号异常（需重授权 / 读不出读数的读取失败），顶栏的「N 项需关注」按它计。
   * 额度用完不算：那只是正常消耗，窗口一重置就回来，没有谁要去处理。
   */
  hasAlert: boolean;
}

/**
 * 调度器会自己退避重试的读取失败：ss-accounts 的 `UsageError::Transient` 落盘时的
 * 原样文案（网络不通、429、5xx）。它的定义就是「保留上次读数、稍后重试、会自己恢复」。
 */
const TRANSIENT_USAGE_ERROR_PREFIX = "provider temporarily unavailable:";

/**
 * 「需关注」只数账号出了问题的异常：需重新授权、读不出读数的读取失败。
 * **额度用完不算**（任一窗口剩多少、是不是归零都不看）：那是正常消耗，不是要人处理的事。
 * 瞬时失败在卡片还显示着上次读数时不算——调度器会自己重试，卡上只留读取失败的
 * 小角标；分享出去的长图不会因为一次网络抖动报「需关注」。
 */
export function accountNeedsAttention(account: AccountView | null): boolean {
  if (account === null) return false;
  if (account.requiresReauth) return true;
  const error = (account.usage?.error ?? "").trim();
  if (error.length === 0) return false;
  return !(error.startsWith(TRANSIENT_USAGE_ERROR_PREFIX) && hasQuota(account.usage));
}

/** 紧凑身份短文本：优先用户名，否则邮箱/accountId，并支持隐私脱敏。 */
export function compactIdentity(account: AccountView, masked: boolean): string {
  const name = accountName(account);
  const raw = name.length > 0 ? name : loginLine(account);
  return maskAccountText(raw, masked);
}

/**
 * 按受管 Agent 注册顺序构建下拉窗分组：
 * - 仅保留已有入库账号，或 `reconcile()` 探测到非空本机身份的客户端；
 * - 主槽优先选在役账号；有自定义账号排序时无在役取排序首位，备选按自定义顺序（新账号附在末尾按配额降序），
 *   否则备选按 `overallQuota` 综合剩余率降序排列。
 */
export function buildPopoverAgentGroups(
  agents: AgentRow[],
  accounts: AccountView[],
  live: AgentLive[],
  accountOrder?: Readonly<Record<string, readonly string[]>>,
): PopoverAgentGroup[] {
  const byAgent = new Map<string, AccountView[]>();
  for (const row of accounts) {
    const bucket = byAgent.get(row.agent);
    if (bucket !== undefined) {
      bucket.push(row);
    } else {
      byAgent.set(row.agent, [row]);
    }
  }

  const liveByAgent = new Map<string, AgentLive>();
  for (const entry of live) {
    liveByAgent.set(entry.agent, entry);
  }

  // 若 agents 尚未初始化但 accounts 已有数据，回退按出现顺序补齐。
  const agentList: AgentRow[] =
    agents.length > 0
      ? agents
      : Array.from(byAgent.keys()).map((id) => ({ id, displayName: id }));

  const groups: PopoverAgentGroup[] = [];
  for (const agent of agentList) {
    const rows = byAgent.get(agent.id) ?? [];
    const liveRow = liveByAgent.get(agent.id);
    const liveIdentity = (liveRow?.identity ?? liveRow?.displayName ?? "").trim();

    if (rows.length === 0 && liveIdentity.length === 0) {
      continue;
    }

    if (rows.length === 0) {
      groups.push({
        agentId: agent.id,
        agentName: agent.displayName,
        primary: null,
        primaryServing: false,
        untrackedIdentity: liveIdentity,
        alternates: [],
        customAccountOrder: false,
        totalCount: 0,
        hasAlert: false,
      });
      continue;
    }

    const savedOrder = accountOrder?.[agent.id];
    const customAccountOrder = hasActiveAccountOrder(rows, savedOrder);
    const orderedRows = customAccountOrder ? applyAccountOrder(rows, savedOrder) : rows;
    const serving = orderedRows.find((row) => isServing(row, liveRow)) ?? null;
    const primary = serving ?? orderedRows[0];
    const byQuota = orderedRows
      .filter((row) => row.id !== primary.id)
      .slice()
      .sort((a, b) => {
        const qa = overallQuota(a);
        const qb = overallQuota(b);
        if (qa !== qb) return qb - qa;
        return a.createdAt - b.createdAt;
      });
    const alternates = customAccountOrder ? applyAccountOrder(byQuota, savedOrder) : byQuota;

    groups.push({
      agentId: agent.id,
      agentName: agent.displayName,
      primary,
      primaryServing: serving !== null,
      untrackedIdentity: null,
      alternates,
      customAccountOrder,
      totalCount: rows.length,
      hasAlert: accountNeedsAttention(primary),
    });
  }

  return groups;
}

/** 汇总所有主槽位需要关注的异常数（顶栏胶囊用）。 */
export function countPopoverAlerts(groups: PopoverAgentGroup[]): number {
  let count = 0;
  for (const g of groups) {
    if (g.hasAlert) count += 1;
  }
  return count;
}

/**
 * 顶栏胶囊点下去落到的那一项：列表里第一个需要关注的分组（列表顺序即当前 Agent 顺序）。
 * 胶囊按 Agent 计数，所以多项时落在最靠前的那一家；没有需要关注的就为 null。
 */
export function firstPopoverAlert(groups: PopoverAgentGroup[]): PopoverAgentGroup | null {
  return groups.find((g) => g.hasAlert) ?? null;
}

/**
 * 根据托盘图标 `bounds` 与显示器可用工作区 `visibleBounds` 计算弹出窗左上角屏幕坐标：
 * - macOS 状态栏在屏幕顶部：窗口水平居中于图标下方 `6pt`，左右夹紧在 `visibleBounds` 内；
 * - Windows 通知区默认在屏幕底部（若任务栏置顶则自动翻转向下）：优先置于图标上方并夹紧边界；
 * - `trayBounds` 缺失时（如 Linux 面板），回退到主显示器右上角安全区。
 */
export function computeTrayPopoverOrigin(opts: {
  trayBounds: Bounds | null;
  visibleBounds: Bounds | null;
  panelWidth?: number;
  panelHeight?: number;
  platform: string;
}): Point {
  const width = opts.panelWidth ?? QUOTA_POPOVER_W;
  const height = opts.panelHeight ?? QUOTA_POPOVER_ESTIMATED_H;
  const area: Bounds = opts.visibleBounds ?? {
    origin: { x: 0, y: 0 },
    size: { width: 1440, height: 900 },
  };

  const minX = area.origin.x + SCREEN_MARGIN;
  const maxX = Math.max(minX, area.origin.x + area.size.width - width - SCREEN_MARGIN);
  // 有托盘图标锚点时以 visibleBounds 顶边为下限，保留菜单栏下方 TRAY_OFFSET（6pt）紧贴感。
  const minY = opts.trayBounds !== null ? area.origin.y : area.origin.y + SCREEN_MARGIN;
  const maxY = Math.max(minY, area.origin.y + area.size.height - height - SCREEN_MARGIN);

  if (opts.trayBounds === null) {
    return { x: maxX, y: minY };
  }

  const icon = opts.trayBounds;
  const centeredX = Math.round(icon.origin.x + icon.size.width / 2 - width / 2);
  const x = Math.min(maxX, Math.max(minX, centeredX));

  const iconCenterY = icon.origin.y + icon.size.height / 2;
  const screenMidY = area.origin.y + area.size.height / 2;
  const openDownwards = opts.platform === "macos" || iconCenterY <= screenMidY;

  const rawY = openDownwards
    ? Math.round(icon.origin.y + icon.size.height + TRAY_OFFSET)
    : Math.round(icon.origin.y - height - TRAY_OFFSET);
  const y = Math.min(maxY, Math.max(minY, rawY));

  return { x, y };
}
