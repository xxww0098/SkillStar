// desktopShell 退出确认、ErrorBoundary 兜底恢复与 residentWindow 原生桥接测试。
import { expect, open, test } from "nsh/test";
import { Settings } from "skillstar-gui/native";
import { activeCancellableJobs, quitConfirmCopy } from "./desktopShell";
import type { Job } from "./jobBoard";
import {
  backgroundRunEnabled,
  focusWorkbenchFromTray,
  handleApplicationReopen,
  handleMainWindowClosePress,
  seedBackgroundRunPrefs,
  setBackgroundRunEnabled,
  trayPopoverBlurCloses,
  trayPopoverPresentationTakesFocus,
} from "./residentWindow";
import { currentPage, railMode } from "./nav";

const HOST = "./desktopShell.test.host.tsx";

function makeJob(partial: Partial<Job> & Pick<Job, "id" | "title">): Job {
  return {
    cancellable: true,
    startedAt: 0,
    done: false,
    ...partial,
  };
}

test("activeCancellableJobs keeps only unfinished cancellable jobs", () => {
  const jobs: Job[] = [
    makeJob({ id: "a", title: "A", cancellable: true, done: false }),
    makeJob({ id: "b", title: "B", cancellable: false, done: false }),
    makeJob({ id: "c", title: "C", cancellable: true, done: true }),
  ];
  expect(activeCancellableJobs(jobs).map((j) => j.id)).toEqual(["a"]);
});

test("quitConfirmCopy formats single, multi, and >3 truncated job lists in zh-CN and en", () => {
  const one = [makeJob({ id: "1", title: "Install skill" })];
  expect(quitConfirmCopy(one, "zh-CN")).toEqual({
    title: "取消进行中的任务并退出？",
    body: "立即退出将会中断以下正在执行的任务：\n· Install skill",
    okText: "中止并退出",
  });
  expect(quitConfirmCopy(one, "en")).toEqual({
    title: "Cancel active task and quit?",
    body: "Quitting now will cancel the ongoing tasks below:\n· Install skill",
    okText: "Cancel & Quit",
  });

  const four = [
    makeJob({ id: "1", title: "Job 1" }),
    makeJob({ id: "2", title: "Job 2" }),
    makeJob({ id: "3", title: "Job 3" }),
    makeJob({ id: "4", title: "Job 4" }),
  ];
  const zhMany = quitConfirmCopy(four, "zh-CN");
  expect(zhMany.title).toBe("取消 4 项进行中的任务并退出？");
  expect(zhMany.body).toContain("· ……等共 4 项任务");
  expect(zhMany.body).not.toContain("Job 4");

  const enMany = quitConfirmCopy(four, "en");
  expect(enMany.title).toBe("Cancel 4 active tasks and quit?");
  expect(enMany.body).toContain("· …and 1 more");
  expect(enMany.body).not.toContain("Job 4");
});

test("Settings.trayIconDataUri is strongly typed and returns an SVG data URI", () => {
  expect(typeof Settings.trayIconDataUri).toBe("function");
  expect(Settings.trayIconDataUri().startsWith("data:image/svg+xml;base64,")).toBe(true);
});

test("Settings outside-click watcher resolves false and cancels cleanly in headless tests", async () => {
  expect(typeof Settings.waitPopoverOutsideClick).toBe("function");
  expect(typeof Settings.cancelPopoverOutsideClick).toBe("function");
  Settings.cancelPopoverOutsideClick();
  const dismissed = await Settings.waitPopoverOutsideClick();
  expect(dismissed).toBe(false);
  Settings.cancelPopoverOutsideClick();
});

test("requestAppQuit safely no-ops without confirm when no cancellable jobs exist", async () => {
  const app = await open(HOST, { width: 960, height: 640, reducedMotion: true });
  await app.press("id:host-quit");
  await app.wait(50);
  expect(app.shows("id:dialog-confirm-card")).toBe(false);
});

test("requestAppQuit prompts on active cancellable job, resets guard on cancel, and runs onCancel on ok", async () => {
  const app = await open(HOST, { width: 960, height: 640, reducedMotion: true });
  await app.press("id:host-add-job");
  await app.press("id:host-quit");
  await app.waitUntil(() => app.shows("id:dialog-confirm-card"), { timeout: 2000 });
  expect(app.texts().some((line) => line.includes("Syncing skills"))).toBe(true);

  await app.press("id:dialog-confirm-cancel");
  await app.waitUntil(() => !app.shows("id:dialog-confirm-card"), { timeout: 2000 });
  expect(app.texts()).toContain("cancel-count:0");

  // Re-trigger quit to verify quitConfirmOpen guard was cleared on cancel.
  await app.press("id:host-quit");
  await app.waitUntil(() => app.shows("id:dialog-confirm-card"), { timeout: 2000 });

  await app.press("id:dialog-confirm-ok");
  await app.waitUntil(() => !app.shows("id:dialog-confirm-card"), { timeout: 2000 });
  await app.waitUntil(() => app.texts().includes("cancel-count:1"), { timeout: 2000 });
});

test("dropping all active cancellable jobs closes the quit confirm dialog", async () => {
  const app = await open(HOST, { width: 960, height: 640, reducedMotion: true });
  await app.press("id:host-add-job");
  await app.press("id:host-quit");
  await app.waitUntil(() => app.shows("id:dialog-confirm-card"), { timeout: 2000 });

  // The dialog covers the host's own buttons, so the job goes away over the
  // host channel instead of a press through the modal.
  await app.host.send("harness", { action: "drop-job" });
  await app.waitUntil(() => !app.shows("id:dialog-confirm-card"), { timeout: 2000 });
  expect(app.texts()).toContain("cancel-count:0");
});

test("ErrorBoundary renders ShellErrorFallback and recovers child on retry", async () => {
  const app = await open(HOST, { width: 960, height: 640, reducedMotion: true });
  expect(app.shows("id:recovered-child")).toBe(true);

  await app.press("id:host-crash-page");
  await app.waitUntil(() => app.shows("id:page-error-projects"), { timeout: 2000 });
  expect(app.shows("id:page-error-projects-retry")).toBe(true);
  expect(app.texts()).toContain("boom in page render");

  await app.press("id:host-fix-page");
  await app.press("id:page-error-projects-retry");
  await app.waitUntil(() => app.shows("id:recovered-child"), { timeout: 2000 });
  expect(app.shows("id:page-error-projects")).toBe(false);
});

test("backgroundRunEnabled seeds from prefs and controls closePress hide vs quit", () => {
  seedBackgroundRunPrefs(() => ({ background_run: true }));
  expect(backgroundRunEnabled()).toBe(true);

  let hidden = 0;
  let closedPopover = 0;
  let quitCalls = 0;
  const fakeWin = {
    hide: () => {
      hidden += 1;
    },
    focus: () => {},
  };

  expect(
    handleMainWindowClosePress(fakeWin, {
      closePopover: () => {
        closedPopover += 1;
      },
      quitApp: () => {
        quitCalls += 1;
      },
    }),
  ).toBe("hidden");
  expect(hidden).toBe(1);
  expect(closedPopover).toBe(0);
  expect(quitCalls).toBe(0);

  setBackgroundRunEnabled(false);
  expect(backgroundRunEnabled()).toBe(false);
  expect(
    handleMainWindowClosePress(fakeWin, {
      closePopover: () => {
        closedPopover += 1;
      },
      quitApp: () => {
        quitCalls += 1;
      },
    }),
  ).toBe("quit");
  expect(hidden).toBe(1);
  expect(closedPopover).toBe(1);
  expect(quitCalls).toBe(1);

  seedBackgroundRunPrefs(() => {
    throw new Error("prefs unavailable");
  });
  expect(backgroundRunEnabled()).toBe(false);
});

test("tray popover presentation takes the keyboard only when macOS is not in the background", () => {
  // 应用在前台、Windows 与 Linux：focus 呈现，失焦可以当用户离开。
  expect(trayPopoverPresentationTakesFocus("macos", true)).toBe(true);
  expect(trayPopoverPresentationTakesFocus("windows", false)).toBe(true);
  expect(trayPopoverPresentationTakesFocus("linux", false)).toBe(true);
  // macOS 后台 show() 的非激活面板按一下就短暂失焦，不能收窗。
  expect(trayPopoverPresentationTakesFocus("macos", false)).toBe(false);
});

test("a background tray popover never closes on a focus loss", () => {
  const base = {
    focused: false,
    open: true,
    tookFocus: false,
    expandSettled: true,
    pressGuardsBlur: false,
  };
  // show() 的非激活面板：按一下面板的失焦不是「点外面」，任何 guard 状态都不收。
  expect(trayPopoverBlurCloses(base)).toBe(false);
  expect(trayPopoverBlurCloses({ ...base, pressGuardsBlur: true })).toBe(false);
  expect(trayPopoverBlurCloses({ ...base, expandSettled: false })).toBe(false);
  // focus() 的呈现：失焦照旧收起，但按下后的 guard 与展开后的 settle 仍可挡一下。
  expect(trayPopoverBlurCloses({ ...base, tookFocus: true })).toBe(true);
  expect(trayPopoverBlurCloses({ ...base, tookFocus: true, pressGuardsBlur: true })).toBe(false);
  expect(trayPopoverBlurCloses({ ...base, tookFocus: true, expandSettled: false })).toBe(false);
  // 拿到焦点、面板已关或本来就不是失焦：都不收。
  expect(trayPopoverBlurCloses({ ...base, focused: true, tookFocus: true })).toBe(false);
  expect(trayPopoverBlurCloses({ ...base, open: false, tookFocus: true })).toBe(false);
});

test("application reopen focuses the main window and ignores a missing one", () => {
  let focused = 0;
  handleApplicationReopen({
    focus: () => {
      focused += 1;
    },
  });
  expect(focused).toBe(1);
  handleApplicationReopen(null);
  expect(focused).toBe(1);
});

test("focusWorkbenchFromTray opens the accounts page on the agent, and on one card when told which", () => {
  const calls: string[] = [];
  const state = {
    start: () => calls.push("start"),
    selectAgent: (agent: string, reveal?: string) =>
      calls.push(`select:${agent}:${reveal ?? "-"}`),
  };

  // 没点名 agent（托盘菜单的「打开账号工作台」）只切页；空串等于没点名。
  focusWorkbenchFromTray(undefined, undefined, state);
  focusWorkbenchFromTray("", "kiro-9", state);
  focusWorkbenchFromTray("kiro", undefined, state);
  // 胶囊点下来带着要处理的那张卡：agent 与卡 id 原样交给账号页去落地。
  focusWorkbenchFromTray("kiro", "kiro-9", state);

  // 每次跳转都先 start()（重复调用是空操作），再按有没有点名 agent 决定选不选。
  expect(calls).toEqual([
    "start",
    "start",
    "start",
    "select:kiro:-",
    "start",
    "select:kiro:kiro-9",
  ]);
  expect(currentPage()).toBe("accounts");
  expect(railMode()).toBe("accounts");
});
