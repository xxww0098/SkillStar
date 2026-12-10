// GitHub 加速分区测试 — gh_mirror.rs 的语义对位：状态机（order 推导/选择
// 置首/拖动落点重排/收起保存/URL trim/探活单飞）+ host 装置上的 UI 交互（折叠、
// 行选择、拖动排序、开关、custom 输入提交、测试按钮记忆）。真域读写由
// native crate 的 cargo 测试在 SKILLSTAR_DATA_DIR 沙箱覆盖（facades/
// settings_network.rs）。不写真实 $HOME、不打真网（探活走可控桩）。
import { expect, open, test } from "nsh/test";
import { t } from "../../../services/translation";
import {
  CUSTOM_ENTRY_ID,
  createGhMirrorState,
  type GhMirrorBridge,
  type MirrorConfigDto,
  type MirrorPresetDto,
} from "./ghMirror";

const HOST = "./ghMirror.test.host.tsx";

/** 排干 Promise 队列（resolve 的 then 链落地）。 */
async function settle(): Promise<void> {
  for (let i = 0; i < 6; i += 1) {
    await Promise.resolve();
  }
}

// ---- 假桥（状态机单测） ------------------------------------------------------

const PRESETS: MirrorPresetDto[] = [
  { id: "ghproxy_vip", name: "GHProxy.vip", url: "https://ghproxy.vip/", supports_clone: true },
  { id: "gh_proxy_com", name: "GH-Proxy.com", url: "https://gh-proxy.com/", supports_clone: true },
  { id: "ghfast_top", name: "GHFast.top", url: "https://ghfast.top/", supports_clone: true },
];

interface MirrorHarness {
  saves: MirrorConfigDto[];
  probes: { url: string; resolve: (ms: number) => void; reject: (reason: unknown) => void }[];
  state: ReturnType<typeof createGhMirrorState>;
}

function harness(initial: MirrorConfigDto): MirrorHarness {
  const saves: MirrorConfigDto[] = [];
  const probes: MirrorHarness["probes"] = [];
  let disk = initial;
  const bridge: GhMirrorBridge = {
    loadConfig: () => ({ ...disk, order: disk.order === null ? null : [...disk.order] }),
    loadPresets: () => PRESETS.map((preset) => ({ ...preset })),
    saveConfig(config) {
      disk = { ...config, order: config.order === null ? null : [...config.order] };
      saves.push({ ...config, order: config.order === null ? null : [...config.order] });
      return null;
    },
    testMirror(url) {
      return new Promise<number>((resolve, reject) => {
        probes.push({ url, resolve, reject });
      });
    },
  };
  return { saves, probes, state: createGhMirrorState(bridge) };
}

const RAW_DEFAULT: MirrorConfigDto = {
  enabled: false,
  preset_id: "ghproxy_vip",
  custom_url: null,
  order: null,
};

// ---- 状态机（gh_mirror.rs 的读写语义） ---------------------------------------

test("a null order (raw missing-file default) falls back to the preset chain with custom slot", () => {
  const { state } = harness(RAW_DEFAULT);
  // gh_mirror_order 对位：缺文件默认也应包含 custom 槽位。
  expect(state.order()).toEqual(["ghproxy_vip", "gh_proxy_com", "ghfast_top", "custom"]);
  expect(state.entries().map((entry) => entry.id)).toEqual([
    "ghproxy_vip",
    "gh_proxy_com",
    "ghfast_top",
    "custom",
  ]);
  expect(state.selectedId()).toBe("ghproxy_vip");
  // 分区头 chip 读内存 order 的生效 URL（不读盘）。
  expect(state.effectiveUrl()).toBe("https://ghproxy.vip/");
});

test("selecting a row moves it to the front; preset_id follows order[0]", () => {
  const { state, saves } = harness(RAW_DEFAULT);
  state.selectEntry("ghfast_top");
  expect(saves).toHaveLength(1);
  expect(saves[0].order).toEqual(["ghfast_top", "ghproxy_vip", "gh_proxy_com", "custom"]);
  expect(saves[0].preset_id).toBe("ghfast_top");
  // 选中 custom 槽：preset_id 落 null（save_gh_mirror 的 filter 语义）。
  state.selectEntry(CUSTOM_ENTRY_ID);
  expect(saves[1].order?.[0]).toBe(CUSTOM_ENTRY_ID);
  expect(saves[1].preset_id).toBeNull();
  // custom 槽的生效 URL 读内存 custom_url。
  expect(state.effectiveUrl()).toBe("");
});

test("dropping a row on another slot moves it there and saves; a no-op drop writes nothing", () => {
  const { state, saves } = harness(RAW_DEFAULT);
  state.reorder(0, 0); // 原地放回：不写盘。
  state.reorder(-1, 2); // 越界：不写盘。
  state.reorder(0, 4); // 越界（共 4 行）：不写盘。
  expect(saves).toHaveLength(0);
  state.reorder(0, 2); // 链首落到第 3 槽，中间两行依次上移。
  expect(saves).toHaveLength(1);
  expect(saves[0].order).toEqual(["gh_proxy_com", "ghfast_top", "ghproxy_vip", "custom"]);
  expect(saves[0].preset_id).toBe("gh_proxy_com"); // 首位即选中源。
  state.reorder(3, 0); // 链尾的 custom 槽拖到链首。
  expect(saves[1].order).toEqual(["custom", "gh_proxy_com", "ghfast_top", "ghproxy_vip"]);
  expect(saves[1].preset_id).toBeNull();
  state.reorder(1, 3); // 往下拖两槽。
  expect(saves[2].order).toEqual(["custom", "ghfast_top", "ghproxy_vip", "gh_proxy_com"]);
});

test("collapse-close commits the custom URL from the form, trimmed", () => {
  const initial: MirrorConfigDto = {
    enabled: false,
    preset_id: null,
    custom_url: "https://old.example",
    order: [CUSTOM_ENTRY_ID, "ghproxy_vip", "gh_proxy_com", "ghfast_top"],
  };
  const { state, saves } = harness(initial);
  state.editCustomUrl("  https://mirror.example  ");
  state.setExpanded(true); // 展开不写盘。
  expect(saves).toHaveLength(0);
  state.setExpanded(false); // 收起分支保存（gh_mirror.rs closing 对位）。
  expect(saves).toHaveLength(1);
  expect(saves[0].custom_url).toBe("https://mirror.example");
  // 空白串落 null；编辑清状态行（InputEvent::Change 对位）。
  state.save();
  expect(state.status()).toBe(t("common.saved"));
  state.editCustomUrl("   ");
  expect(state.status()).toBeNull();
  state.setExpanded(false);
  expect(saves[saves.length - 1].custom_url).toBeNull();
});

test("the enable toggle persists through the bridge", () => {
  const { state, saves } = harness(RAW_DEFAULT);
  state.toggle();
  expect(saves[0].enabled).toBe(true);
  expect(saves[0].preset_id).toBe("ghproxy_vip");
});

test("probe runs are single-flight and results are remembered per row", async () => {
  const { state, probes } = harness(RAW_DEFAULT);
  state.runTest("ghproxy_vip", "https://ghproxy.vip/");
  expect(state.testingId()).toBe("ghproxy_vip");
  state.runTest("gh_proxy_com", "https://gh-proxy.com/"); // 单飞：第二笔吞掉。
  expect(probes).toHaveLength(1);
  probes[0].resolve(123);
  await settle();
  expect(state.testingId()).toBeNull();
  expect(state.testResults()["ghproxy_vip"]).toBe(123);
  // 空地址不可测（can_test 对位）。
  state.runTest("custom", "");
  expect(probes).toHaveLength(1);
  // 失败记忆为 "fail"。
  state.runTest("ghfast_top", "https://ghfast.top/");
  expect(probes).toHaveLength(2);
  probes[1].reject(new Error("down"));
  await settle();
  expect(state.testResults()["ghfast_top"]).toBe("fail");
});

// ---- host UI（装置交互；渲染期同步与 JSX 绑定） -------------------------------

async function openMirror(options: { platform?: "macos" } = {}) {
  const app = await open(HOST, options);
  await app.press("id:device-reset");
  return app;
}

test("the section renders the chip and expands the chain on collapse press", async () => {
  const app = await openMirror();
  // 分区头 chip：enabled 且生效 URL 非空（读内存 order）。
  await app.waitUntil(() => app.texts().some((s) => s.includes("https://ghproxy.vip/")));
  // 折叠头展开表单：说明 + 全部行（含 custom 槽）。
  await app.press("id:gh-mirror-collapse");
  await app.waitUntil(() => app.shows("id:gh-entry-ghproxy_vip"));
  expect(app.shows("id:gh-entry-custom")).toBe(true);
  expect(app.texts()).toContain(t("settings.githubMirrorNotice"));
  expect(app.texts()).toContain("GH-Proxy.com");
});

test("selecting a row saves it to the front with the derived preset_id", async () => {
  const app = await openMirror();
  await app.press("id:gh-mirror-collapse");
  await app.press("id:gh-entry-ghfast_top");
  await app.waitUntil(() =>
    app.texts().some((s) => s.startsWith("save:true|ghfast_top|https://mirror.example|ghfast_top,"))
  );
});

/** 装置的写盘读数（没写过盘时是 `boot`）。 */
function diskReadout(app: Awaited<ReturnType<typeof openMirror>>): string | undefined {
  return app.texts().find((s) => s === "boot" || s.startsWith("save:"));
}

test("dragging a row reorders the chain, saves it, and a later click still selects", async () => {
  const app = await openMirror({ platform: "macos" });
  await app.press("id:gh-mirror-collapse");
  await app.waitFor("id:gh-entry-custom");
  const rowY = (id: string): number => app.layout(`id:gh-entry-${id}`)!.y;

  // 六点手柄平时透明，停在行上才淡入。
  expect(app.viewStyle("id:gh-grip-ghfast_top")?.opacity).toBe(0);
  await app.hover("id:gh-entry-ghfast_top");
  expect(app.viewStyle("id:gh-grip-ghfast_top")?.opacity).toBe(1);

  // 手柄贴左缘悬浮、不占位（与账号页的行同一落点）：落在行的左内边距里，
  // 行尾也不留槽——测速钮顶到右边距为止。
  const row = app.layout("id:gh-entry-ghfast_top")!;
  const grip = app.layout("id:gh-grip-ghfast_top")!;
  const testPill = app.layout("id:gh-test-ghfast_top")!;
  expect(grip.x).toBeGreaterThanOrEqual(row.x);
  expect(grip.x + grip.width).toBeLessThanOrEqual(row.x + 14);
  expect(testPill.x + testPill.width).toBeGreaterThanOrEqual(row.x + row.width - 16);

  // 把第 3 行拖到链首（越过上面两行的中心）：顺序写盘，首位成为选中源。
  const stride = rowY("ghfast_top") - rowY("gh_proxy_com");
  await app.drag("id:gh-entry-ghfast_top", { y: -(2.5 * stride) });
  await app.waitUntil(() =>
    app.texts().includes("save:true|ghfast_top|https://mirror.example|ghfast_top,ghproxy_vip,gh_proxy_com,custom"),
  );
  expect(rowY("ghfast_top")).toBeLessThan(rowY("ghproxy_vip"));
  expect(rowY("ghproxy_vip")).toBeLessThan(rowY("gh_proxy_com"));
  expect(rowY("gh_proxy_com")).toBeLessThan(rowY("custom"));

  // 拖完再点另一行，仍然是「选中并置首」。
  await app.press("id:gh-entry-gh_proxy_com");
  await app.waitUntil(() =>
    app.texts().includes("save:true|gh_proxy_com|https://mirror.example|gh_proxy_com,ghfast_top,ghproxy_vip,custom"),
  );
});

test("a held row keeps its grip on and writes nothing until it is dropped", async () => {
  const app = await openMirror({ platform: "macos" });
  await app.press("id:gh-mirror-collapse");
  await app.waitFor("id:gh-entry-custom");
  const rowY = (id: string): number => app.layout(`id:gh-entry-${id}`)!.y;

  // 拖着链尾（custom 槽）上行一格半先不放：这一行算被拖（手柄不用悬停也亮着），还没写盘。
  const stride = rowY("custom") - rowY("ghfast_top");
  await app.dragAndHold("id:gh-entry-custom", { y: -(1.5 * stride) });
  expect(app.viewStyle("id:gh-grip-custom")?.opacity).toBe(1);
  expect(diskReadout(app)).toBe("boot");

  // 松手落在上一行：它上移一位，其余不动，链首不变。
  await app.drop();
  await app.waitUntil(() =>
    app.texts().includes("save:true|ghproxy_vip|https://mirror.example|ghproxy_vip,gh_proxy_com,custom,ghfast_top"),
  );
});

test("the enable switch persists through the bridge", async () => {
  const app = await openMirror();
  await app.press("id:gh-mirror-collapse");
  await app.press("id:gh-mirror-enabled");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("save:false|")));
});

test("the custom URL input commits on collapse close", async () => {
  const app = await openMirror();
  await app.press("id:gh-mirror-collapse");
  // 选中 custom 槽 → 受控输入框出现（gh-url-custom）。
  await app.press("id:gh-entry-custom");
  await app.waitUntil(() => app.shows("id:gh-url-custom"));
  await app.type("id:gh-url-custom", "https://fast.mirror/");
  // 折叠收起 = closing 分支保存（表单值随提交）。
  await app.press("id:gh-mirror-collapse");
  await app.waitUntil(() => app.texts().some((s) => s.includes("https://fast.mirror/")));
});

test("the test button resolves and fails through the row memory", async () => {
  const app = await openMirror();
  await app.press("id:gh-mirror-collapse");
  await app.press("id:gh-test-ghproxy_vip");
  await app.waitUntil(() => app.texts().some((s) => s === "probes:1"));
  await app.press("id:device-probe-ok");
  await app.waitUntil(() => app.texts().some((s) => s === "123ms"));
  await app.press("id:gh-test-gh_proxy_com");
  await app.press("id:device-probe-fail");
  await app.waitUntil(() => app.texts().some((s) => s === t("settings.mirrorTestFail")));
});
