// 托盘额度弹出窗长截图编排的单测：顺序（后台截图窗就绪 → 截图 → 剪贴板 → 分享面板）、后台
// 截图窗何时挂何时收、两条出路的失败组合、平台不支持与重入、顶栏分享按钮的三种忙样
// （出图中呼吸、写进剪贴板换勾、勾停够换回）。后台窗就绪、原生截图、分享面板与系统
// 剪贴板都换成假实现，不碰真实窗口与剪贴板。

import { expect, test } from "nsh/test";
import { qt } from "../pages/accounts/quotaPopoverStrings";
import {
  COPIED_MS,
  quotaShotBusy,
  quotaShotCopied,
  quotaShotNotice,
  quotaShotRendering,
  quotaShotWorking,
  runQuotaLongShot,
  type QuotaShotDeps,
} from "./quotaLongShot";
import { trayPopoverPinned } from "./residentWindow";

const URI = "data:image/png;base64,AAAA";

/** 轮询到条件成立（放行靠真实计时器推进，没有可用的显示帧）。 */
async function until(cond: () => boolean): Promise<void> {
  for (let i = 0; i < 600 && !cond(); i += 1) {
    await new Promise<void>((resolve) => setTimeout(resolve, 5));
  }
}

/** 一道闸：`laidOut` / `share` 卡在它后面，测试放行后流程才往下走。 */
function gate(): { wait: Promise<void>; release: () => void } {
  let release = (): void => {};
  const wait = new Promise<void>((resolve) => {
    release = () => resolve();
  });
  return { wait, release };
}

function makeDeps(calls: string[], over: Partial<QuotaShotDeps> = {}): QuotaShotDeps {
  return {
    supported: () => true,
    laidOut: async () => {
      calls.push("laid-out");
    },
    capture: async () => {
      calls.push("capture");
      return { dataUri: URI };
    },
    copy: async (dataUri) => {
      calls.push(`copy:${dataUri}`);
    },
    share: async (dataUri) => {
      calls.push(`share:${dataUri}`);
      return true;
    },
    ...over,
  };
}

test("the long shot lands on the clipboard first, then the share sheet opens", async () => {
  const calls: string[] = [];
  const renderingWhenCaptured: boolean[] = [];
  await runQuotaLongShot(
    makeDeps(calls, {
      capture: async () => {
        calls.push("capture");
        renderingWhenCaptured.push(quotaShotRendering());
        return { dataUri: URI };
      },
    }),
  );

  // 后台截图窗先就绪再拍；剪贴板是无条件的一步：截图一拿到就写，不等分享面板。
  expect(calls).toEqual(["laid-out", "capture", `copy:${URI}`, `share:${URI}`]);
  // 拍的那一刻后台截图窗挂着。流程收尾：收窗、放行收起守卫、按钮恢复可按。
  expect(renderingWhenCaptured).toEqual([true]);
  expect(quotaShotRendering()).toBe(false);
  expect(quotaShotNotice()).toEqual({
    text: qt("quotaPopover.shareCopied"),
    tone: "info",
  });
  expect(trayPopoverPinned()).toBe(false);
  expect(quotaShotBusy()).toBe(false);
});

test("the picture waits for the background window to be laid out", async () => {
  const calls: string[] = [];
  const layout = gate();
  const run = runQuotaLongShot(
    makeDeps(calls, {
      laidOut: async () => {
        calls.push("laid-out");
        await layout.wait;
      },
    }),
  );

  await until(() => calls.includes("laid-out"));
  // 没撑到整高不拍：后台截图窗挂着、按钮呼吸，一张图都还没出。
  expect(calls).toEqual(["laid-out"]);
  expect(quotaShotRendering()).toBe(true);
  expect(quotaShotBusy()).toBe(true);
  expect(quotaShotWorking()).toBe(true);
  expect(quotaShotCopied()).toBe(false);

  layout.release();
  await run;
  expect(calls).toEqual(["laid-out", "capture", `copy:${URI}`, `share:${URI}`]);
  expect(quotaShotRendering()).toBe(false);
});

test("the background window goes down once the picture is taken, before the share sheet answers", async () => {
  const calls: string[] = [];
  const sheet = gate();
  const run = runQuotaLongShot(
    makeDeps(calls, {
      share: async () => {
        calls.push("share");
        await sheet.wait;
        return true;
      },
    }),
  );

  await until(() => calls.includes("share"));
  // 图到手就收窗，不让它跟着账号状态空转；弹出窗仍钉着，等分享面板走完。
  expect(quotaShotRendering()).toBe(false);
  expect(trayPopoverPinned()).toBe(true);
  // 图已经写进剪贴板：呼吸停了、勾挂着；按钮还是要等面板关掉才可按。
  expect(quotaShotCopied()).toBe(true);
  expect(quotaShotWorking()).toBe(false);
  expect(quotaShotBusy()).toBe(true);

  sheet.release();
  await run;
  expect(trayPopoverPinned()).toBe(false);
});

test("a share sheet that never shows keeps the clipboard copy and reports no failure", async () => {
  const calls: string[] = [];
  await runQuotaLongShot(
    makeDeps(calls, {
      share: async () => {
        calls.push("share");
        throw new Error("the share sheet did not report back");
      },
    }),
  );

  expect(calls).toEqual(["laid-out", "capture", `copy:${URI}`, "share"]);
  expect(quotaShotNotice()?.tone).toBe("info");
  expect(quotaShotNotice()?.text).toBe(qt("quotaPopover.shareCopied"));
  // 分享面板没弹出来，图照样在剪贴板里：勾照常挂。
  expect(quotaShotCopied()).toBe(true);
  expect(trayPopoverPinned()).toBe(false);
});

test("failure is reported only when the clipboard and the share sheet both fail", async () => {
  const calls: string[] = [];
  await runQuotaLongShot(
    makeDeps(calls, {
      copy: async () => {
        calls.push("copy");
        throw new Error("clipboard refused the image");
      },
      share: async () => {
        calls.push("share");
        throw new Error("the share sheet did not report back");
      },
    }),
  );

  expect(calls).toEqual(["laid-out", "capture", "copy", "share"]);
  // 剪贴板没写进去就没有勾。
  expect(quotaShotCopied()).toBe(false);
  expect(quotaShotNotice()).toEqual({
    text: qt("quotaPopover.shareFailed"),
    tone: "error",
  });
  expect(trayPopoverPinned()).toBe(false);
});

test("an unsupported platform never mounts the shot window and says so", async () => {
  const calls: string[] = [];
  await runQuotaLongShot(makeDeps(calls, { supported: () => false }));

  expect(calls).toEqual([]);
  expect(quotaShotRendering()).toBe(false);
  expect(quotaShotNotice()).toEqual({
    text: qt("quotaPopover.shareUnsupported"),
    tone: "error",
  });
  expect(quotaShotBusy()).toBe(false);
  expect(quotaShotWorking()).toBe(false);
});

test("a capture failure reports it, takes the window down and releases the pin", async () => {
  const calls: string[] = [];
  await runQuotaLongShot(
    makeDeps(calls, {
      capture: async () => {
        calls.push("capture");
        throw new Error("the quota shot window is not open");
      },
    }),
  );

  expect(calls).toEqual(["laid-out", "capture"]);
  expect(quotaShotNotice()).toEqual({
    text: qt("quotaPopover.shareFailed"),
    tone: "error",
  });
  expect(trayPopoverPinned()).toBe(false);
  expect(quotaShotRendering()).toBe(false);
});

test("a layout wait that gives up still takes the picture, and one that throws fails", async () => {
  // 到点没等到（无头环境没有原生窗口）：照常放行去拍，由截图去报成败。
  const late: string[] = [];
  await runQuotaLongShot(makeDeps(late, { laidOut: async () => {} }));
  expect(late).toEqual(["capture", `copy:${URI}`, `share:${URI}`]);

  // 窗里的面板画挂了：不出图，报失败，后台窗照样收掉。
  const broken: string[] = [];
  await runQuotaLongShot(
    makeDeps(broken, {
      laidOut: async () => {
        broken.push("laid-out");
        throw new Error("the quota shot panel failed to render");
      },
    }),
  );
  expect(broken).toEqual(["laid-out"]);
  expect(quotaShotNotice()).toEqual({
    text: qt("quotaPopover.shareFailed"),
    tone: "error",
  });
  expect(trayPopoverPinned()).toBe(false);
  expect(quotaShotRendering()).toBe(false);
});

test("a second press while a share is pending is ignored", async () => {
  const calls: string[] = [];
  const sheet = gate();
  const deps = makeDeps(calls, {
    share: async () => {
      calls.push("share");
      await sheet.wait;
      return true;
    },
  });

  const first = runQuotaLongShot(deps);
  // 第一次调用同步置 busy，第二次直接被挡回：不多挂一次窗、不多截一张、不多复制一次。
  await runQuotaLongShot(deps);
  await until(() => calls.includes("share"));
  expect(calls).toEqual(["laid-out", "capture", `copy:${URI}`, "share"]);
  expect(quotaShotBusy()).toBe(true);

  sheet.release();
  await first;
  expect(quotaShotBusy()).toBe(false);
  expect(trayPopoverPinned()).toBe(false);
});

test("the check holds its full moment after the flow, then gives way", async () => {
  const calls: string[] = [];
  await runQuotaLongShot(makeDeps(calls));

  // 流程已经走完（分享面板回报了）：勾不跟着流程走，停满 COPIED_MS 才换回分享字形。
  expect(quotaShotBusy()).toBe(false);
  expect(quotaShotWorking()).toBe(false);
  expect(quotaShotCopied()).toBe(true);
  await new Promise<void>((resolve) => setTimeout(resolve, COPIED_MS + 80));
  expect(quotaShotCopied()).toBe(false);
});

test("a new share started while the check is still up takes it down at once", async () => {
  const calls: string[] = [];
  await runQuotaLongShot(makeDeps(calls));
  expect(quotaShotCopied()).toBe(true);

  // 勾还没停够就又点了一次：上一轮的确认立刻收掉，这一轮从头呼吸。
  const layout = gate();
  const again = runQuotaLongShot(
    makeDeps(calls, {
      laidOut: async () => {
        await layout.wait;
      },
    }),
  );
  expect(quotaShotCopied()).toBe(false);
  expect(quotaShotWorking()).toBe(true);

  layout.release();
  await again;
  // 上一轮的计时器不会晚一步把这轮的勾收掉。
  expect(quotaShotWorking()).toBe(false);
  expect(quotaShotCopied()).toBe(true);
});
