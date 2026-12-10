import {
  List,
  View,
  computed,
  effect,
  signal,
  untracked,
  type JSX,
  type ListRef,
} from "nsh";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { Pulse } from "../../chrome/feedback";
import { bindDelayedFlag } from "../../chrome/delayedFlag";
import { crossfadeTransition } from "../../chrome/motion";
import { BackToTopButton, SHOW_AFTER_PX } from "../../chrome/scrollTop";
import {
  cardBoardColumns,
  cardBoardRowStride,
  cardBoardRowStyle,
  cardBoardTrackWidth,
  cardTrackWidth,
  packCardRows,
} from "../../chrome/cardShell";
import { glassSurface } from "../../chrome/liquidGlass";
import { createPaneWidth, shellPanelInnerWidth } from "../../shell/nav";
import {
  CARD_GAP,
  CARD_ROW_W,
  DETAIL_COLUMN_W,
  PAGE_PAD,
  SKILL_CARD_H,
  SKILL_SCROLL_PB,
  SKILL_SCROLL_PT,
} from "../../layout";
import { SkillCard } from "./skillCard";
import {
  ChannelsScope,
  EmptyInstalled,
  EmptySearch,
  ErrorBanner,
} from "./emptyStates";
import { SelectionBarSlot } from "./selectionBarSlot";
import type { SkillRecord } from "./filters";
import {
  currentFiltered,
  error,
  loading,
  pageActive,
  scope,
  searchQuery,
  selectedSkill,
  skills,
  viewList,
} from "./state";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
// 画布 — my_skills/canvas.rs + view.rs 对位。
//
// 网格/列表都走 nsh List 虚拟化（uniform_list 对位）：只建视口附近的行。
// 网格模式把过滤集按 columnsFor(内容宽) 打包成「一行 N 卡」的行数组
// （grid.rs 固定 336 轨道：卡不随窗宽拉伸，剩余宽度留在行尾）；列表模
// 式**沿用同一份行数据**，只是把这一行的卡在同一行里竖排、每槽铺满内容
// 宽。列数由 onLayout 实测宽度驱动（GPUI 读 viewport 的对位）——详情列
// 开在同一行时让出 DETAIL_COLUMN_W 轨道，列数同帧退一（布局硬关系：默
// 认窗宽关 3 列 / 开 2 列，layout 测试锁）。
//
// 两种视图共用一个数据集是有意为之：各自打包会让每行的槽位与卡数都变
// （网格 21 行 × 3 槽 vs 列表 61 行 × 1 槽），List 的数据、行键与卡槽键
// 全部换掉，整块卡板销毁重建——实测一次切换 5603 个 mount op、4744 个
// mount item，39 张卡连同头像 Image 与 78 段文本重新挂载，提交压在滑块
// 200ms 的滑行上就是掉帧。共用数据集后切换只改样式与行高，卡节点原地
// 复用（见 docs/errors.md 2026-12-06）。代价是列表模式的视口窗口按行
// 计，一屏 3 卡一行，挂载量与网格模式相同。
//
// 骨架 pulse 六片与真实卡同轨道；滚动偏移不进 render（onScroll 只写
// backTop 信号）；视图切换开新偏移开顶（reset_list_scroll）。

export const LIST_GAP = 8;

/** 页体内容宽（优先由 Shell 主面板宽同步推导，独立挂载回退 onLayout 实测）。 */
const canvasPane = createPaneWidth({
  active: () => pageActive() && scope() === "local",
  fromShell: (panelW) => panelW - (selectedSkill() !== null ? DETAIL_COLUMN_W : 0),
});
export const paneWidth = canvasPane.width;

/** 回顶可见（onScroll 驱动，render 不读偏移——canvas.rs back_top_shown）。 */
const backTopShown = signal(false);

/** 画布唯一的列表 ref：回顶按钮与视图切换重置共用。 */
const boardRef = signal<ListRef | null>(null);

export function SkillsCanvas(): JSX.Element {
  // 只在首次空列表时晚 300ms 出骨架。已有数据的刷新不读这个条件。
  const showSkeleton = bindDelayedFlag(() => pageActive() && loading() && skills().length === 0);
  // 视图切换开新数据集：立即回顶（mod.rs reset_list_scroll——网格与列表
  // 不共享偏移）。
  effect(() => {
    void viewList();
    untracked(() => {
      boardRef()?.scrollToOffset({ offset: 0, animated: false });
      backTopShown.set(false);
    });
  });

  // 状态分派走 <If>（view.rs render_main_content 的分派对位）：条件在
  // when 表达式里读取信号，分支互斥；卡板常驻挂载不随筛选重建（滚动
  // 位置与虚拟化状态在筛选变化时保持，GPUI uniform_list 同款）。
  //
  // 两态 scope 各一态页体（ScopePane），两态都常驻：换 scope 只换可见
  // 性。回到本地时重建卡板要挂 3600 多个 view（实测一次提交 60ms，其后
  // 还有三次 ~9ms 的行批），正好压在滑块 200ms 的滑行上，看起来就是掉
  // 帧；常驻后切换只剩一次可见性变更。
  const localShown = () => scope() === "local";
  const visitedChannels = signal(untracked(scope) === "channels");
  effect(() => {
    if (scope() === "channels" && !untracked(visitedChannels)) {
      visitedChannels.set(true);
    }
  });
  const localPaneW = computed<number | undefined>((prev) => {
    const panelW = shellPanelInnerWidth();
    if (panelW <= 0) return undefined;
    if ((!pageActive() || !localShown()) && prev !== undefined) return prev;
    return Math.max(0, panelW - (selectedSkill() !== null ? DETAIL_COLUMN_W : 0));
  });
  const channelsPaneW = computed<number | undefined>((prev) => {
    const w = shellPanelInnerWidth();
    if (w <= 0) return undefined;
    if ((!pageActive() || localShown()) && prev !== undefined) return prev;
    return w;
  });
  return (
    <View
      testID="skills-body"
      style={{
        position: "relative",
        display: "flex",
        flex: 1,
        minHeight: 0,
        minWidth: 0,
        width: "100%",
      }}
    >
      <ScopePane shown={localShown} width={localPaneW}>
        <If when={showSkeleton() && skills().length === 0}>
          <Pane>
            <SkeletonGrid viewList={viewList()} />
          </Pane>
        </If>
        <If when={!loading() && !showSkeleton() && error() !== null}>
          <Pane>
            <ErrorBanner error={error() ?? ""} />
          </Pane>
        </If>
        <If
          when={
            !loading() &&
            !showSkeleton() &&
            error() === null &&
            skills().length === 0
          }
        >
          <Pane>
            <EmptyInstalled />
          </Pane>
        </If>
        <If
          when={
            !loading() &&
            !showSkeleton() &&
            error() === null &&
            skills().length > 0 &&
            currentFiltered().length === 0
          }
        >
          <EmptySearch query={searchQuery()} />
        </If>
        <If
          when={
            error() === null &&
            skills().length > 0 &&
            currentFiltered().length > 0
          }
        >
          <CardPane />
        </If>
      </ScopePane>
      <ScopePane shown={() => !localShown()} width={channelsPaneW}>
        <If when={visitedChannels()}>
          <Pane>
            <ChannelsScope />
          </Pane>
        </If>
      </ScopePane>
      <If when={localShown() && backTopShown() && boardRef() !== null}>
        <BackToTopButton
          label={t("mySkills.backToTop")}
          listRef={boardRef()}
          onClick={() => backTopShown.set(false)}
        />
      </If>
      <If when={localShown()}>
        <SelectionBarSlot />
      </If>
    </View>
  );
}

/** 一态页体（本地 / 共享频道）：常驻挂载，只切可见性与命中。
 *
 * Shell 对页面的保活纪律同款（Shell.tsx「mounted once, switched by
 * display」：同一位置上叠放，用 opacity + pointerEvents + zIndex 切）：
 * 切走的那一态保留布局与实例，List 的虚拟化行、滚动偏移和已解码的品牌
 * 图都留在原地，换回来不重建。 */
function ScopePane(props: {
  shown: () => boolean;
  width: () => number | undefined;
  children: JSX.Element | (JSX.Element | null)[];
}): JSX.Element {
  return (
    <View
      style={{
        position: "absolute",
        top: 0,
        left: 0,
        bottom: 0,
        width: props.width() ?? "100%",
        display: "flex",
        flexDirection: "column",
        opacity: props.shown() ? 1 : 0,
        pointerEvents: props.shown() ? "auto" : "none",
        zIndex: props.shown() ? 1 : 0,
        ...crossfadeTransition(),
      }}
    >
      {props.children}
    </View>
  );
}

/** 页滚动容器（view.rs render_main_content 的 scroller 位置）。 */
function Pane(props: { children: JSX.Element }): JSX.Element {
  return (
    <View
      style={{
        position: "relative",
        display: "flex",
        flex: 1,
        minHeight: 0,
        minWidth: 0,
        width: "100%",
      }}
    >
      {props.children}
    </View>
  );
}

/** 卡板：虚拟化网格/列表（canvas.rs skill_list）。无 props：过滤集、列
 * 数、行距全部在 List 的属性表达式里现读（组件体只执行一次）。
 *
 * 行数据只按网格列数打包，列表模式不改它：两条视图共用同一份行、同一批
 * 行键与卡槽键，切视图只重算样式与行高，卡节点原地复用。 */
function CardPane(): JSX.Element {
  const localActive = (): boolean => pageActive() && scope() === "local";
  const listMode = computed<boolean>((prev) =>
    !localActive() && prev !== undefined ? prev : viewList(),
  );
  const trackWidth = computed<number>((prev) =>
    !localActive() && prev !== undefined ? prev : gridTrackWidthNow(),
  );
  // 列数只跟内容宽走（列表模式也按网格列数打包）：切视图不触发重新打包。
  const columns = computed<number>((prev) =>
    !localActive() && prev !== undefined ? prev : gridColumnsNow(),
  );
  // 一行有多高：网格一行一卡高；列表把这一行的卡竖排，行高是整组卡的总
  // 高（每卡 SKILL_CARD_H、卡间 LIST_GAP）。行高按最大卡数算，尾行短也
  // 留同样高度，List 的均匀行高成立。
  const rowStride = computed<number>((prev) =>
    !localActive() && prev !== undefined
      ? prev
      : cardBoardRowStride(listMode(), columns(), LIST_GAP),
  );
  const packedRows = computed<SkillRecord[][]>((prev) =>
    !localActive() && prev !== undefined
      ? prev
      : packCardRows(currentFiltered(), columns()),
  );
  return (
    <View
      style={{
        position: "relative",
        display: "flex",
        flex: 1,
        minHeight: 0,
        minWidth: 0,
        width: "100%",
      }}
      onLayout={canvasPane.onLayout}
    >
      <List
        ref={(node) => {
          boardRef.set(node);
        }}
        testID="skills-scroll"
        each={packedRows()}
        keyExtractor={(_row, index) => String(index)}
        estimatedItemSize={rowStride()}
        smoothWheel
        wheelLineHeight={WHEEL_LINE_HEIGHT}
        scrollEventThrottle={64}
        style={{ width: "100%", height: "100%" }}
        contentStyle={{
          paddingTop: SKILL_SCROLL_PT,
          paddingBottom: SKILL_SCROLL_PB,
          paddingLeft: PAGE_PAD,
          paddingRight: PAGE_PAD,
        }}
        onScroll={(event) => {
          const shown = event.offset.y > SHOW_AFTER_PX;
          if (shown !== backTopShown()) backTopShown.set(shown);
        }}
      >
        {(row, index) => (
          <View
            testID={`skills-row-${index()}`}
            style={cardBoardRowStyle({
              listMode: listMode(),
              columns: columns(),
              listGap: LIST_GAP,
            })}
          >
            <Each of={row()} key="index">
              {(skill) => (
                <View
                  style={
                    listMode()
                      ? { width: "100%", minWidth: 0 }
                      : {
                          width: trackWidth(),
                          minWidth: trackWidth(),
                          maxWidth: trackWidth(),
                          flexShrink: 0,
                          flexGrow: 0,
                        }
                  }
                >
                  <SkillCard skill={skill} listMode={listMode()} cardWidth={trackWidth()} />
                </View>
              )}
            </Each>
          </View>
        )}
      </List>
    </View>
  );
}

/** 当前列数：按内容宽（onLayout 实测，减页内边距），与视图无关——列表
 * 模式沿用网格列数打包同一份行数据（见文件头注释）。 */
function gridColumnsNow(): number {
  const fallbackW = selectedSkill() !== null ? CARD_ROW_W - DETAIL_COLUMN_W : CARD_ROW_W;
  return cardBoardColumns(paneWidth(), PAGE_PAD, fallbackW);
}

/** 网格卡片列宽：最小 SKILL_CARD_W（336px），有剩余空间时与 PageBar 左右
 * 齐平。列表模式每槽铺满内容宽，不读这个值。 */
function gridTrackWidthNow(): number {
  const fallbackW = selectedSkill() !== null ? CARD_ROW_W - DETAIL_COLUMN_W : CARD_ROW_W;
  return cardBoardTrackWidth(paneWidth(), PAGE_PAD, fallbackW);
}

/** 骨架六片（view.rs render_loading_grid）：与真实卡同轨道的 pulse。 */
export function SkeletonGrid(props: { viewList: boolean }): JSX.Element {
  const skelW = (): number => cardTrackWidth(paneWidth(), props.viewList, PAGE_PAD, CARD_ROW_W);
  return (
    <View
      testID="skills-skeleton"
      accessibilityState={{ busy: true }}
      style={
        props.viewList
          ? {
              display: "flex",
              flexDirection: "column",
              gap: LIST_GAP,
              padding: PAGE_PAD,
              paddingTop: SKILL_SCROLL_PT,
              paddingBottom: SKILL_SCROLL_PB,
              width: "100%",
            }
          : {
              display: "flex",
              flexDirection: "row",
              flexWrap: "wrap",
              gap: CARD_GAP,
              padding: PAGE_PAD,
              paddingTop: SKILL_SCROLL_PT,
              paddingBottom: SKILL_SCROLL_PB,
              width: "100%",
            }
      }
    >
      <Each of={[0, 1, 2, 3, 4, 5]} key={(n) => String(n)}>
        {(index) => (
          <View
            style={{
              height: SKILL_CARD_H,
              width: props.viewList ? "100%" : skelW(),
              flexShrink: 0,
              padding: 14,
              borderRadius: 16,
              borderWidth: 1,
              ...glassSurface("card"),
              display: "flex",
              flexDirection: "column",
              gap: 8,
            }}
          >
            <Pulse id={`skills-load-${index()}-title`} style={{ height: 16, width: 140 }} />
            <Pulse id={`skills-load-${index()}-line`} secondary style={{ height: 12 }} />
            <Pulse id={`skills-load-${index()}-meta`} secondary style={{ height: 12, width: 200 }} />
          </View>
        )}
      </Each>
    </View>
  );
}
