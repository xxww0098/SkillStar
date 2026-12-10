import {
  Overlay,
  Scroll,
  Text,
  View,
  batch,
  cleanup,
  computed,
  effect,
  signal,
  untracked,
  windowSize,
  type Accessor,
  type JSX,
} from "nsh";
import { TextView } from "nsh/base";
import { hexAlpha, paletteToken } from "../../services/themeMode";
import { Tip } from "../../chrome/tooltip";
import { Icon } from "../../chrome/icons";
import { IconSweep, Pulse } from "../../chrome/feedback";
import { bindDelayedFlag } from "../../chrome/delayedFlag";
import { promptVeil } from "../../chrome/dialog";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { createModalMotion, createVeilMotion, motionEnabled } from "../../chrome/motion";
import { dismissReplaceKey } from "../../shell/notify";
import { publishToast, translationPrefsChanged } from "../../shell/events";
import { MySkillsReader } from "skillstar-gui/native";
import { splitMarkdown, type MdBlock } from "./readerBlocks";
import { readerTypography, translationTypography } from "./readerStyle";
import { createReaderStyleMenu } from "./readerStyleMenu";
import { t } from "../../services/translation";
import { readerRejectionMessage, rt } from "./readerStrings";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
// SKILL.md 阅读器 — my_skills/skill_reader.rs（+ reader_style.rs）对位。
//
// 【形态】窗口正中浮层（open_centered ：182-212）：veil（点外收起）+
// Escape 收起回到抽屉；卡片宽 clamp(vw−80, 720, 1040)、内容高
// reader_shell_height ：177（clamp(vh−114, 400, 840)），chrome 34 是卡片
// 自身的 padding+border。装载 320ms 后再挂正文（ENTRANCE :31；kit 对话框
// 250ms 入场滑停后建层的近似），reduce-motion 首帧直挂（arm_entrance
// :139）。打开即读（Origin::Installed 经 MySkillsReader facade），失败画
// 错误卡 + 重试（Phase::Failed → start 重跑）。
//
// 【翻译】中文界面逐段译文行：每段英文原文下挂缓存译文（file_column
// :460-494，译文≠原文才画；text_sm/行高 20/gap_1，块间 gap_3）。翻译选择
// 只写本次打开（translation_chosen：开reader时读一次 Settings 的
// SKILL.md 开关，翻译按钮翻转不落盘）。排程对位 schedule_when :206：
// 开着译文才排、blocked/已拒绝不排、一次至多 24 段、inflight 去重、传输
// 失败本会话静默；模型 HTTP-400 拒绝 → 会话级钉住 + 通知带（replaceKey
// 互相顶替），下一次「原文→译文」清除（retry_rejected）。桥是同步 native
// 调用：needs_translation 按文档记一次、lookup 一代之内每段一次
// （lookupCached / proseNeeds），在途段落在原文下画脉冲占位。
//
// 【样式】译文行样式菜单（reader_style.rs）：18 款保存样式，选中写
// reader_theme 并整面重绘；菜单在 readerStyleMenu.tsx，样式映射与译文行
// 主题在 readerStyle.ts。
//
// 【渲染】nsh TextView + readerTypography()（波 3 spike 裁决：无需自研
// 渲染器）。非翻译模式单 TextView + options.frontmatter + renderCustom
// 把 frontmatter 复刻为 ```yaml 栅栏（peel_frontmatter :527 的干净对位，
// 比字符预处理多白得语法高亮）；翻译模式按 readerBlocks.ts 分块逐块挂
// TextView，译文行同样交给 TextView（translationTypography()）。
//
// 【nsh 纪律】组件体只执行一次（Solid 式语义）：signal 消费全部落在 JSX
// 表达式、<If>/<Each> 或 effect 里；模块级 effect 是页面实体（state.ts
// 同款）。域调用经 ReaderBridge 注入位（facadeBridge 真桥 / 测试假桥，
// 市场详情列 translate.ts 同款）。

/** Kit dialog slides 250ms; the reader waits a beat longer (skill_reader.rs
 * ENTRANCE :31). Reduce-motion mounts the file on the first paint. */
const ENTRANCE_MS = 320;

/** Kit dialog `max_h` keeps `spacing.lg` clear of each edge (:33-34). */
const DIALOG_MARGIN = 32;

/** Padding and border outside the measured child (`DialogChrome::Padded`
 * :36-37) — the card's chrome budget: its outer padding (now carried by the
 * header row and the body, so the header's buttons reach the corner) + border.
 * The card's height stays `shellHeight() + DIALOG_CHROME`. */
const DIALOG_CHROME = 34;

/** The dialog subtracts the window title inset before that max height
 * (:39-41). */
const WINDOW_INSET = 48;

/** One fill call's batch cap (translation.rs schedule_when :232). */
const FILL_BATCH_CAP = 24;

// ---- 域桥 --------------------------------------------------------------------

export interface ReaderBridge {
  /** Origin::Installed 的文件读（Phase::Ready/Failed 的域侧）。 */
  read(name: string): Promise<string>;
  /** Settings 的 SKILL.md 开关（enabled(Surface::SkillMd)），只读。 */
  skillMdEnabled(): boolean;
  /** 逐段缓存译文（display_when 的 lookup 半），未命中 null。 */
  lookup(source: string): string | null;
  /** 目标语言是否需要翻译这段（按钮门 offers_translation :506）。 */
  needsTranslation(text: string): boolean;
  /** LLM 引擎选了但跑不起来（blocked_hint 门）。 */
  blocked(): boolean;
  /** 实时引擎调用（schedule_when → fill），成功写盘后回 done/rejection。 */
  fill(
    sources: string[],
  ): Promise<{
    done: { source: string; text: string }[];
    rejection: { model: string; detail: string } | null;
  }>;
  /** 样式菜单目录（reader_themes，菜单顺序）。 */
  readerThemes(): { id: string; labelKey: string }[];
  /** 保存的译文行样式（canonicalized，默认 quote）。 */
  readerTheme(): string;
  /** 写译文行样式（apply_theme :143），不写其他设置。 */
  setReaderTheme(id: string): void | Promise<void>;
}

/** 真桥：MySkillsReader facade。`read` / `setReaderTheme` 在 Rust 侧走 blocking 池
 * （async Promise）；密钥与模型读取自「设置 → 翻译」保存的配置与密钥文件。 */
export const facadeBridge: ReaderBridge = {
  read: (name) => MySkillsReader.read(name),
  skillMdEnabled: () => MySkillsReader.skillMdEnabled(),
  lookup: (source) => MySkillsReader.lookup(source),
  needsTranslation: (text) => MySkillsReader.needsTranslation(text),
  blocked: () => MySkillsReader.blocked(),
  fill: (sources) =>
    MySkillsReader.fill(sources) as Promise<{
      done: { source: string; text: string }[];
      rejection: { model: string; detail: string } | null;
    }>,
  readerThemes: () => MySkillsReader.readerThemes() as { id: string; labelKey: string }[],
  readerTheme: () => MySkillsReader.readerTheme(),
  setReaderTheme: (id) => MySkillsReader.setReaderTheme(id),
};

/** 当前生效的桥（Host 挂载时安装一次；测试注入假桥）。 */
let bridge: ReaderBridge = facadeBridge;

// ---- 页面实体信号 ------------------------------------------------------------

/** 当前打开的阅读器身份（null = 关闭）。 */
export const readerOpen = signal<string | null>(null);

type Phase =
  | { kind: "loading" }
  | { kind: "ready"; markdown: string }
  | { kind: "failed"; error: string };

const phase = signal<Phase>({ kind: "loading" });
const revealed = signal(false);
/** 本次打开是否显示译文（translation_chosen：开时读一次开关）。 */
const showTranslation = signal(false);
/** 代数：译文落地/拒绝/清标记/换样式后 bump，JSX 借它重读 lookup。 */
const generation = signal(0);
/** 在途集合的代数：段落进/出 inflight 时 bump，逐段占位借它重读。 */
const inflightEpoch = signal(0);
/** 会话级模型拒绝文案（failure_line 的数据面）。 */
const rejectionLine = signal<string | null>(null);
/** 本次打开里按下过翻译而引擎没配好：卡片顶部的灰字提示升格为错误横幅。 */
const configError = signal(false);
/** 引擎是否被阻断（LLM 选了但缺模型或密钥）。必须是普通函数，不能做成
 * computed：`bridge` 是模块级可换变量（挂载时才从真桥换成测试假桥），computed
 * 会在第一次求值时记下依赖——若那次读的还是真桥，依赖里就没有假桥的信号，
 * 之后怎么切阻断都收不到通知，停在过期的 false（2026-12-06 踩过：阻断态下
 * 提示行不显示、照常排程）。读 generation 让设置保存后的重绘再问一次桥。 */
function blockedNow(): boolean {
  void generation();
  return bridge.blocked();
}

/** 会话簿记（GPUI 进程级 statics 的对位物，translate.ts 同款）。 */
const inflight = new Set<string>();
const failed = new Set<string>();
/** translation_chosen 的记录（每次打开重选一次；关闭即复位）。 */
let translationChosenFor: string | null = null;
let readEpoch = 0;
let prefsEpoch = 0;
let revealTimer: ReturnType<typeof setTimeout> | null = null;

translationPrefsChanged.subscribe(() => {
  prefsEpoch += 1;
  inflight.clear();
  failed.clear();
  batch(() => {
    inflightEpoch.update((n) => n + 1);
    rejectionLine.set(null);
    generation.update((n) => n + 1);
  });
});

// ---- 打开 / 关闭 / 重试（open_reader / Phase 流转） ---------------------------

/** 详情抽屉「查看 SKILL.md…」的唯一入口（open_skill_reader :159）。 */
export function openSkillReader(name: string): void {
  if (revealTimer !== null) clearTimeout(revealTimer);
  revealTimer = motionEnabled()
    ? setTimeout(() => {
        revealTimer = null;
        revealed.set(true);
      }, ENTRANCE_MS)
    : null;
  batch(() => {
    phase.set({ kind: "loading" });
    revealed.set(!motionEnabled());
    configError.set(false);
    readerOpen.set(name);
  });
}

/** veil 点外 / Escape：收起回到抽屉（selectedSkill 不动）。 */
function closeReader(): void {
  readEpoch += 1;
  if (revealTimer !== null) {
    clearTimeout(revealTimer);
    revealTimer = null;
  }
  batch(() => {
    readerOpen.set(null);
    revealed.set(false);
    styleMenu.close();
    configError.set(false);
    phase.set({ kind: "loading" });
  });
}

/** 失败卡的重试（Phase::Failed → Loading → start 重读）。 */
function retryRead(): void {
  phase.set({ kind: "loading" });
  const name = readerOpen();
  if (name === null) return;
  const epoch = ++readEpoch;
  void runRead(epoch, name);
}

function bump(): void {
  generation.set(generation() + 1);
}

/** 译文样式菜单（readerStyleMenu.tsx）：头部行里的样式按钮 + 当前译文行主题。 */
const styleMenu = createReaderStyleMenu({
  bridge: () => bridge,
  generation: () => generation(),
  bump,
});
const { StyleButton } = styleMenu;
const activeLineTheme = styleMenu.activeLineTheme;

// ---- 读取驱动（start :97-137） -----------------------------------------------

/** 打开身份驱动读取（模块级 effect，页面实体）。 */
effect(() => {
  const name = readerOpen();
  if (name === null) {
    readEpoch += 1;
    translationChosenFor = null;
    return;
  }
  // untracked：桥实现若在 read 里读写宿主信号（测试装置的计数器），
  // 不得成为本 effect 的依赖（自写自读即死循环）。
  untracked(() => {
    // translation_chosen：每次打开读一次开关（重试不重选）。
    if (translationChosenFor !== name) {
      translationChosenFor = name;
      try {
        showTranslation.set(bridge.skillMdEnabled());
      } catch {
        showTranslation.set(false);
      }
    }
    const epoch = ++readEpoch;
    void runRead(epoch, name);
  });
});

async function runRead(epoch: number, name: string): Promise<void> {
  try {
    const markdown = await bridge.read(name);
    if (epoch !== readEpoch) return;
    phase.set({ kind: "ready", markdown });
  } catch (err) {
    if (epoch !== readEpoch) return;
    phase.set({ kind: "failed", error: String(err) });
  }
}

// ---- 翻译排程（render :216-233 + schedule_when :206） -------------------------

/** 一代之内每段只查一次桥：`lookup` 是同步 native 调用，长文档里同一段在
 * 一代里会被问三遍（按钮门、排程、译文行）。代数一变即作废。 */
let lookupMemo = new Map<string, string | null>();
let lookupMemoGeneration = -1;

function lookupCached(source: string): string | null {
  const current = generation();
  if (current !== lookupMemoGeneration) {
    lookupMemo = new Map();
    lookupMemoGeneration = current;
  }
  const hit = lookupMemo.get(source);
  if (hit !== undefined) return hit;
  const value = bridge.lookup(source);
  lookupMemo.set(source, value);
  return value;
}

effect(() => {
  if (!revealed() || !showTranslation()) return;
  const current = phase();
  void generation();
  if (current.kind !== "ready") return;
  // 同上：桥的 lookup/blocked 读取不进依赖（测试装置的信号）。
  untracked(() => {
    scheduleProse(proseSources(), proseNeeds());
  });
});

/** `needs` 与 sources 同序（文档级门）；缺省时逐段问桥（单段重试）。 */
function scheduleProse(sources: string[], needs?: boolean[]): void {
  if (blockedNow() || rejectionLine() !== null) return;
  const batch: string[] = [];
  for (let index = 0; index < sources.length; index += 1) {
    const trimmed = sources[index].trim();
    if (trimmed.length === 0) continue;
    const needsIt = needs === undefined ? bridge.needsTranslation(trimmed) : needs[index];
    if (!needsIt) continue;
    if (lookupCached(trimmed) !== null || failed.has(trimmed) || inflight.has(trimmed)) continue;
    inflight.add(trimmed);
    batch.push(trimmed);
    if (batch.length === FILL_BATCH_CAP) break;
  }
  if (batch.length === 0) return;
  inflightEpoch.update((n) => n + 1);
  const runPrefsEpoch = prefsEpoch;
  bridge
    .fill(batch)
    .then((report) => {
      if (runPrefsEpoch !== prefsEpoch) return;
      for (const source of batch) inflight.delete(source);
      if (report.rejection !== null) {
        // 每会话只播报一次；同 replaceKey 的旧通知被顶替。
        // 失败同时留在各段下面，通知关掉之后仍能重试。
        for (const source of batch) failed.add(source);
        const message = readerRejectionMessage(report.rejection.model, report.rejection.detail);
        rejectionLine.set(message);
        publishToast({
          tone: "error",
          message,
          pinned: true,
          replaceKey: "translation-model-rejected",
        });
      } else {
        const done = new Set(report.done.map((item) => item.source));
        for (const source of batch) {
          if (done.has(source) || bridge.lookup(source) !== null) failed.delete(source);
          else failed.add(source);
        }
        if (report.done.length > 0 && rejectionLine() === null) {
          dismissReplaceKey("translation-model-rejected");
        }
      }
      settleInflight();
    })
    .catch(() => {
      if (runPrefsEpoch !== prefsEpoch) return;
      // 传输失败：本会话静默这批（GPUI 按帧重问，effect 重跑会热循环）。
      for (const source of batch) {
        inflight.delete(source);
        failed.add(source);
      }
      settleInflight();
    });
}

/** 一批落地：占位收走、译文行重读缓存（同一批渲染里一起发生）。 */
function settleInflight(): void {
  batch(() => {
    inflightEpoch.update((n) => n + 1);
    bump();
  });
}

/** resolved() ：170-193：已缓存/不需要译/已拒绝/已失败 都算落定。 */
function proseResolved(source: string, needs: boolean): boolean {
  const trimmed = source.trim();
  if (trimmed.length === 0 || !needs) return true;
  if (lookupCached(trimmed) !== null || rejectionLine() !== null) return true;
  return failed.has(trimmed);
}

// ---- 挂载点（index.tsx 页根渲染一次） ----------------------------------------

/**
 * 阅读器宿主：页根常挂，readerOpen 非空时渲染浮层。`bridge` 注入位供
 * 无头测试换假桥（真桥默认）。
 */
export function SkillReaderHost(props: { bridge?: ReaderBridge }): JSX.Element | null {
  bridge = props.bridge ?? facadeBridge;
  return (
    <If when={readerOpen()}>
      {(open: () => string) => <ReaderCard name={open()} />}
    </If>
  );
}

// ---- 浮层与卡片 ---------------------------------------------------------------

/** reader_shell_height ：177：剩余高度而非预算高度。 */
function shellHeight(): number {
  const vh = windowSize().height;
  const fit = vh - DIALOG_MARGIN - DIALOG_CHROME - WINDOW_INSET;
  return Math.min(Math.max(fit, 400), 840);
}

function cardWidth(): number {
  return Math.min(Math.max(windowSize().width - 80, 720), 1040);
}

function ReaderCard(props: { name: string }): JSX.Element {
  const veil = createVeilMotion();
  const card = createModalMotion();
  cleanup(() => { veil.stop(); card.stop(); });
  return (
    <Overlay style={{ position: "fixed", top: 0, left: 0, right: 0, bottom: 0, zIndex: 60 }} onCancel={closeReader}>
      {/* Veil（kit 对话框遮罩 prompt_veil）：点外收起。 */}
      <View
        style={{ position: "absolute", top: 0, left: 0, right: 0, bottom: 0, backgroundColor: promptVeil(), opacity: veil.opacity }}
        onPress={closeReader}
      />
      <View
        style={{ position: "absolute", top: 0, left: 0, right: 0, bottom: 0, display: "flex", alignItems: "center", justifyContent: "center" }}
      >
        <View
          testID="skill-md-card"
          style={{
            display: "flex",
            flexDirection: "column",
            gap: 12,
            width: cardWidth(),
            height: shellHeight() + DIALOG_CHROME,
            minHeight: 0,
            minWidth: 0,
            borderWidth: 1,
            borderRadius: 12,
            ...glassSurface("elevated"),
            ...card.style,
          }}
          onPress={() => {
            // 吞掉按压，veil 不关窗。
          }}
        >
          <ReaderHeader name={props.name} />
          <ReaderBody />
        </View>
      </View>
    </Overlay>
  );
}

// ---- 头部行（DialogTitle + label_row :246-274 的右半） ----------------------

/** 样式按钮与翻译按钮只在 offers_translation 时出现（中文文案时两枚都不画，
 * reader_style 测试同款）。行首那枚「SKILL.md」文件标签按用户裁定去掉
 * （2026-11-16）：卡片标题就是技能名，再挂一行文件名是重复信息。按钮不画时
 * 头部只剩标题与关闭。 */
const parsedBlocks = computed<MdBlock[]>(() => {
  const current = phase();
  if (current.kind !== "ready" || current.markdown.trim().length === 0) {
    return [];
  }
  return splitMarkdown(current.markdown);
});

const proseSources = computed<string[]>(() =>
  parsedBlocks()
    .filter((block) => block.kind === "prose")
    .map((block) => block.markdown),
);

/** 文档级门：每段是否需要翻译（与 proseSources 同序）。按文档记忆化，按钮门
 * 与排程不必每代把整篇再问一遍桥。needs_translation 只看文本和目标语言，而
 * 目标语言在阅读器打开期间改不了（模态浮层盖住设置页），重开时 phase 流转
 * 会让它重算。注意求值顺序：先读 proseSources() 再碰桥——computed 创建时就会
 * 求值一次，那时桥可能还没换（见 blockedNow 的说明），先读 phase 才能保证
 * 第一次真正问桥是在换桥之后。 */
const proseNeeds = computed<boolean[]>(() =>
  proseSources().map((source) => bridge.needsTranslation(source)),
);

/** offers_translation ：506 / translation_pending ：513。 */
const translateGate = computed<{ visible: boolean; pending: boolean }>(() => {
  void generation();
  const prose = proseSources();
  const needs = proseNeeds();
  if (prose.length === 0) {
    return { visible: false, pending: false };
  }
  const visible = needs.some((need) => need);
  const pending =
    visible &&
    showTranslation() &&
    !blockedNow() &&
    prose.some((source, index) => needs[index] && !proseResolved(source, true));
  return { visible, pending };
});

/** 头部行：标题（title.rs：text_base semibold lh1.25，过长省略）在左，
 * 样式 / 翻译 / 关闭贴卡片右上角（8px 内缩，与圆角保持距离）。 */
function ReaderHeader(props: { name: string }): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 8,
        flexShrink: 0,
        paddingTop: 8,
        paddingRight: 8,
        paddingLeft: 16,
      }}
    >
      <Text
        testID="skill-md-title"
        style={{
          flex: 1,
          minWidth: 0,
          fontSize: 16,
          fontWeight: "600",
          lineHeight: 20,
          color: paletteToken("fg"),
          numberOfLines: 1,
        }}
      >
        {props.name}
      </Text>
      <If when={translateGate().visible}>
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
            flexShrink: 0,
          }}
        >
          <StyleButton />
          <TranslateButton />
        </View>
      </If>
      <CloseButton />
    </View>
  );
}

/** 关闭按钮：头部行最右一枚，收起回到抽屉（与点外 / Escape 同一条路）。 */
function CloseButton(): JSX.Element {
  return (
    <View
      testID="skill-md-close"
      accessibilityLabel={t("common.close")}
      tooltip={<Tip text={t("common.close")} />}
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        width: 26,
        height: 26,
        flexShrink: 0,
        borderRadius: 6,
        cursor: "pointer",
      }}
      hoverStyle={glassHover("ghost")}
      onPress={closeReader}
    >
      <Icon name="x" size={14} color={paletteToken("fg_muted")} />
    </View>
  );
}

/** 翻译按钮（translate_button :281-332）：图标 14、图标式、pending 时激光
 * 扫描；点击只翻转本次打开（不写 Settings 开关）。 */
function TranslateButton(): JSX.Element {
  return (
    <View
      testID="skill-md-translate"
      tooltip={<Tip text={translateTip()} />}
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        width: 26,
        height: 26,
        borderRadius: 6,
        flexShrink: 0,
        cursor: "pointer",
      }}
      hoverStyle={glassHover("ghost")}
      onPress={toggleTranslation}
    >
      <IconSweep
        name="languages"
        size={14}
        color={paletteToken(blockedNow() ? "fg_faint" : "fg_muted")}
        sweep={translateGate().pending}
        testID="skill-md-translate-sweep"
      />
    </View>
  );
}

function translateTip(): string {
  if (blockedNow()) return rt("detailPanel.translationNeedsConfig");
  const gate = translateGate();
  return showTranslation() && !gate.pending
    ? rt("detailPanel.showOriginal")
    : rt("detailPanel.translate");
}

function toggleTranslation(): void {
  if (blockedNow()) {
    // 引擎没配好（LLM 缺模型或密钥）：翻译无从谈起。按下不翻面，把卡片顶部的
    // 灰字提示升格成错误横幅。不走通知带：它在阅读器浮层下面，发出去看不见。
    configError.set(true);
    return;
  }
  const next = !showTranslation();
  showTranslation.set(next);
  if (next) {
    // retry_rejected：从原文翻过去清拒绝与失败标记，引擎可以再问。
    rejectionLine.set(null);
    failed.clear();
  }
  bump();
}

// ---- 正文（body :334-350 + scroll_port :410-437 + file_column :439-504） ----

const readyMarkdown = computed(() => {
  const current = phase();
  return current.kind === "ready" ? current.markdown : "";
});
const failedError = computed(() => {
  const current = phase();
  return current.kind === "failed" ? current.error : "";
});
const isReadyEmpty = computed(
  () => phase().kind === "ready" && readyMarkdown().trim().length === 0,
);
const isReadyContent = computed(
  () => phase().kind === "ready" && readyMarkdown().trim().length > 0,
);

function ReaderBody(): JSX.Element {
  return (
    <View
      style={{
        flex: 1,
        minHeight: 0,
        width: "100%",
        minWidth: 0,
        display: "flex",
        paddingLeft: 16,
        paddingRight: 16,
        paddingBottom: 16,
      }}
      testID={bodyReady() ? "skill-md-body" : undefined}
    >
      <View
        style={{
          width: "100%",
          height: "100%",
          padding: 12,
          borderRadius: 8,
          backgroundColor: paletteToken("card"),
          borderWidth: 1,
          borderColor: paletteToken("border"),
        }}
      >
        <Scroll testID="skill-md-reader" smoothWheel wheelLineHeight={WHEEL_LINE_HEIGHT} style={{ width: "100%", height: "100%" }}>
          <If when={revealed()}>
            <ReaderPhaseBody />
          </If>
        </Scroll>
      </View>
    </View>
  );
}

/** ready 才挂 skill-md-body 选择器（GPUI scroll_port 的 ready 分支）。 */
function bodyReady(): boolean {
  if (!revealed()) return false;
  return phase().kind === "ready";
}

function ReaderPhaseBody(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", width: "100%", minWidth: 0 }}>
      <If when={phase().kind === "loading"}>
        <ReaderLoading />
      </If>
      <If when={phase().kind === "failed"}>
        <FailureCard error={failedError()} />
      </If>
      <If when={isReadyEmpty()}>
        <MutedLine text={rt("detailPanel.emptySkillMd")} />
      </If>
      <If when={isReadyContent()}>
        <View style={{ display: "flex", flexDirection: "column", gap: 12, width: "100%", minWidth: 0 }}>
          <ConfigNotice />
          <FileColumn />
        </View>
      </If>
    </View>
  );
}

/** 仍在读时晚 300ms 出一条脉冲。快于这个时间保持空白，没有「正在阅读」。 */
function ReaderLoading(): JSX.Element {
  const show = bindDelayedFlag(() => phase().kind === "loading");
  return (
    <If when={show()}>
      <View
        accessibilityState={{ busy: true }}
        style={{ display: "flex", flexDirection: "column", gap: 8, width: "100%" }}
      >
        <Pulse id="skill-md-loading-1" style={{ height: 14, width: "92%", borderRadius: 4 }} />
        <Pulse id="skill-md-loading-2" style={{ height: 14, width: "80%", borderRadius: 4 }} />
        <Pulse id="skill-md-loading-3" style={{ height: 14, width: "64%", borderRadius: 4 }} />
      </View>
    </If>
  );
}

function MutedLine(props: { text: string }): JSX.Element {
  return (
    <Text style={{ fontSize: 14, color: paletteToken("fg_muted") }}>{props.text}</Text>
  );
}

/** 引擎没配好的提示，画在卡片顶部——通知带在阅读器浮层下面（它是 absolute
 * zIndex 50，阅读器是 fixed），发出去用户看不见，反馈只能画在卡片里。译文模式
 * 下先是一行灰字；按下翻译后，任何模式下都升格成错误横幅。 */
function ConfigNotice(): JSX.Element {
  return (
    <If when={blockedNow()}>
      <If
        when={configError()}
        else={
          <If when={showTranslation()}>
            <MutedLine text={rt("detailPanel.translationNeedsConfig")} />
          </If>
        }
      >
        <ConfigErrorBanner />
      </If>
    </If>
  );
}

/** 按下翻译而引擎没配好：与「读取失败」卡同一套错误色（danger / danger_bg）。 */
function ConfigErrorBanner(): JSX.Element {
  return (
    <View
      testID="skill-md-config-error"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 8,
        width: "100%",
        minWidth: 0,
        padding: 10,
        borderRadius: 8,
        backgroundColor: paletteToken("danger_bg"),
        borderWidth: 1,
        borderColor: hexAlpha(paletteToken("danger"), 0.35),
      }}
    >
      <Icon name="alertTriangle" size={14} color={paletteToken("danger")} />
      <Text style={{ flex: 1, minWidth: 0, fontSize: 14, lineHeight: 20, color: paletteToken("danger") }}>
        {rt("detailPanel.translationNeedsConfig")}
      </Text>
    </View>
  );
}

/** 失败卡（failure :352-400）：危险行 + 域错误 + 重试按钮。 */
function FailureCard(props: { error: string }): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      <Text style={{ fontSize: 14, color: paletteToken("danger") }}>
        {rt("detailPanel.readFailed")}
      </Text>
      <Text style={{ fontSize: 12, color: paletteToken("fg_muted") }}>{props.error}</Text>
      <View
        testID="skill-md-retry"
        style={{
          alignSelf: "flex-start",
          paddingHorizontal: 8,
          paddingVertical: 4,
          borderRadius: 6,
          borderWidth: 1,
          borderColor: paletteToken("border"),
          backgroundColor: paletteToken("card"),
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("card_hover") }}
        onPress={retryRead}
      >
        <Text style={{ fontSize: 12, fontWeight: "500", color: paletteToken("fg") }}>
          {rt("common.retry")}
        </Text>
      </View>
    </View>
  );
}

/** 文件列（file_column :439-504）。 */
function FileColumn(): JSX.Element {
  return (
    <If
      when={showTranslation()}
      else={<SingleDocument markdown={readyMarkdown()} />}
    >
      <TranslatedColumn />
    </If>
  );
}

/** 非翻译模式：单 TextView；frontmatter 经 options+renderCustom 复刻为
 * ```yaml 栅栏（spike 验证；GPUI 是字符串预处理两段 TextView）。 */
function SingleDocument(props: { markdown: string }): JSX.Element {
  return (
    <TextView
      testID="skill-md-rest"
      markdown={props.markdown}
      styles={readerTypography()}
      options={{ frontmatter: true }}
      renderCustom={(node) => (
        <TextView
          testID="skill-md-front"
          markdown={"```yaml\n" + (node.text ?? "") + "\n```"}
          styles={readerTypography()}
        />
      )}
    />
  );
}

/** 翻译模式：逐块 TextView + 译文行（file_column :460-494）。 */
function TranslatedColumn(): JSX.Element {
  return (
    <View
      testID="skill-md-column"
      style={{ display: "flex", flexDirection: "column", gap: 12, width: "100%", minWidth: 0 }}
    >
      {/* 阻断提示画在卡片顶部（ConfigNotice），优先于会话级拒绝行（:447-459）。 */}
      <If when={!blockedNow()}>
        <RejectionHint />
      </If>
      <Each of={parsedBlocks()} key="index">
        {(block: () => MdBlock, index: () => number) => (
          <If
            when={block().kind === "prose"}
            else={<TextView markdown={block().markdown} styles={readerTypography()} />}
          >
            <View
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 4,
                width: "100%",
                minWidth: 0,
              }}
            >
              <TextView markdown={block().markdown} styles={readerTypography()} />
              <TranslationLine source={() => block().markdown} index={index} />
            </View>
          </If>
        )}
      </Each>
    </View>
  );
}

function RejectionHint(): JSX.Element {
  return (
    <If when={rejectionLine() !== null}>
      <MutedLine text={rejectionLine() ?? ""} />
    </If>
  );
}

/** display_when ：161-167 + paint_reader：开着且缓存命中（译文≠原文）才画
 * 译文行，样式取保存的 reader 主题。generation 里重读（译文落地/换样式）。
 * 译文按 Markdown 交给 TextView（标记不再原样印出）；已交给引擎、译文还没
 * 落地的段落先画一条脉冲占位，让逐批落地看得见。 */
function TranslationLine(props: { source: Accessor<string>; index: Accessor<number> }): JSX.Element {
  const lookupState = computed(() => {
    void generation();
    const source = props.source();
    const trimmed = source.trim();
    const translated = lookupCached(source) ?? source;
    const hasTranslation = translated !== source;
    const broken = trimmed.length > 0 && failed.has(trimmed) && !hasTranslation;
    return { trimmed, translated, hasTranslation, broken };
  });
  const pending = computed(() => {
    void inflightEpoch();
    void generation();
    const source = props.source();
    return inflight.has(source.trim()) && lookupCached(source) === null;
  });
  return (
    <If when={lookupState().hasTranslation || lookupState().broken || pending()}>
      <View style={{ display: "flex", flexDirection: "column", gap: 4, width: "100%", minWidth: 0 }}>
        <If when={lookupState().hasTranslation}>
          <View
            testID="skill-md-translation"
            style={{ width: "100%", minWidth: 0, ...activeLineTheme().view }}
          >
            <TextView
              markdown={lookupState().translated}
              styles={translationTypography(activeLineTheme())}
            />
          </View>
        </If>
        <If when={pending()}>
          <Pulse
            id={`skill-md-pending-${props.index()}`}
            style={{ height: 14, width: "58%", borderRadius: 4 }}
          />
        </If>
        <If when={lookupState().broken}>
          <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
            <Text style={{ fontSize: 12, color: paletteToken("danger") }}>
              {rejectionLine() ?? t("wait.couldntSave")}
            </Text>
            <View testID="skill-md-paragraph-retry" onPress={() => retryProse(lookupState().trimmed)} style={{ cursor: "pointer" }}>
              <Text style={{ fontSize: 12, color: paletteToken("accent_fg") }}>{t("common.retry")}</Text>
            </View>
          </View>
        </If>
      </View>
    </If>
  );
}

function retryProse(source: string): void {
  failed.delete(source);
  // 会话级拒绝会挡住排程。这一段的重试清掉它，其余已失败的段仍留在 failed 里。
  rejectionLine.set(null);
  bump();
  scheduleProse([source]);
}
