import { Text, View, type JSX, type ViewStyle } from "nsh";
import { CARD_GAP, CARD_ROW_W, SKILL_CARD_H, SKILL_CARD_W } from "../layout";
import { paletteToken } from "../services/themeMode";
import { glassHover, glassSurface } from "./liquidGlass";

// Shared 16px-radius card & row surface tokens for Skills, Marketplace, and Decks.
// Keeps dimensions pinned to `layout.ts` (`SKILL_CARD_W × SKILL_CARD_H`) so grid
// invariants remain exact while delivering a single unified workbench silhouette.

/** Fixed-width card column count for `contentWidth` (`grid.rs columns_for`). */
export function columnsFor(contentWidth: number, cardW = SKILL_CARD_W, gap = CARD_GAP): number {
  if (contentWidth < cardW) return 1;
  const pitch = cardW + gap;
  return Math.floor((contentWidth + gap) / pitch);
}

/** Column count for a measured pane width, falling back to `fallbackContentW`
 * before the first `onLayout` measurement so initial `<List>` packing matches
 * the steady-state 3-column / 2-column track. */
export function gridColumnsForPane(
  paneWidth: number,
  listMode: boolean,
  padX = 0,
  fallbackContentW = CARD_ROW_W,
): number {
  if (listMode) return 1;
  const contentW = paneWidth > 0 ? Math.max(0, paneWidth - padX * 2) : fallbackContentW;
  return columnsFor(contentW);
}

/** Responsive column width matching `repeat(auto-fill, minmax(SKILL_CARD_W, 1fr))`:
 * equals `SKILL_CARD_W` (336) at default 1040px (3 cols) and 688px (2 cols), and
 * distributes residual horizontal slack evenly across columns so left/right edges
 * stay flush with `PageBar` at any window or sidebar width. */
export function cardTrackWidth(
  paneWidth: number,
  listMode: boolean,
  padX = 0,
  fallbackContentW = CARD_ROW_W,
  minCardW = SKILL_CARD_W,
  gap = CARD_GAP,
): number {
  const contentW = paneWidth > 0 ? Math.max(0, paneWidth - padX * 2) : fallbackContentW;
  if (contentW <= 0) return minCardW;
  if (listMode) return contentW;
  const cols = columnsFor(contentW, minCardW, gap);
  if (cols <= 1) return contentW;
  return Math.floor((contentW - gap * (cols - 1)) / cols);
}

/** Pack a flat item list into fixed-column rows for row-virtualized `<List>`. */
export function packCardRows<T>(items: readonly T[], columns: number): T[][] {
  const cols = Math.max(1, columns);
  const rows: T[][] = [];
  for (let ix = 0; ix < items.length; ix += cols) {
    rows.push(items.slice(ix, ix + cols));
  }
  return rows;
}

// ---- 卡板行（网格 / 列表共用一份行数据） -----------------------------------
//
// 卡板（我的技能、市场、卡组）的 `<List>` 永远按网格列数打包：列表模式把
// 同一行的卡竖排、每槽铺满内容宽，不改行数据。切视图于是只重算行高与卡
// 宽，行键与卡槽键都不变，卡节点原地复用。
//
// 各自打包会让行数与每行槽数一起变（网格 21 行 × 3 槽 vs 列表 61 行 × 1
// 槽），`keyExtractor` 与卡槽键全部换掉，整块卡板销毁重建：实测一次切换
// 5603 个 mount op、4744 个 mount item，39 张卡连同头像 Image 与 78 段文
// 本重新挂载，提交压在视图滑块的 200ms 滑行上就是掉帧（docs/errors.md
// 2026-12-06）。代价是列表模式的视口按行计，一屏 = 一网格行的卡数。

/** 卡板打包用的列数：只跟内容宽走，两种视图一致。 */
export function cardBoardColumns(
  paneWidth: number,
  padX = 0,
  fallbackContentW = CARD_ROW_W,
): number {
  return gridColumnsForPane(paneWidth, false, padX, fallbackContentW);
}

/** 卡板的网格卡宽：列表模式每槽铺满内容宽，不读这个值。 */
export function cardBoardTrackWidth(
  paneWidth: number,
  padX = 0,
  fallbackContentW = CARD_ROW_W,
): number {
  return cardTrackWidth(paneWidth, false, padX, fallbackContentW);
}

/** 一行有多高：网格是一行卡加行距；列表把这一行的卡竖排，整组算一行
 * （`columns` 张卡、卡间 `listGap`）。按最大卡数取值，尾行短也留同样高
 * 度，`<List>` 的均匀行高才成立。 */
export function cardBoardRowStride(
  listMode: boolean,
  columns: number,
  listGap: number,
  cardH = SKILL_CARD_H,
  rowGap = CARD_GAP,
): number {
  return listMode ? Math.max(1, columns) * (cardH + listGap) : cardH + rowGap;
}

/** 卡板一行的布局：网格横排，列表里同一行竖排成一条。 */
export function cardBoardRowStyle(opts: {
  listMode: boolean;
  columns: number;
  listGap: number;
  cardH?: number;
  rowGap?: number;
}): ViewStyle {
  const { listMode, columns, listGap, cardH = SKILL_CARD_H, rowGap = CARD_GAP } = opts;
  return {
    display: "flex",
    flexDirection: listMode ? "column" : "row",
    alignItems: listMode ? "stretch" : "flex-start",
    gap: listMode ? listGap : rowGap,
    height: cardBoardRowStride(listMode, columns, listGap, cardH, rowGap),
    paddingBottom: listMode ? listGap : rowGap,
    width: "100%",
  };
}

export function skillCardFrameStyle(selected: boolean): ViewStyle {
  return {
    width: SKILL_CARD_W,
    height: SKILL_CARD_H,
    borderRadius: 16,
    borderWidth: 1,
    borderCurve: "continuous",
    ...glassSurface(selected ? "cardSelected" : "card"),
    overflow: "hidden",
    display: "flex",
    flexDirection: "column",
    cursor: "pointer",
  };
}

export function skillCardHoverStyle(selected: boolean): ViewStyle {
  return glassHover(selected ? "cardSelected" : "card");
}

/** Omit redundant source strings that duplicate the skill's own name. */
export function distinctSource(
  source: string | null | undefined,
  skillName: string,
): string | null {
  const trimmed = source?.trim();
  if (!trimmed || trimmed === skillName.trim()) return null;
  return trimmed;
}

/** Lightweight inline source metadata rendered in card footers without chrome boxes. */
export function SourceMeta(props: {
  label: string;
  onPress?: () => void;
  testID?: string;
  maxWidth?: number;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        maxWidth: props.maxWidth ?? 144,
        flexShrink: 1,
        minWidth: 0,
        cursor: props.onPress ? "pointer" : "default",
      }}
      hoverStyle={props.onPress ? { opacity: 0.78 } : undefined}
      onPress={props.onPress}
    >
      <Text
        style={{
          fontSize: 10,
          color: paletteToken("fg_muted"),
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}
