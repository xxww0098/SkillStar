// SKILL.md 阅读器测试 — skill_reader.rs（+ reader_style.rs）的 nsh 对位。
// 期望值全部出自真实样本或 GPUI 源码数值（readerTypography() 表逐项带行
// 号）；渲染断言走无头 texts()/shows()/spanStyle()，滚动用 scroll 不拒绝
// + 内容仍在（headless texts() 不做视口裁剪，可见性不能断言——spike 教
// 训）。装置：skillReader.test.host.tsx（假桥注入，不触文件系统）。
import { expect, open, test } from "nsh/test";
import { splitMarkdown } from "./readerBlocks";
import { READER_SAMPLES, prefillLine, proseCount } from "./skillReader.samples";

const HOST = "./skillReader.test.host.tsx";

const ASK_MATT = READER_SAMPLES.askMatt.markdown;
/** ask-matt 的 prose 块数（译文行计数期望，从同一份共享样本推导）。 */
const ASK_MATT_PROSE = proseCount(ASK_MATT);
/** 「You don't remember…」段的预填译文行文本（spanStyle 的唯一选择器）。 */
const YOU_DONT_LINE = splitMarkdown(ASK_MATT)
  .map((block, index) => (block.kind === "prose" && block.markdown.startsWith("You don't remember") ? prefillLine(ASK_MATT, index) : ""))
  .find((line) => line.length > 0) as string;

// ---- 真实样本渲染（spike 四类形态） -------------------------------------------

test("ask-matt renders headings, lists, links and a yaml frontmatter block", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  const texts = app.texts();
  // 标题各自成条（h1/h2/h3）。
  expect(texts).toContain("Ask Matt");
  expect(texts).toContain("The main flow: idea → ship");
  expect(texts).toContain("Context hygiene");
  // 链接文本内联在段落条目里（texts() 是整块文本，substring 匹配）。
  expect(texts.some((t) => t.includes("smart zone"))).toBe(true);
  // frontmatter 剥成 ```yaml 栅栏：YAML 是多行代码条目而非拍平的段落
  // （skill_reader.rs peel_frontmatter :527）。
  expect(texts.some((t) => t.startsWith("name: ask-matt\n"))).toBe(true);
  expect(texts.some((t) => t.startsWith("name: ask-matt description:"))).toBe(false);
  // 列表项渲染（列表合并成一块，条目内 substring）。
  expect(texts.some((t) => t.includes("/grill-with-docs"))).toBe(true);
  // 卡片头只有技能名：原先行首那枚「SKILL.md」文件标签已去掉。
  expect(texts).not.toContain("SKILL.md");
});

test("a table-heavy SKILL.md renders header and body cells", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-cuaTable" });
  await app.waitFor("id:skill-md-body");
  const texts = app.texts();
  expect(texts).toContain("Goal");
  expect(texts).toContain("Check installation and capabilities");
  expect(texts).toContain("Runtime");
  expect(texts).toContain("Act on a control");
});

test("fenced code renders verbatim and inline code keeps its line", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-agentDesktop" });
  await app.waitFor("id:skill-md-body");
  const texts = app.texts();
  // 栅栏内命令行逐字保留（条目含内部空格，substring 匹配）。
  expect(
    texts.some((t) => t.includes('agent-desktop snapshot --skeleton --app "Notes"')),
  ).toBe(true);
  // 行内码与正文同行。
  expect(texts.some((t) => t.includes("supported_surfaces"))).toBe(true);
});

test("codebase-memory renders its decision table and command list", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-cbm" });
  await app.waitFor("id:skill-md-body");
  const texts = app.texts();
  expect(texts).toContain("Quick Decision Matrix");
  expect(texts).toContain("Who calls X?");
  expect(texts).toContain("trace_path(direction=\"inbound\")");
});

// ---- GPUI 排版映射（readerTypography() 的量化断言） --------------------------

test("headings and inline code hit the GPUI sizes and weights", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  const h1 = app.spanStyle("id:skill-md-rest >> text:Ask Matt");
  expect(h1.fontSize).toBeGreaterThan(28.5); // 16 × 1.8 = 28.8
  expect(h1.fontSize).toBeLessThan(29.1);
  expect(h1.fontWeight).toBe(600);
  const h2 = app.spanStyle("id:skill-md-rest >> text:The main flow: idea → ship");
  expect(Math.round(h2.fontSize)).toBe(21); // 16 × 4/3 = 21.33
  expect(h2.fontWeight).toBe(600);
  const h3 = app.spanStyle("id:skill-md-rest >> text:Context hygiene");
  expect(Math.round(h3.fontSize)).toBe(18); // 16 × 17/15 = 18.13
  expect(h3.fontWeight).toBe(600);
  // 行内码 14px（GPUI 0.875 × 16；/teach 在样本中唯一）。
  const inlineCode = app.spanStyle("id:skill-md-rest >> text:/teach");
  expect(Math.round(inlineCode.fontSize)).toBe(14);
});

// ---- 双主题（paletteToken 在渲染时读取 + 引擎外观跟随） ------------------------

// 回归：排版表曾经是模块级常量，paletteToken() 在模块导入时取值，切到 paper
// 后正文一直是 dark fg（白卡片上几乎看不见）、代码块仍是深色底。
test("a theme swap repaints the markdown already on screen", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  const heading = () => app.spanStyle("id:skill-md-rest >> text:Ask Matt").color;
  const body = () => app.spanStyle("id:skill-md-rest >> text:The main flow: idea → ship").color;
  try {
    expect(heading()).toBe("#ffffffff"); // current fg
    expect(body()).toBe("#ffffffff");
    await app.host.send("harness", { action: "theme-paper" });
    expect(heading()).toBe("#0a0a0cff"); // paper fg
    expect(body()).toBe("#0a0a0cff");
    await app.host.send("harness", { action: "theme-current" });
    expect(heading()).toBe("#ffffffff");
  } finally {
    // 主题是模块级 signal：断言失败也要把装置放回深色，后面的测试才不受影响。
    await app.host.send("harness", { action: "theme-current" });
  }
});

test("paper mode reads the light palette and the light engine tokens", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "theme-paper" });
  await app.host.send("harness", { action: "open-cuaTable" });
  await app.waitFor("id:skill-md-body");
  try {
    // 表头和链接分别使用引擎的 muted-foreground 与 primary。
    expect(app.spanStyle("id:skill-md-rest >> text:Goal").color).toBe("#67676eff");
    expect(app.spanStyle("id:skill-md-rest >> text:Runtime").color).toBe("#2f75c3ff");
    // 正文格子是应用调色板的 paper 墨色。
    expect(
      app.spanStyle("id:skill-md-rest >> text:Check installation and capabilities").color,
    ).toBe("#0a0a0cff");
  } finally {
    await app.host.send("harness", { action: "theme-current" });
  }
});

// ---- 320ms 入场门（ENTRANCE :31 / arm_entrance :139） ------------------------

test("the file stays unmounted while the dialog slides, then appears", async () => {
  const app = await open(HOST, { width: 1200, height: 800, clock: {} });
  await app.host.send("harness", { action: "open-askMatt" });
  expect(app.shows("id:skill-md-body")).toBe(false);
  await app.wait(400); // manual clock：ENTRANCE 320ms 过去
  await app.waitFor("id:skill-md-body");
  expect(app.shows("id:skill-md-card")).toBe(true);
});

test("reduce-motion mounts the file on the first paint", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
});

// ---- Loading / 失败 / 空（Phase 流转） ---------------------------------------

test("a failed read paints the failure card and retry recovers", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-fail" });
  await app.waitFor("id:skill-md-retry");
  expect(app.texts()).toContain("读不到 SKILL.md。");
  expect(app.texts().some((t) => t.includes("is not installed"))).toBe(true);
  await app.press("skill-md-retry");
  await app.waitFor("id:skill-md-body");
  expect(app.texts()).toContain("Ask Matt");
});

test("an empty SKILL.md paints the empty line and no translate buttons", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-empty" });
  await app.waitFor("id:skill-md-reader");
  expect(app.texts()).toContain("这份 SKILL.md 是空的。");
  expect(app.shows("id:skill-md-translate")).toBe(false);
  expect(app.shows("id:skill-md-style")).toBe(false);
});

// ---- 头部行（标题 + 右上角按钮组）与关闭 -------------------------------------

test("the header pins style, translate and close to the card's top-right corner", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  const box = (selector: string) => {
    const found = app.layout(selector);
    if (found === null) throw new Error(`no layout for ${selector}`);
    return found;
  };
  const card = box("id:skill-md-card");
  const close = box("id:skill-md-close");
  const style = box("id:skill-md-style");
  const translate = box("id:skill-md-translate");
  const reader = box("id:skill-md-reader");
  // 关闭按钮贴卡片右上角：1px 边框 + 8px 内缩。
  expect(card.x + card.width - (close.x + close.width)).toBeLessThanOrEqual(9);
  expect(close.y - card.y).toBeLessThanOrEqual(9);
  // 样式与翻译按钮同一行、在关闭按钮左侧，整组都在正文之上。
  expect(style.y).toBe(close.y);
  expect(translate.y).toBe(close.y);
  expect(style.x + style.width).toBeLessThanOrEqual(close.x);
  expect(translate.x + translate.width).toBeLessThanOrEqual(close.x);
  expect(close.y + close.height).toBeLessThanOrEqual(reader.y);
});

test("the close button stays when there is nothing to translate", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-zhOnly" });
  await app.waitFor("id:skill-md-body");
  expect(app.shows("id:skill-md-translate")).toBe(false);
  expect(app.shows("id:skill-md-style")).toBe(false);
  expect(app.shows("id:skill-md-close")).toBe(true);
});

test("the close button dismisses the reader", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.press("skill-md-close");
  expect(app.shows("id:skill-md-card")).toBe(false);
});

// ---- 翻译模式（file_column :460-494 + schedule_when :206） -------------------

test("chinese prose hides the translate and style buttons", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-zhOnly" });
  await app.waitFor("id:skill-md-body");
  expect(app.shows("id:skill-md-translate")).toBe(false);
  expect(app.shows("id:skill-md-style")).toBe(false);
  expect(app.shows("id:skill-md-translation")).toBe(false);
});

test("the translate button shows and hides the cached lines without writing the switch", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.host.send("harness", { action: "prefill" });
  expect(app.shows("id:skill-md-translate")).toBe(true);
  expect(app.shows("id:skill-md-translation")).toBe(false);
  await app.press("skill-md-translate");
  await app.waitFor("id:skill-md-translation");
  const lines = app.texts().filter((t) => t.startsWith("〔译"));
  expect(lines.length).toBe(ASK_MATT_PROSE);
  // 再按一次回到原文：译文行消失（showOriginal）。
  await app.press("skill-md-translate");
  expect(app.shows("id:skill-md-translation")).toBe(false);
  // 翻译选择只写本次打开：Settings 开关读数不动。
  expect(app.texts().some((t) => t.includes("switch:off"))).toBe(true);
});

test("the translated line carries the GPUI 14px metrics under each prose block", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.host.send("harness", { action: "prefill" });
  await app.press("skill-md-translate");
  await app.waitFor("id:skill-md-translation");
  // spanStyle 的 id: 只配嵌套文本，用 text: 选唯一行（〔译7〕前缀保证）。
  const style = app.spanStyle(`text:${YOU_DONT_LINE}`);
  expect(style.fontSize).toBe(14);
  // 译文行下原文仍是 markdown 块（frontmatter 是 yaml 代码块）。
  expect(app.texts().some((t) => t.startsWith("name: ask-matt\n"))).toBe(true);
});

test("the translated line renders markdown instead of printing its markers", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.host.send("harness", { action: "prefill" });
  await app.press("skill-md-translate");
  await app.waitFor("id:skill-md-translation");
  // 预填译文取源文前 12 个字符：「A **flow** i」——星号渲染成粗体，不再印出来。
  expect(app.texts().some((t) => t.includes("**flow**"))).toBe(false);
  const bold = app.spanStyle("id:skill-md-translation >> text:flow");
  expect(bold.fontWeight).toBeGreaterThanOrEqual(600);
  expect(bold.fontSize).toBe(14);
});

test("an in-flight paragraph shows a placeholder until its batch lands", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  // 未缓存：每个在途段落下画一条脉冲占位（frontmatter 是第 0 块）。
  await app.waitFor("id:skill-md-pending-1");
  expect(app.shows("id:skill-md-translation")).toBe(false);
  await app.host.send("harness", { action: "resolve-fill" });
  await app.waitFor("id:skill-md-translation");
  expect(app.shows("id:skill-md-pending-1")).toBe(false);
});

test("each paragraph asks the bridge once per document and once per generation", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:1")));
  await app.host.send("harness", { action: "resolve-fill" });
  await app.waitFor("id:skill-md-translation");
  const counters = app.texts().find((t) => t.includes("needs:")) ?? "";
  const needs = Number(/needs:(\d+)/.exec(counters)?.[1] ?? "-1");
  const lookups = Number(/lookups:(\d+)/.exec(counters)?.[1] ?? "-1");
  // needs_translation 只随文档问一遍；lookup 一代之内每段一次（排程前与落地后各一代）。
  expect(needs).toBeLessThanOrEqual(ASK_MATT_PROSE);
  expect(lookups).toBeLessThanOrEqual(ASK_MATT_PROSE * 2);
});

test("an on switch translates before a click and schedules one fill batch", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "prefill" });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-translation");
  // 开关先于点击翻译（the_skill_md_setting 测试对位）：预填后每段都有行。
  const lines = app.texts().filter((t) => t.startsWith("〔译"));
  expect(lines.length).toBeGreaterThan(0);
  expect(app.shows("id:skill-md-translate")).toBe(true);
});

test("an uncached opening schedules one fill of every prose block, capped at 24", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  // 未预填：排程把全部 prose 块一次交给引擎（schedule_when 批次语义）。
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:1")));
  expect(app.shows("id:skill-md-translation")).toBe(false);
  await app.host.send("harness", { action: "resolve-fill" });
  await app.waitFor("id:skill-md-translation");
  // fill 成功写盘：每段都出现译文行（〔已译〕前缀）。
  const lines = app.texts().filter((t) => t.startsWith("〔已译〕"));
  expect(lines.length).toBe(ASK_MATT_PROSE);
  expect(lines.length).toBeLessThanOrEqual(24);
});

test("a blocked engine shows the settings hint and stays quiet", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "blocked" });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-column");
  expect(app.texts().some((t) => t.includes("设置 → 翻译"))).toBe(true);
  expect(app.texts().some((t) => t.includes("账户"))).toBe(false);
  expect(app.texts().some((t) => t.includes("fill:0"))).toBe(true);

  // 设置保存（解除阻断 + 发布 translationPrefsChanged）后清掉提示并重新发起翻译。
  await app.host.send("harness", { action: "blocked" });
  await app.host.send("harness", { action: "prefs-changed" });
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:1")));
  await app.host.send("harness", { action: "resolve-fill" });
  await app.waitFor("id:skill-md-translation");
  expect(app.texts().some((t) => t.includes("设置 → 翻译"))).toBe(false);
});

/** 装置代收的通知（宿主与应用同在一个引擎；测试文件那边订阅不到应用的通知
 * 通道）：`notices:<条数> last:<tone>:<replaceKey>:<pinned|auto>`，不回显文案。 */
function notice(app: Awaited<ReturnType<typeof open>>): string {
  return app.texts().find((t) => t.startsWith("notices:")) ?? "notices:? last:-";
}

test("a blocked engine answers the translate press with the config hint", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "blocked" });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-column");
  await app.wait(50);
  // 打开时：正文顶部是灰字配置提示，还没有横幅；引擎被阻断，所以不排程。
  expect(app.texts().some((t) => t.includes("设置 → 翻译"))).toBe(true);
  expect(app.shows("id:skill-md-config-error")).toBe(false);
  expect(app.texts().some((t) => t.includes("fill:0"))).toBe(true);
  await app.press("skill-md-translate");
  // 按下翻译：提示升格成卡片里的错误横幅；译文开关不翻面，仍不排程。
  await app.waitFor("id:skill-md-config-error");
  expect(app.shows("id:skill-md-column")).toBe(true);
  expect(app.shows("id:skill-md-translation")).toBe(false);
  expect(app.texts().some((t) => t.includes("fill:0"))).toBe(true);
  // 不发通知：通知带在阅读器浮层下面，发了用户也看不见。
  expect(notice(app).startsWith("notices:0 ")).toBe(true);
  // 关掉再打开：横幅复位成灰字提示。
  await app.press("skill-md-close");
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-column");
  expect(app.shows("id:skill-md-config-error")).toBe(false);
});

test("a blocked engine does not flip the reader into translation", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "blocked" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  // 开关关着：按下翻译同样说清楚，并停在原文（不进译文模式、不排程、不画占位）。
  await app.press("skill-md-translate");
  await app.waitFor("id:skill-md-config-error");
  await app.wait(50);
  expect(app.shows("id:skill-md-column")).toBe(false);
  expect(app.shows("id:skill-md-pending-1")).toBe(false);
  expect(app.texts().some((t) => t.includes("fill:0"))).toBe(true);
  expect(notice(app).startsWith("notices:0 ")).toBe(true);
});

test("translationPrefsChanged clears rejectionLine and failed marks so reader translates again", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:1")));

  await app.host.send("harness", { action: "reject-fill" });
  await app.waitUntil(() => app.texts().some((t) => t.includes("bad-model")));
  expect(app.shows("id:skill-md-translation")).toBe(false);

  // 保存新翻译设置后清除会话拒绝行与失败段落标记，立刻补发新批次翻译。
  await app.host.send("harness", { action: "prefs-changed" });
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:2")));
  await app.host.send("harness", { action: "resolve-fill" });
  await app.waitFor("id:skill-md-translation");
  expect(app.texts().some((t) => t.includes("bad-model"))).toBe(false);
});

test("translationPrefsChanged clears transport failures so reader retries", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:1")));

  await app.host.send("harness", { action: "fail-fill" });
  await app.waitFor("id:skill-md-paragraph-retry");

  await app.host.send("harness", { action: "prefs-changed" });
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:2")));
  await app.host.send("harness", { action: "resolve-fill" });
  await app.waitFor("id:skill-md-translation");
  expect(app.shows("id:skill-md-paragraph-retry")).toBe(false);
});

test("empty fill miss marks paragraphs failed for retry without looping", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "switch" });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:1")));

  await app.host.send("harness", { action: "miss-fill" });
  await app.waitFor("id:skill-md-paragraph-retry >> nth=0");
  expect(app.texts().some((t) => t.includes("fill:1"))).toBe(true);

  await app.press("id:skill-md-paragraph-retry >> nth=0");
  await app.waitUntil(() => app.texts().some((t) => t.includes("fill:2")));
  await app.host.send("harness", { action: "resolve-fill" });
  await app.waitFor("id:skill-md-translation");
});

// ---- 译文样式菜单（reader_style.rs） ----------------------------------------

test("the style menu lists every theme and picking one repaints the lines", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-askMatt" });
  await app.waitFor("id:skill-md-body");
  await app.host.send("harness", { action: "prefill" });
  await app.press("skill-md-translate");
  await app.waitFor("id:skill-md-translation");
  await app.press("skill-md-style");
  await app.waitFor("id:skill-md-style-menu");
  // 默认 quote 选中（DEFAULT_READER）。
  expect(app.shows("id:skill-md-style-quote")).toBe(true);
  expect(app.shows("id:skill-md-style-line")).toBe(true);
  await app.press("skill-md-style-line");
  // 菜单收起，选择落盘，译文行换下划线装饰。
  expect(app.shows("id:skill-md-style-menu")).toBe(false);
  expect(app.texts().some((t) => t.includes("writes:1"))).toBe(true);
  const style = app.spanStyle(`text:${YOU_DONT_LINE}`);
  expect(style.underline).toBe(true);
});

// ---- 滚动（正文唯一 Scroll） -------------------------------------------------

test("a long SKILL.md scrolls inside the reader port", async () => {
  const app = await open(HOST, { width: 1200, height: 800, reducedMotion: true });
  await app.host.send("harness", { action: "open-cuaTable" });
  await app.waitFor("id:skill-md-body");
  // headless 下 scroll 步骤被拒绝才说明不是真滚动容器（spike 方法论）。
  await app.scroll("skill-md-reader", 2000);
  await app.scroll("skill-md-reader", -2000);
  expect(app.shows("id:skill-md-body")).toBe(true);
});

// ---- 分块器纯语义（skill_reader.rs frontmatter_and_code 测试对位） ----------

test("splitMarkdown keeps frontmatter and fences out of prose", () => {
  const blocks = splitMarkdown("---\nname: demo\n---\n\nHello world.\n\n```\ncode\n```\n\nSecond.");
  expect(blocks.map((b) => b.kind)).toEqual(["code", "prose", "code", "prose"]);
  expect(blocks[0].markdown).toContain("name: demo");
  expect(blocks[1].markdown).toBe("Hello world.");
  expect(blocks[3].markdown).toBe("Second.");
});