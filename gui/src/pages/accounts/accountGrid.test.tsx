import { expect, open, test } from "nsh/test";
import { CARD_GAP, QUOTA_CARD_W, SKILL_CARD_W } from "../../layout";
import { t } from "../../services/translation";

/** 这里用得到的那一部分：让应用跑一会儿。 */
type Waiting = Pick<Awaited<ReturnType<typeof open>>, "wait">;

/**
 * 等布局停下再读数。视图刚切过去（或刚挂上）的头几帧里行高还在长：最高那张卡先只有骨架
 * 那么高、和矮卡一样，窗口行挂上来之后各行才被它撑开，而且是一张一张地撑。只看某一帧里
 * 两张卡相等，等到的是收敛途中，断言的几次读数就落在不同的帧上（2026-12-13 macOS CI：
 * 等到 26 号卡和 30 号卡等高，下一条断言却是 100 对 114）。这里等的是连着几轮读数都不变。
 */
async function waitLayoutSettled(
  app: Waiting,
  read: () => string,
  rounds = 6,
  stepMs = 40,
): Promise<void> {
  let last = read();
  for (let calm = 0; calm < rounds; ) {
    await app.wait(stepMs);
    const now = read();
    calm = now === last ? calm + 1 : 0;
    last = now;
  }
}

test("business-card quota cards fit three per row, two at minimum window, and compact cards fit three", async () => {
  const app = await open("./accounts.test.host.tsx", { width: 1298, height: 800 });
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "many-devin-accounts" });
  await app.press("rail-devin-desktop");
  await app.waitFor("id:acct-card-devin-27");
  const card = (n: number) => app.layout(`id:acct-card-devin-${n}`)!;

  expect(card(30).width).toBe(QUOTA_CARD_W);
  expect(card(29).y).toBe(card(30).y);
  expect(card(28).y).toBe(card(30).y);
  expect(card(29).x - card(30).x).toBe(QUOTA_CARD_W + CARD_GAP);
  expect(card(28).x - card(30).x).toBe(2 * (QUOTA_CARD_W + CARD_GAP));
  expect(card(27).x).toBe(card(30).x);
  expect(card(27).y).toBeGreaterThan(card(30).y);

  await app.setViewport(960, 800);
  await app.waitUntil(() => card(28).x === card(30).x);
  expect(card(30).width).toBe(QUOTA_CARD_W);
  expect(card(29).y).toBe(card(30).y);
  expect(card(28).y).toBeGreaterThan(card(30).y);

  await app.setViewport(700, 800);
  await app.waitUntil(() => card(29).x === card(30).x);
  expect(card(30).width).toBe(QUOTA_CARD_W);
  expect(card(29).y).toBeGreaterThan(card(30).y);

  await app.setViewport(500, 800);
  await app.waitUntil(() => card(30).width < QUOTA_CARD_W);
  expect(card(30).width).toBe(app.layout("id:acct-grid-view")!.width);

  await app.setViewport(1298, 800);
  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  expect(card(30).width).toBe(SKILL_CARD_W);
  expect(card(28).y).toBe(card(30).y);
  expect(card(28).x - card(30).x).toBe(2 * (SKILL_CARD_W + CARD_GAP));
});

test("loading cards use the same spacing as the selected grid", async () => {
  const app = await open("./accounts.test.host.tsx", { width: 1298, height: 800 });
  await app.waitFor("id:rail-devin-desktop");
  await app.press("rail-devin-desktop");
  await app.waitFor("id:acct-empty");
  await app.host.send("harness", { action: "loading-on" });
  await app.waitFor("id:acct-skel-2-title");
  const title = (n: number) => app.layout(`id:acct-skel-${n}-title`)!;
  expect(title(1).x - title(0).x).toBe(QUOTA_CARD_W + CARD_GAP);
  expect(title(2).x - title(0).x).toBe(2 * (QUOTA_CARD_W + CARD_GAP));

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-skel-2-title");
  expect(title(2).x - title(0).x).toBe(2 * (SKILL_CARD_W + CARD_GAP));
});

test("cards across all rows share the tallest card height and reset cleanly when the set shrinks", async () => {
  const app = await open("./accounts.test.host.tsx", { width: 1298, height: 1000 });
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "many-devin-accounts" });
  await app.press("rail-devin-desktop");
  await app.waitFor("id:acct-card-devin-22");
  const card = (n: number) => app.layout(`id:acct-card-devin-${n}`)!;
  const quota = (n: number) => app.layout(`id:acct-quota-devin-${n}`)!;
  const del = (n: number) => app.layout(`id:acct-delete-devin-${n}`)!;
  const heights = () => [30, 29, 28, 27, 26, 25].map((n) => card(n).height).join(",");
  /** 最高那张卡（devin-30，四个窗口）的第四个窗口行：它挂上了，这张卡才长到头。 */
  const tallestCardMounted = "id:acct-card-devin-30 >> text:API";

  await app.waitFor(tallestCardMounted);
  await waitLayoutSettled(app, heights);

  // 网格第 0 / 1 / 2 行（每行 3 张名片卡）全部与最高卡（devin-30，4 窗口）统一等高，且行间不重叠。
  expect(card(29).height).toBe(card(30).height);
  expect(card(28).height).toBe(card(30).height);
  expect(card(27).height).toBe(card(30).height);
  expect(card(26).height).toBe(card(30).height);
  expect(card(25).height).toBe(card(30).height);
  expect(card(24).height).toBe(card(30).height);
  expect(Math.abs(card(27).y - (card(30).y + card(30).height + CARD_GAP))).toBeLessThan(2);
  expect(Math.abs(card(24).y - (card(27).y + card(27).height + CARD_GAP))).toBeLessThan(2);

  expect(quota(29).height).toBe(quota(30).height);
  expect(quota(27).height).toBe(quota(30).height);
  expect(del(29).y).toBe(del(30).y);
  expect(del(28).y).toBe(del(30).y);
  expect(del(26).y).toBe(del(27).y);
  expect(del(25).y).toBe(del(27).y);

  // 空态文案在拉伸后的内框中垂直居中。
  const emptyText = app.layout("id:acct-card-devin-26 >> id:acct-quota-empty")!;
  const emptyQuota = quota(26);
  const textCenter = emptyText.y + emptyText.height / 2;
  const quotaCenter = emptyQuota.y + emptyQuota.height / 2;
  expect(Math.abs(textCenter - quotaCenter)).toBeLessThan(2);

  // 紧凑视图三列同行与跨行等高，底部操作对齐。
  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  await app.waitFor("id:acct-card-devin-25");
  await app.waitFor(tallestCardMounted);
  await waitLayoutSettled(app, heights);
  expect(card(29).height).toBe(card(30).height);
  expect(card(28).height).toBe(card(30).height);
  expect(card(27).height).toBe(card(30).height);
  expect(card(26).height).toBe(card(30).height);
  expect(card(25).height).toBe(card(30).height);
  expect(del(29).y).toBe(del(30).y);
  expect(del(28).y).toBe(del(30).y);
  expect(del(26).y).toBe(del(27).y);
  expect(del(25).y).toBe(del(27).y);

  // 切换到只有矮卡的 agent 时，高度上限重置，不残留之前的高卡尺寸。
  await app.press("acct-view-grid");
  await app.waitFor("id:acct-grid-view");
  await app.press("rail-kiro");
  await app.waitFor("id:acct-card-kiro-credits");
  expect(app.layout("id:acct-card-kiro-credits")!.height).toBeLessThan(200);
});

test("antigravity mixed rows match the tallest card and show full multi-line error text", async () => {
  const app = await open("./accounts.test.host.tsx", { width: 1298, height: 1000 });
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "antigravity-mixed-heights" });
  await app.press("rail-antigravity");
  await app.waitFor("id:acct-card-ag-pro");

  const card = (id: string) => app.layout(`id:acct-card-${id}`)!;
  const quota = (id: string) => app.layout(`id:acct-quota-${id}`)!;

  await app.waitUntil(() => card("ag-pro").height === card("ag-ultra").height);
  const ultraHeight = card("ag-ultra").height;
  expect(card("ag-err-1").height).toBe(ultraHeight);
  expect(card("ag-err-2").height).toBe(ultraHeight);
  expect(card("ag-pro").height).toBe(ultraHeight);

  // 四窗口名片卡保持横向长方形比例（宽大于高，且高度收敛在精致名片尺度内）。
  expect(card("ag-ultra").width).toBe(336);
  expect(ultraHeight).toBeLessThan(235);
  expect(card("ag-ultra").width).toBeGreaterThan(ultraHeight);

  const ultraQuotaHeight = quota("ag-ultra").height;
  expect(quota("ag-err-1").height).toBe(ultraQuotaHeight);
  expect(quota("ag-err-2").height).toBe(ultraQuotaHeight);
  expect(quota("ag-pro").height).toBe(ultraQuotaHeight);

  // 报错框不再截断到 2 行，且连续空白已合并为单空格并完整展示。
  const errTextBox = app.layout("id:acct-card-ag-err-1 >> id:acct-quota-empty")!;
  expect(errTextBox.height).toBeGreaterThan(60);
  const compacted =
    'usage unavailable: antigravity retrieveUserQuotaSummary: HTTP 403 { "error": { "code": 403, "message": "You do not have a valid license of this product. Please contact your administrator or upgrade your plan to continue using this service.", "status": "PERMISSION_DENIED" } }';
  expect(app.texts()).toContain(compacted);

  // 筛选只剩矮卡时，取消高卡带来的拉伸并回到自身自然高度。
  await app.press("acct-filter-trigger");
  await app.waitFor("id:acct-filter-opt-pro");
  await app.press("acct-filter-opt-pro");
  await app.waitUntil(() => !app.shows("id:acct-card-ag-ultra"));
  await app.waitUntil(() => card("ag-pro").height < ultraHeight);
});

test("a step the provider links to a quota failure reaches the card with it, opens the link, and leaves with it", async () => {
  const app = await open("./accounts.test.host.tsx", { width: 1298, height: 1000 });
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "quota-fails-without-a-step" });
  await app.press("rail-antigravity");
  await app.waitFor("id:acct-card-ag-verify");
  // 只有原因：没有入口。
  expect(app.shows("id:acct-quota-ag-verify-action")).toBe(false);
  const cardHeight = () => app.layout("id:acct-card-ag-verify")!.height;
  const beforeStep = cardHeight();

  await app.host.send("harness", { action: "quota-step-arrives" });
  await app.waitFor("id:acct-quota-ag-verify-action");
  // 入口在原因下面多占一行：这一页只有这张卡，行高跟着它长。
  await app.waitUntil(() => cardHeight() >= beforeStep + 22);

  // 原因是上游的原话，入口上的字也是上游给的；入口在原因下面。
  const texts = app.texts();
  expect(texts).toContain("Verify your account");
  expect(
    texts.some((s) => s.includes("VALIDATION_REQUIRED") && s.includes("not eligible for Antigravity")),
  ).toBe(true);
  const reason = app.layout("id:acct-card-ag-verify >> id:acct-quota-empty")!;
  const button = app.layout("id:acct-quota-ag-verify-action")!;
  expect(button.y).toBeGreaterThanOrEqual(reason.y + reason.height);

  await app.press("acct-quota-ag-verify-action");
  await app.waitUntil(() => app.openedUrls().length > 0);
  expect(app.openedUrls()).toEqual([
    "https://accounts.google.com/v3/signin/continue?plt=REDACTED",
  ]);

  // 换成没有入口的失败：入口跟着原因走，不在卡上留着；长出来的那一行也收回去。
  await app.host.send("harness", { action: "quota-step-leaves" });
  await app.waitUntil(() => !app.shows("id:acct-quota-ag-verify-action"));
  await app.waitUntil(() => cardHeight() === beforeStep);
  expect(app.texts()).not.toContain("Verify your account");
});

test("dragging account cards reorders across grid 3-col, compact 3-col, and list 1D views while keeping checkbox interactive", async () => {
  const app = await open("./accounts.test.host.tsx", {
    width: 1298,
    height: 900,
    platform: "macos",
  });
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "many-devin-accounts" });
  await app.press("rail-devin-desktop");
  await app.waitFor("id:acct-card-devin-30");
  await app.waitFor("id:acct-card-devin-29");
  await app.waitFor("id:acct-card-devin-28");
  await app.waitFor("id:acct-card-devin-27");

  const card = (n: number) => app.layout(`id:acct-card-devin-${n}`)!;
  await app.waitUntil(() => card(29).height === card(30).height);

  // 六点手柄平时透明，悬停卡片后才显示。
  expect(app.viewStyle("id:acct-grip-devin-30")?.opacity).toBe(0);
  await app.hover("id:acct-card-devin-30");
  expect(app.viewStyle("id:acct-grip-devin-30")?.opacity).toBe(1);

  // 网格视图横向向右拖动第 1 张卡（devin-30 -> 第 2 格），并与第 2 张卡（devin-29）互换。
  await app.drag("id:acct-card-head-devin-30", { x: QUOTA_CARD_W + CARD_GAP });
  await app.waitUntil(() => card(29).x < card(30).x);
  expect(app.texts()).toContain(t("accountsPage.sortCustom"));
  expect(
    app.texts().some((line) => line.includes("order:devin-desktop=devin-29,devin-30,")),
  ).toBe(true);

  // 网格视图（3 列）对角线向右下拖动首张卡（devin-29 -> 第 2 行第 2 列，即索引 4），完成跨行折返。
  const rowStride = card(29).height + CARD_GAP;
  await app.drag("id:acct-card-head-devin-29", {
    x: QUOTA_CARD_W + CARD_GAP,
    y: rowStride,
  });
  await app.waitUntil(() => card(29).y > card(30).y && card(29).x > card(30).x);
  expect(
    app.texts().some((line) =>
      line.includes("order:devin-desktop=devin-30,devin-28,devin-27,devin-26,devin-29"),
    ),
  ).toBe(true);

  // 头部内多选框仍可正常点击。
  await app.press("id:acct-select-devin-30");
  expect(app.accessibility("id:acct-select-devin-30")?.checked).toBe("true");
  await app.press("id:acct-select-devin-30");

  // 切到紧凑视图：保留刚刚拖出的自定义顺序，并可在 3 列中继续横向换位。
  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  await app.waitFor("id:acct-card-devin-30");
  expect(card(30).x).toBeLessThan(card(28).x);
  expect(card(28).x).toBeLessThan(card(27).x);

  await app.drag("id:acct-card-head-devin-30", { x: SKILL_CARD_W + CARD_GAP });
  await app.waitUntil(() => card(28).x < card(30).x);
  expect(
    app.texts().some((line) =>
      line.includes("order:devin-desktop=devin-28,devin-30,devin-27,devin-26,devin-29"),
    ),
  ).toBe(true);

  // 切到列表视图：保留自定义顺序，行悬停显示六点手柄，且可纵向拖动重排。
  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  await app.waitFor("id:acct-card-devin-28");
  expect(card(28).y).toBeLessThan(card(30).y);
  expect(app.viewStyle("id:acct-grip-devin-28")?.opacity).toBe(0);
  await app.hover("id:acct-card-devin-28");
  expect(app.viewStyle("id:acct-grip-devin-28")?.opacity).toBe(1);

  await app.drag("id:acct-card-devin-28", { y: 120 });
  await app.waitUntil(() => card(30).y < card(28).y);
});
