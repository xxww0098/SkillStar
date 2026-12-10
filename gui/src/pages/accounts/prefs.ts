// 账号页的偏好切片 —— gui_prefs.json 里属于本页的键
// （native/src/facades/settings.rs 的 Settings.loadAccountsAutoRefresh /
// saveAccountsAutoRefresh，以及 accounts_agent_order / accounts_card_order）。
//
// 为什么单独一个文件：nsh 的 JS 环境没有 DOM（gui/.nsh/tsconfig.json 的 lib
// 只有 ES2023，globals.d.ts 写明「there is no DOM」），浏览器式的
// localStorage 连类型检查都过不去；跨重启的偏好一律落 gui_prefs.json。
// 放在本页目录而不是 settings 页：唯一读者是账号页，settings 页的
// bridge.ts 只管它自己的三个字段，页面之间也不互相 import。

import { Settings } from "skillstar-gui/native";
import type { AccountOrderMap } from "./accountOrder";

/** 自动刷新周期的持久化接缝：调度器只面对 load/save，测试装置注入内存实现。 */
export interface AutoRefreshPrefs {
  /** 已保存或默认的周期（ms）；`null` = 显式关闭。 */
  load(): number | null;
  /** 保存周期；`null` 持久化显式关闭。写失败静默：偏好不该打断刷新。 */
  save(ms: number | null): void;
}

/** 真实现：native Settings facade 直调（与 settings 页的 bridge 同款纪律）。 */
export const realAutoRefreshPrefs: AutoRefreshPrefs = {
  load() {
    const saved = Settings.loadAccountsAutoRefresh();
    return typeof saved === "number" ? saved : null;
  },
  save(ms) {
    try {
      Settings.saveAccountsAutoRefresh(ms);
    } catch {
      // 只读数据目录 / 磁盘满：本次会话内仍按内存里的周期跑。
    }
  },
};

/** 侧栏与额度下拉窗共用的 Agent 顺序。空数组 = 还没拖过，用注册表顺序。 */
export interface AgentOrderPrefs {
  load(): string[];
  /** 写失败静默：这一次会话里的顺序仍留在内存。 */
  save(order: readonly string[]): void;
}

export const noopAgentOrderPrefs: AgentOrderPrefs = {
  load: () => [],
  save: () => {},
};

/** 真实现。测试装置不要用它：会写到本机 gui_prefs.json。 */
export const realAgentOrderPrefs: AgentOrderPrefs = {
  load() {
    const saved = Settings.loadAccountsAgentOrder();
    if (!Array.isArray(saved)) return [];
    return saved.filter((id): id is string => typeof id === "string" && id.length > 0);
  },
  save(order) {
    try {
      Settings.saveAccountsAgentOrder(order.slice());
    } catch {
      // 只读数据目录 / 磁盘满：这次拖动的顺序留在内存里。
    }
  },
};

/** 同 Agent 下账号卡片的顺序（按 agentId 分桶）。空对象 = 还没拖过，用默认排序。 */
export interface AccountOrderPrefs {
  load(): AccountOrderMap;
  /** 写失败静默：这一次会话里的顺序仍留在内存。 */
  save(order: AccountOrderMap): void;
}

export const noopAccountOrderPrefs: AccountOrderPrefs = {
  load: () => ({}),
  save: () => {},
};

/** 真实现。测试装置不要用它：会写到本机 gui_prefs.json。 */
export const realAccountOrderPrefs: AccountOrderPrefs = {
  load() {
    const saved = Settings.loadAccountsCardOrder();
    if (saved === null || typeof saved !== "object" || Array.isArray(saved)) return {};
    const out: AccountOrderMap = {};
    for (const [agent, ids] of Object.entries(saved as Record<string, unknown>)) {
      if (!Array.isArray(ids)) continue;
      const clean = ids.filter((id): id is string => typeof id === "string" && id.length > 0);
      if (clean.length > 0) out[agent] = clean;
    }
    return out;
  },
  save(order) {
    try {
      Settings.saveAccountsCardOrder(order);
    } catch {
      // 只读数据目录 / 磁盘满：这次拖动的顺序留在内存里。
    }
  },
};
