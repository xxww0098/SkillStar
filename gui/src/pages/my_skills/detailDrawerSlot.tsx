import { Scroll, Text, View, computed, effect, openUrl, untracked, type Accessor, type JSX } from "nsh";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { AgentBadge } from "../../chrome/agentRail";
import { Icon } from "../../chrome/icons";
import { Sheet } from "../../chrome/sheet";
import { Tip } from "../../chrome/tooltip";
import { openUninstallConfirm, uninstallTitleNamed } from "../../chrome/dialog";
import { IconSpin, IconSweep } from "../../chrome/feedback";
import { SkillUpdateIcon } from "./updateIcon";
import { SaveStatus } from "../../chrome/saveStatus";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { DETAIL_BAR_CLOSE, detailBarStyle } from "../../chrome/toolbar";
import { pressTransition } from "../../chrome/motion";
import { SlideSwitch } from "../../chrome/slideSwitch";
import { translationPrefsChanged } from "../../shell/events";
import {
  busy,
  descriptionChoices,
  pageActive,
  profiles,
  selectedSkill,
  settledUpdates,
  skills,
  updatingBatch,
  openSkillFolder,
  updateSkill,
} from "./state";
import type { AgentProfileRecord, SkillRecord } from "./filters";
import { etf } from "./extrasStrings";
import { DetailDrawerExtras } from "./detailDrawerExtras";
import {
  showSkillUpdateAction,
  skillUpdateInFlight,
  type SettledUpdateOutcome,
} from "./updates";
import { openSkillReader } from "./skillReaderSlot";
import { openPublishSkill } from "./publishModal";
import { pt } from "./publishStrings";
import {
  descriptionSource,
  formatUpdated,
  shownAuthor,
  sourceValues,
  upstreamNoteOf,
  wrapLongToken,
  type UpstreamNote,
} from "./detailFacts";
import {
  drawerTranslateSession,
  type DrawerTranslateSession,
} from "./drawerTranslate";
import {
  baselineMissing,
  drawerOps,
  pendingAgents,
  runMasterToggle,
  runToggle,
  runUninstall,
  type DrawerOps,
} from "./detailDrawerActions";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
// 安装技能详情列 — my_skills/detail_drawer.rs（+ detail_facts /
// detail_parts / detail_agents / detail_uninstall）对位。
//
// 形态（chrome::sheet 约定）：页面行右侧固定 DETAIL_COLUMN_W 轨道内的浮
// 动面板，一次重绘出现；正文是列内唯一 Scroll（头/脚不滚，nsh 原生嵌套
// 滚动承担滚轮隔离）；关闭 = props.onClose（selectedSkill 置 null）。
//
// 事实面（detail_facts）：来源行（http 链接外开、SSH 原文）、作者、最近更
// 新各至多一条，URL 已含的不再单列；上游异常块三态（移除/改名/本地改动
// 的 danger/warn 说明）；本地改动是否记过基线由 MySkillsDrawer.upstreamNote
// 异步补齐（快照只带 kind）。
//
// agent 开关（detail_agents + commands.rs）：列表 = targetable profiles；
// 单行开关乐观翻链、失败回滚（flip/restore_agent_link）；master 一键批量
// （master_switch_* 只动未到位的行），pending 键 `skill:::agent` 挡住重复
// 点击；域返回 → 通知带（partial/skip/canonical 文案）→ refresh。
//
// 动作脚（drawer_actions）：查看 SKILL.md…（唯一入口 openSkillReader）；
// 有更新时的 warn 强调更新钮（label 三态：更新中/覆盖本地/更新）；打开目
// 录；卸载（确认弹窗 → 关抽屉 → busy=名字 → MySkills.uninstallSkill）。
// 卸载钮是全页唯一允许颜色缓动的控件（pressTransition，120ms），其余 hover 零帧。
//
// nsh 组件体只执行一次：一切动态读取落在 JSX 子表达式的 IIFE 里，信号消
// 费在 JSX（NoticeBand/DetailDrawerTrack 的教训）。

export interface DetailDrawerSlotProps {
  skill: SkillRecord | null;
  agents: AgentProfileRecord[];
  busyToken: string | null;
  updatingBatch: ReadonlySet<string>;
  settledUpdates?: Readonly<Record<string, SettledUpdateOutcome>>;
  descriptionChoices: Record<string, boolean>;
  onClose(): void;
  /** 域命令注入位（deck 抽屉 ops 同款约定）：缺省绑定 MySkillsDrawer /
   * MySkills facade；无头测试注入假件。 */
  ops?: DrawerOps;
  /** 翻译会话注入位，同上。 */
  session?: DrawerTranslateSession;
  /** 「查看 SKILL.md…」入口（缺省 skillReaderSlot 的 openSkillReader）。 */
  onOpenReader?(name: string): void;
  /** 打开目录（缺省 state.openSkillFolder）。 */
  onOpenFolder?(name: string): void;
  /** 单卡更新（缺省 state.updateSkill）。 */
  onUpdate?(name: string): void;
}

// ---- 组件 ---------------------------------------------------------------------

export function DetailDrawerSlot(props: DetailDrawerSlotProps): JSX.Element {
  const ops = props.ops ?? drawerOps;
  const session = props.session ?? drawerTranslateSession;
  const activeSkill = computed(() => props.skill);

  return (
    <Sheet style={{ width: "100%", height: "100%" }}>
      <If
        when={activeSkill() !== null}
        else={<View testID="my-skills-detail-empty" style={{ flex: 1, minHeight: 0 }} />}
      >
        <View style={{ display: "flex", flexDirection: "column", flex: 1, minHeight: 0 }}>
          <DrawerHeader skill={() => activeSkill()!} onClose={props.onClose} />
          {/* 列内滚轮不外泄：正文是唯一 Scroll（chrome/sheet 约定）。 */}
          <Scroll
            testID="skill-detail-scroll" smoothWheel wheelLineHeight={WHEEL_LINE_HEIGHT}
            style={{ flex: 1, minHeight: 0 }}
            contentStyle={{
              paddingHorizontal: 16,
              paddingVertical: 12,
              display: "flex",
              flexDirection: "column",
              gap: 16,
            }}
          >
            <DescriptionSection props={props} session={session} />
            <FactsSection skill={() => activeSkill()!} />
            <UpstreamSection skill={() => activeSkill()!} />
            <DetailDrawerExtras skillName={activeSkill()?.name ?? ""} ops={ops} />
            <AgentSection props={props} ops={ops} />
          </Scroll>
          <DrawerActions props={props} ops={ops} />
        </View>
      </If>
    </Sheet>
  );
}

// ---- 头部（drawer_header） ----------------------------------------------------

function DrawerHeader(props: {
  skill: Accessor<SkillRecord>;
  onClose(): void;
}): JSX.Element {
  const skill = props.skill;
  return (
    <View style={detailBarStyle()}>
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          flex: 1,
          minWidth: 0,
        }}
      >
        <View style={{ minWidth: 0, flexShrink: 1 }} tooltip={<Tip text={skill().name} />}>
          <Text
            style={{
              fontSize: 13,
              color: paletteToken("fg"),
              numberOfLines: 1,
              textOverflow: "ellipsis",
            }}
          >
            {wrapLongToken(skill().name)}
          </Text>
        </View>
        <View
          style={{
            display: "flex",
            alignItems: "center",
            gap: 4,
            flexShrink: 0,
          }}
        >
          <If
            when={skill().skillType === "local"}
            else={
              <Badge
                bg={paletteToken("well")}
                fg={paletteToken("fg_muted")}
                label={t("detailPanel.hubSkill")}
              />
            }
          >
            <Badge
              bg={paletteToken("ok_bg")}
              fg={paletteToken("ok")}
              label={t("detailPanel.localCreation")}
            />
          </If>
          <If when={skill().updateAvailable}>
            <Badge
              bg={paletteToken("warn")}
              fg={paletteToken("on_warn")}
              label={t("detailPanel.updateAvailable")}
              testID={`drawer-update-badge-${skill().name}`}
            />
          </If>
          <If when={Boolean(skill().called && skill().called !== skill().name)}>
            <Badge
              bg={paletteToken("info_bg")}
              fg={paletteToken("info")}
              label={etf("mySkills.fromCalled", { called: skill().called ?? "" })}
              testID={`drawer-called-badge-${skill().name}`}
            />
          </If>
        </View>
      </View>
      <View
        testID="close-detail-drawer"
        accessibilityLabel={t("detailPanel.dismissDrawer")}
        tooltip={<Tip text={t("detailPanel.dismissDrawer")} />}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: DETAIL_BAR_CLOSE,
          height: DETAIL_BAR_CLOSE,
          flexShrink: 0,
          borderRadius: 6,
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("card_hover") }}
        onPress={props.onClose}
      >
        <Icon name="x" size={16} color={paletteToken("fg_muted")} />
      </View>
    </View>
  );
}

/** chrome::badge：小号 semibold 徽章。 */
function Badge(props: { bg: string; fg: string; label: string; testID?: string }): JSX.Element {
  return (
    <View
      testID={props.testID}
      style={{
        paddingHorizontal: 6,
        paddingVertical: 1,
        borderRadius: 4,
        backgroundColor: props.bg,
      }}
    >
      <Text style={{ fontSize: 11, fontWeight: "600", color: props.fg }}>{props.label}</Text>
    </View>
  );
}

// ---- 描述段（drawer_body 的 description section + translate_button） ---------

function DescriptionSection(p: {
  props: DetailDrawerSlotProps;
  session: DrawerTranslateSession;
}): JSX.Element {
  const session = p.session;
  effect(() => translationPrefsChanged.subscribe(() => session.onPrefsChanged()));
  const source = computed(() => {
    const skill = p.props.skill;
    return skill === null ? null : descriptionSource(skill);
  });
  const showing = computed(() => {
    void session.generation();
    const skill = p.props.skill;
    if (skill === null) return false;
    return session.resolveTranslate(skill.name, p.props.descriptionChoices);
  });
  effect(() => {
    const src = source();
    const want = showing();
    void session.generation();
    if (src === null) return;
    untracked(() => session.ensureTranslation(src, want));
  });
  const shown = computed(() => {
    void session.generation();
    const src = source();
    if (src === null) return "";
    return session.descriptionLine(src, showing());
  });
  const translated = computed(() => {
    const src = source();
    return src !== null && shown() !== src;
  });
  const gate = computed(() => {
    void session.generation();
    const src = source();
    if (src === null) return { visible: false, pending: false };
    return session.buttonGate(src, showing());
  });
  const failure = computed(() => {
    void session.generation();
    const src = source();
    return showing() && src !== null ? session.failureLine(src) : null;
  });
  const showRetry = computed(() => {
    void session.generation();
    const src = source();
    const failedSrc = session.transportFailed();
    return showing() && src !== null && failedSrc !== null && failedSrc === src.trim() && !translated();
  });

  return (
    <If when={p.props.skill !== null}>
      <View style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        <If
          when={source() !== null}
          else={
            <>
              <FieldLabel label={t("detailPanel.description")} />
              <View>
                <Text style={{ fontSize: 11, color: paletteToken("fg") }}>
                  {t("detailPanel.noDescription")}
                </Text>
              </View>
            </>
          }
        >
          <View
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 8,
            }}
          >
            <FieldLabel label={t("detailPanel.description")} />
            <If when={gate().visible}>
              <TranslateButton
                pending={gate().pending}
                tip={showing() ? t("detailPanel.showOriginal") : t("detailPanel.translate")}
                onPress={() => {
                  const skill = p.props.skill;
                  if (skill !== null) session.applyChoice(skill.name, showing());
                }}
              />
            </If>
          </View>
          <View style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <View
              testID={
                translated()
                  ? "drawer-translation"
                  : `drawer-original-${p.props.skill?.name ?? ""}`
              }
            >
              <Text style={{ fontSize: 11, color: paletteToken("fg") }}>{shown()}</Text>
            </View>
            <If when={failure() !== null}>
              <View testID="drawer-translate-notice">
                <Text style={{ fontSize: 11, color: paletteToken("fg_muted") }}>
                  {failure() ?? ""}
                </Text>
              </View>
            </If>
            <If when={showRetry()}>
              <View
                testID="drawer-translate-retry"
                style={{
                  alignSelf: "flex-start",
                  paddingHorizontal: 8,
                  paddingVertical: 4,
                  borderRadius: 6,
                  borderWidth: 1,
                  ...glassSurface("well"),
                  cursor: "pointer",
                }}
                hoverStyle={glassHover("well")}
                onPress={() => {
                  const src = source();
                  if (src !== null) session.retryTransport(src);
                }}
              >
                <Text style={{ fontSize: 11, fontWeight: "500", color: paletteToken("fg") }}>
                  {t("common.retry")}
                </Text>
              </View>
            </If>
          </View>
        </If>
      </View>
    </If>
  );
}

/** 语言按钮（translate_button）：目标语言不需要翻译的文案不画。 */
function TranslateButton(props: { pending: boolean; tip: string; onPress(): void }): JSX.Element {
  return (
    <View
      testID="drawer-translate"
      tooltip={<Tip text={props.tip} />}
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        width: 22,
        height: 22,
        flexShrink: 0,
        borderRadius: 6,
        cursor: "pointer",
      }}
      hoverStyle={{ backgroundColor: paletteToken("card_hover") }}
      onPress={props.onPress}
    >
      <IconSweep
        name="languages"
        size={14}
        color={paletteToken("fg_muted")}
        sweep={props.pending}
        testID="drawer-translate-sweep"
      />
    </View>
  );
}

// ---- 事实卡（facts + detail_parts 的 source_line / fact_row） -----------------

function FieldLabel(props: { label: string }): JSX.Element {
  return <Text style={{ fontSize: 11, color: paletteToken("fg_muted") }}>{props.label}</Text>;
}

function FactsSection(props: { skill: Accessor<SkillRecord> }): JSX.Element {
  const lines = computed(() => {
    const s = props.skill();
    return sourceValues(s.gitUrl, s.source, s.name);
  });
  const author = computed(() => shownAuthor(props.skill().author, lines()));
  const updated = computed(() => formatUpdated(props.skill().lastUpdated));
  const hasFacts = computed(() => lines().length > 0 || author() !== null || updated() !== null);
  return (
    <If when={hasFacts()}>
      <View style={{ display: "flex", flexDirection: "column", gap: 12, minWidth: 0 }}>
        <If when={lines().length > 0}>
          <View style={{ display: "flex", flexDirection: "column", gap: 4, minWidth: 0 }}>
            <FieldLabel label={t("detailPanel.source")} />
            <Each of={lines()} key="index">
              {(line, index) => <SourceLine index={index()} line={line()} />}
            </Each>
          </View>
        </If>
        <If when={author() !== null}>
          <FactRow label={t("detailPanel.author")} value={atHandle(author() ?? "")} />
        </If>
        <If when={updated() !== null}>
          <FactRow label={t("detailPanel.lastUpdated")} value={updated() ?? ""} />
        </If>
      </View>
    </If>
  );
}

/** facts()：作者展示带 @（已带则不重复）。 */
function atHandle(author: string): string {
  return author.startsWith("@") ? author : `@${author}`;
}

/** source_line：Link 用系统浏览器外开，Text 原文照排。 */
function SourceLine(props: { index: number; line: { kind: "link" | "text"; value: string } }): JSX.Element {
  const shown = wrapLongToken(props.line.value);
  if (props.line.kind === "text") {
    return (
      <View style={{ minWidth: 0 }}>
        <Text style={{ fontSize: 11, color: paletteToken("fg") }}>{shown}</Text>
      </View>
    );
  }
  return (
    <View
      testID={`skill-detail-source-${props.index}`}
      style={{ minWidth: 0, cursor: "pointer" }}
      tooltip={<Tip text={props.line.value} />}
      onPress={() => {
        openUrl(props.line.value);
      }}
    >
      <Text
        style={{
          fontSize: 11,
          color: paletteToken("accent"),
          textDecorationLine: "underline",
        }}
      >
        {shown}
      </Text>
    </View>
  );
}

function FactRow(props: { label: string; value: string }): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        alignItems: "flex-start",
        justifyContent: "space-between",
        gap: 12,
        minWidth: 0,
      }}
    >
      <FieldLabel label={props.label} />
      <View style={{ minWidth: 0 }}>
        <Text
          style={{
            fontSize: 11,
            color: paletteToken("fg"),
            textAlign: "right",
          }}
        >
          {props.value}
        </Text>
      </View>
    </View>
  );
}

// ---- 上游异常块（upstream_note + upstream_block） -----------------------------

function UpstreamSection(props: { skill: Accessor<SkillRecord> }): JSX.Element {
  const note = computed(() => {
    const s = props.skill();
    const fromSnap =
      s.upstreamChange?.kind === "local_changes" ? s.upstreamChange.baselineMissing : undefined;
    const missing = baselineMissing()[s.name] ?? fromSnap ?? false;
    return upstreamNoteOf(s, missing);
  });
  const copy = computed(() => {
    const current = note();
    return current === null ? null : upstreamBlockCopy(current);
  });
  return (
    <If when={copy() !== null}>
      <View style={{ display: "flex", flexDirection: "column", gap: 4, minWidth: 0 }}>
        <Text style={{ fontSize: 11, fontWeight: "600", color: copy()?.tone ?? paletteToken("warn") }}>
          {copy()?.title ?? ""}
        </Text>
        <Text style={{ fontSize: 11, color: paletteToken("fg") }}>{copy()?.body ?? ""}</Text>
      </View>
    </If>
  );
}

/** detail_parts.rs upstream_block 的文案/色彩三分支。 */
function upstreamBlockCopy(note: UpstreamNote): { title: string; body: string; tone: string } {
  switch (note.kind) {
    case "removed":
      return {
        title: t("detailPanel.upstreamRemovedTitle"),
        body:
          note.source.length === 0
            ? t("skillCard.upstreamRemovedHint")
            : tf("detailPanel.upstreamRemovedDesc", {
                source: note.source,
                folder: note.folder,
              }),
        tone: paletteToken("danger"),
      };
    case "renamed":
      return {
        title: t("skillCard.upstreamRenamed"),
        body: tf("mySkills.updateIdentityChanged", { name: note.from, upstream: note.to }),
        tone: paletteToken("danger"),
      };
    case "localEdits":
      return {
        title: t("detailPanel.localChangesTitle"),
        body: note.baselineMissing
          ? t("detailPanel.localChangesUnknown")
          : t("detailPanel.localChanges"),
        tone: paletteToken("warn"),
      };
  }
}

// ---- agent 开关（agent_switches + master_agent_switch） -----------------------

function AgentSection(p: { props: DetailDrawerSlotProps; ops: DrawerOps }): JSX.Element {
  const targetable = computed(() => p.props.agents.filter((agent) => agent.targetable));
  const linksSet = computed<ReadonlySet<string>>(
    () => new Set(p.props.skill?.agentLinks ?? []),
  );
  const busyMaster = computed(() => {
    const skill = p.props.skill;
    if (skill === null) return false;
    const prefix = `${skill.name}::`;
    for (const key of pendingAgents()) {
      if (key.startsWith(prefix)) return true;
    }
    return false;
  });
  const allOn = computed(() => {
    const list = targetable();
    if (list.length === 0) return false;
    const set = linksSet();
    return list.every((agent) => set.has(agent.id) || set.has(agent.displayName));
  });

  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      <FieldLabel label={t("detailPanel.agentDeployments")} />
      <View
        style={{
          display: "flex",
          flexDirection: "column",
          gap: 6,
          padding: 8,
          borderRadius: 8,
          borderWidth: 1,
          ...glassSurface("well"),
        }}
      >
        <If
          when={targetable().length > 0}
          else={
            <View style={{ paddingHorizontal: 8, paddingVertical: 6 }}>
              <Text style={{ fontSize: 11, color: paletteToken("fg_muted") }}>
                {t("selectionBar.noAgents")}
              </Text>
            </View>
          }
        >
          <View
            testID={`drawer-agent-all-${p.props.skill?.name ?? ""}`}
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              paddingHorizontal: 8,
              paddingVertical: 6,
              borderRadius: 6,
              borderBottomWidth: 1,
              borderBottomColor: paletteToken("border"),
            }}
          >
            <View style={{ minWidth: 0 }}>
              <Text style={{ fontSize: 11, fontWeight: "500", color: paletteToken("fg") }}>
                {t("detailPanel.allAgents")}
              </Text>
            </View>
            <SlideSwitch
              testID={`drawer-toggle-all-${p.props.skill?.name ?? ""}`}
              checked={allOn()}
              disabled={busyMaster()}
              accessibilityLabel={t(allOn() ? "detailPanel.unlinkAll" : "detailPanel.linkAll")}
              onChange={() => {
                const skill = p.props.skill;
                if (skill !== null) runMasterToggle(p.ops, skill.name, targetable());
              }}
            />
          </View>
          <Each of={targetable()} key={(agent) => agent.id}>
            {(agent) => (
              <DrawerAgentRow
                skillName={() => p.props.skill?.name ?? ""}
                agent={agent}
                linksSet={linksSet}
                ops={p.ops}
              />
            )}
          </Each>
        </If>
      </View>
    </View>
  );
}

function DrawerAgentRow(props: {
  skillName: Accessor<string>;
  agent: Accessor<AgentProfileRecord>;
  linksSet: Accessor<ReadonlySet<string>>;
  ops: DrawerOps;
}): JSX.Element {
  const linked = computed(() => {
    const a = props.agent();
    const set = props.linksSet();
    return set.has(a.id) || set.has(a.displayName);
  });
  return (
    <View
      testID={`drawer-agent-row-${props.skillName()}-${props.agent().id}`}
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        paddingHorizontal: 8,
        paddingVertical: 6,
        borderRadius: 6,
      }}
      hoverStyle={{ backgroundColor: paletteToken("card_hover") }}
    >
      <View style={{ display: "flex", flexDirection: "column", minWidth: 0, flex: 1 }}>
        <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6, minWidth: 0 }}>
          <AgentBadge
            id={props.agent().id}
            name={props.agent().displayName}
            icon={props.agent().icon}
            active={linked()}
            size={18}
          />
          <View style={{ minWidth: 0, overflow: "hidden" }}>
            <Text
              style={{
                fontSize: 11,
                fontWeight: "500",
                color: paletteToken("fg"),
              }}
            >
              {props.agent().displayName}
            </Text>
          </View>
        </View>
        <SaveStatus id={`link:${props.skillName()}:${props.agent().id}`} />
      </View>
      <SlideSwitch
        testID={`drawer-toggle-${props.skillName()}-${props.agent().id}`}
        checked={linked()}
        accessibilityLabel={`${props.skillName()} · ${props.agent().displayName}`}
        onChange={() =>
          runToggle(props.ops, props.skillName(), props.agent().id, !linked())
        }
      />
    </View>
  );
}

// ---- 动作脚（drawer_actions + detail_uninstall） ------------------------------

function DrawerActions(p: { props: DetailDrawerSlotProps; ops: DrawerOps }): JSX.Element {
  const updating = computed(() => {
    const skill = p.props.skill;
    return skill !== null && skillUpdateInFlight(skill, p.props.busyToken, p.props.updatingBatch);
  });
  const showUpdate = computed(
    () =>
      p.props.skill !== null &&
      showSkillUpdateAction(p.props.skill, p.props.settledUpdates),
  );
  const updateLocked = computed(() => updating() || p.props.busyToken !== null);
  const removing = computed(() => {
    const skill = p.props.skill;
    return skill !== null && p.props.busyToken === `uninstall:${skill.name}`;
  });
  const overwritesLocal = computed(
    () => p.props.skill?.upstreamChange?.kind === "local_changes",
  );
  const name = computed(() => p.props.skill?.name ?? "");

  return (
    <If when={p.props.skill !== null}>
      <View
        style={{
          display: "flex",
          flexDirection: "column",
          gap: 8,
          flexShrink: 0,
          paddingHorizontal: 16,
          paddingVertical: 12,
          borderTopWidth: 1,
          borderTopColor: paletteToken("border"),
        }}
      >
        <ActionButton
          testID="drawer-view-skill-md"
          glyph="fileText"
          label={t("detailPanel.viewSkillMd")}
          onPress={() => (p.props.onOpenReader ?? openSkillReader)(name())}
        />
        <If when={showUpdate()}>
          <ActionButton
            testID="drawer-update-btn"
            glyph="chevronsUp"
            label={
              updating()
                ? t("common.updating")
                : overwritesLocal()
                  ? t("skillCard.updateOverwritesLocal")
                  : t("common.update")
            }
            bg={paletteToken("warn")}
            fg={paletteToken("on_warn")}
            border={paletteToken("warn")}
            emphasized
            busy={updating()}
            disabled={updateLocked()}
            onPress={() => {
              if (updateLocked()) return;
              (p.props.onUpdate ?? updateSkill)(name());
            }}
          />
        </If>
        <SaveStatus id={`update:${name()}`} />
        <If when={p.props.skill?.skillType === "local"}>
          <ActionButton
            testID="drawer-publish-btn"
            glyph="gitBranch"
            label={pt("publish.action")}
            onPress={() => openPublishSkill(name())}
          />
        </If>
        <ActionButton
          testID="drawer-open-folder-btn"
          glyph="folder"
          label={t("detailPanel.openFolder")}
          onPress={() => (p.props.onOpenFolder ?? openSkillFolder)(name())}
        />
        <UninstallButton
          name={name()}
          spinning={removing()}
          label={removing() ? t("common.uninstalling") : t("common.uninstall")}
          onPress={() => {
            const target = name();
            openUninstallConfirm(uninstallTitleNamed(target), () => {
              // on_ok：先收抽屉再执行（GPUI select_detail(None) 顺序）。
              p.props.onClose();
              runUninstall(p.ops, target);
              return true;
            });
          }}
        />
      </View>
    </If>
  );
}

/** chrome::action_button：描边命令钮；emphasize 的悬停走透明度（更新钮
 * 的 warn 填充分支）。 */
function ActionButton(props: {
  testID: string;
  glyph: "fileText" | "chevronsUp" | "folder" | "gitBranch";
  label: string;
  bg?: string;
  fg?: string;
  border?: string;
  emphasized?: boolean;
  busy?: boolean;
  disabled?: boolean;
  onPress(): void;
}): JSX.Element {
  const ink = () => props.fg ?? paletteToken("fg");
  const inactive = () => props.busy === true || props.disabled === true;
  return (
    <View
      testID={props.testID}
      disabled={inactive()}
      accessibilityState={{ busy: props.busy === true }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 8,
        width: "100%",
        paddingVertical: 8,
        paddingHorizontal: 8,
        borderRadius: 10,
        borderWidth: 1,
        ...glassSurface("well"),
        ...(props.border ? { borderColor: props.border } : {}),
        ...(props.bg ? { backgroundColor: props.bg } : {}),
        opacity: inactive() ? 0.7 : 1,
        cursor: inactive() ? "default" : "pointer",
      }}
      hoverStyle={
        inactive()
          ? undefined
          : props.emphasized
            ? { opacity: 0.92 }
            : glassHover("well")
      }
      onPress={props.onPress}
    >
      {props.glyph === "chevronsUp" ? (
        <SkillUpdateIcon busy={props.busy === true} size={14} color={ink()} />
      ) : (
        <Icon name={props.glyph} size={14} color={ink()} />
      )}
      <Text style={{ fontSize: 11, fontWeight: props.emphasized ? "600" : "500", color: ink() }}>
        {props.label}
      </Text>
    </View>
  );
}

function UninstallButton(props: {
  name: string;
  label: string;
  spinning: boolean;
  onPress(): void;
}): JSX.Element {
  return (
    <View
      testID="drawer-uninstall-btn"
      accessibilityLabel={props.label}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 8,
        width: "100%",
        paddingVertical: 8,
        paddingHorizontal: 8,
        borderRadius: 10,
        borderWidth: 1,
        borderColor: paletteToken("danger_border"),
        backgroundColor: paletteToken("danger_bg"),
        cursor: "pointer",
        ...pressTransition(),
      }}
      hoverStyle={{ backgroundColor: paletteToken("danger_hover"), borderColor: paletteToken("danger") }}
      activeStyle={{ opacity: 0.88 }}
      onPress={props.onPress}
    >
      <IconSpin name="trash" size={14} color={paletteToken("danger_fg")} spin={props.spinning} resetKey={props.name} />
      <Text
        style={{
          fontSize: 11,
          fontWeight: "600",
          color: paletteToken("danger_fg"),
          textAlign: "center",
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

/** index.tsx 的轨道渲染助手：selectedSkill 非空时按名查卡并挂抽屉。读取
 * 全部落在 computed / JSX 子表达式里，避免单行变更整块重建抽屉。 */
export function DetailDrawerTrack(): JSX.Element {
  const currentSkill = computed<SkillRecord | null>((prev) => {
    if (!pageActive() && prev !== undefined) return prev;
    const name = selectedSkill();
    if (name === null) return null;
    return skills().find((record) => record.name === name) ?? null;
  });
  return (
    <If when={pageActive() && selectedSkill() !== null}>
      <View
        testID="my-skills-detail-track"
        style={{ width: "100%", height: "100%", display: "flex" }}
      >
        <DetailDrawerSlot
          skill={currentSkill()}
          agents={profiles()}
          busyToken={busy()}
          updatingBatch={updatingBatch()}
          settledUpdates={settledUpdates()}
          descriptionChoices={descriptionChoices()}
          onClose={() => selectedSkill.set(null)}
        />
      </View>
    </If>
  );
}
