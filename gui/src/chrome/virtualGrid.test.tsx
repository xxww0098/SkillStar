import { expect, open, test } from "nsh/test";
import {
  CARD_GAP,
  CARD_ROW_W,
  DETAIL_COLUMN_W,
  PAGE_PAD,
  SKILL_CARD_H,
  SKILL_CARD_W,
  WINDOW_H,
  WINDOW_W,
} from "../layout";
import {
  cardBoardColumns,
  cardBoardRowStride,
  cardBoardRowStyle,
  cardBoardTrackWidth,
  cardTrackWidth,
  columnsFor,
  gridColumnsForPane,
  packCardRows,
} from "./cardShell";

const HOST = "./virtualGrid.test.host.tsx";

test("columnsFor, gridColumnsForPane, cardTrackWidth, and packCardRows preserve grid packing invariants", () => {
  expect(columnsFor(SKILL_CARD_W - 1)).toBe(1);
  expect(columnsFor(CARD_ROW_W)).toBe(3);
  expect(columnsFor(CARD_ROW_W - DETAIL_COLUMN_W)).toBe(2);

  // paneWidth === 0 falls back cleanly before initial onLayout measurement.
  expect(gridColumnsForPane(0, false, 0, CARD_ROW_W)).toBe(3);
  expect(gridColumnsForPane(0, false, 0, CARD_ROW_W - DETAIL_COLUMN_W)).toBe(2);
  expect(gridColumnsForPane(1280, true, 20, CARD_ROW_W)).toBe(1);

  // Responsive column track width matches 336px at default pane widths and expands flush elsewhere.
  expect(cardTrackWidth(CARD_ROW_W + PAGE_PAD * 2, false, PAGE_PAD)).toBe(SKILL_CARD_W);
  expect(cardTrackWidth(CARD_ROW_W - DETAIL_COLUMN_W + PAGE_PAD * 2, false, PAGE_PAD)).toBe(SKILL_CARD_W);
  expect(cardTrackWidth(960, false, PAGE_PAD)).toBe(452);
  expect(cardTrackWidth(1260, false, PAGE_PAD)).toBe(396);
  expect(cardTrackWidth(1260, true, PAGE_PAD)).toBe(1220);

  expect(packCardRows([1, 2, 3, 4, 5, 6, 7], 3)).toEqual([[1, 2, 3], [4, 5, 6], [7]]);
  expect(packCardRows([], 3)).toEqual([]);
});

test("card boards pack rows by grid columns in both views and only restyle on a switch", () => {
  // 打包用的列数与卡宽只跟内容宽走：切网格/列表不重新打包
  // （docs/errors.md 2026-12-06）。
  expect(cardBoardColumns(CARD_ROW_W + PAGE_PAD * 2, PAGE_PAD)).toBe(3);
  expect(cardBoardColumns(CARD_ROW_W - DETAIL_COLUMN_W + PAGE_PAD * 2, PAGE_PAD)).toBe(2);
  expect(cardBoardColumns(960, PAGE_PAD)).toBe(2);
  expect(cardBoardTrackWidth(CARD_ROW_W + PAGE_PAD * 2, PAGE_PAD)).toBe(SKILL_CARD_W);
  expect(cardBoardTrackWidth(960, PAGE_PAD)).toBe(452);

  // 网格一行 = 一行卡高加行距；列表一行 = 同一组卡竖排的总高。
  expect(cardBoardRowStride(false, 3, 8)).toBe(SKILL_CARD_H + CARD_GAP);
  expect(cardBoardRowStride(true, 3, 8)).toBe(3 * (SKILL_CARD_H + 8));
  expect(cardBoardRowStride(true, 1, 8)).toBe(SKILL_CARD_H + 8);

  const grid = cardBoardRowStyle({ listMode: false, columns: 3, listGap: 8 });
  expect(grid.flexDirection).toBe("row");
  expect(grid.alignItems).toBe("flex-start");
  expect(grid.height).toBe(SKILL_CARD_H + CARD_GAP);
  expect(grid.paddingBottom).toBe(CARD_GAP);

  const list = cardBoardRowStyle({ listMode: true, columns: 3, listGap: 8 });
  expect(list.flexDirection).toBe("column");
  expect(list.alignItems).toBe("stretch");
  expect(list.gap).toBe(8);
  expect(list.height).toBe(3 * (SKILL_CARD_H + 8));
  // 行高 = 三张卡 + 两个卡间 + 行底 8 = 3 × (卡高 + 8)：行边界处的间距
  // 与卡间距一致，均匀行高成立。
  expect(list.paddingBottom).toBe(8);
});

test("MarketBoard, PublisherBoardPane, and SkillCard/RepoAvatar virtualize 90-item datasets", async () => {
  const app = await open(HOST, { width: WINDOW_W, height: WINDOW_H });

  // 1. MarketBoard: head cards mounted, tail card #89 virtualized out across viewports.
  await app.waitUntil(() => app.shows("id:mk-card-skill-00"));
  expect(app.shows("id:mk-card-skill-89")).toBe(false);

  await app.setViewport(960, WINDOW_H);
  await app.waitUntil(() => app.shows("id:mk-card-skill-00"));
  expect(app.shows("id:mk-card-skill-89")).toBe(false);

  await app.setViewport(1440, WINDOW_H);
  await app.waitUntil(() => app.shows("id:mk-card-skill-00"));
  expect(app.shows("id:mk-card-skill-89")).toBe(false);

  await app.setViewport(WINDOW_W, WINDOW_H);
  await app.waitUntil(() => app.shows("id:mk-card-skill-00"));

  // 2. PublisherBoardPane repos: repo-00 mounted, repo-89 virtualized out.
  await app.press("id:vg-scene-pub-repos");
  await app.waitUntil(() => app.shows("id:pub-repo-row-repo-00"));
  expect(app.shows("id:pub-repo-row-repo-89")).toBe(false);

  // 3. PublisherBoardPane repo skills: pub-skill-00 mounted, pub-skill-89 virtualized out.
  await app.press("id:vg-scene-pub-skills");
  await app.waitUntil(() => app.shows("id:mk-card-pub-skill-00"));
  expect(app.shows("id:mk-card-pub-skill-89")).toBe(false);

  // 4. SkillCard + RepoAvatar fallback branches render without error.
  await app.press("id:vg-scene-skill-card");
  await app.waitUntil(() => app.shows("id:skill-card-local-demo"));
  expect(app.shows("id:vg-avatar-branch")).toBe(true);
  expect(app.shows("id:vg-avatar-local")).toBe(true);
});
