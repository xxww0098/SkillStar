// 一维列表拖动控制器：拖着时被拖的行跟手、越过的行让出它连间距的高度；松手按落点
// 重排一次；落回原槽不写。
// 装置的 layout / viewStyle 读不到 transform，让位与跟手由装置的调试读数给出；装置的
// 拖动步骤不发按着按钮的移动，那一条由测试经 `list-drag` 通道补发（坐标取拖动前
// 指针落点所在的行中心）。

import { expect, open, test } from "nsh/test";

const HOST = "./listDrag.test.host.tsx";

type App = Awaited<ReturnType<typeof open>>;

async function openList(): Promise<App> {
  const app = await open(HOST, { width: 420, height: 420, platform: "macos" });
  await app.waitFor("id:row-c");
  await app.press("id:list-reset");
  return app;
}

/** 装置的调试读数（`行序|idle 或 dragging|落点|各行位移`）。 */
function readout(app: App): string {
  return (
    app.texts().find((text) => text.includes("|idle|") || text.includes("|dragging|")) ?? ""
  );
}

/** 补发一条「按着左键、指针在 `id` 那一行的中心再偏移 `dy`」的移动。 */
async function moveHeld(app: App, id: string, dy: number): Promise<void> {
  const row = app.layout(`id:row-${id}`)!;
  await app.host.send("list-drag", {
    x: row.x + row.width / 2,
    y: row.y + row.height / 2 + dy,
  });
}

test("a held row follows the pointer while the rows it passes make way, and the drop commits once", async () => {
  const app = await openList();
  expect(readout(app)).toBe("a,b,c|idle|-|a:- b:- c:-");

  // 拖着 c（高 40）上行 70pt 不放：成了拖动态、c 跟手，指针还没走过谁的中心时谁也不让。
  await app.dragAndHold("id:row-c", { y: -70 });
  await app.waitUntil(() => readout(app) === "a,b,c|dragging|-|a:- b:- c:pan");
  expect(app.accessibility("id:row-c")?.selected).toBe(true);
  expect(app.accessibility("id:row-b")?.selected).toBe(false);

  // 指针带着 c 越过了 b 的中心：b 让出 c 连间距的 48pt；a 不动，还没落子。
  await moveHeld(app, "c", -70);
  await app.waitUntil(() => readout(app) === "a,b,c|dragging|-|a:- b:translateY(48px) c:pan");

  // 没按着按钮的移动不算（悬停路过不改变让位）。
  await app.host.send("list-drag", { x: 0, y: 0, button: null });
  expect(readout(app)).toBe("a,b,c|dragging|-|a:- b:translateY(48px) c:pan");

  await app.drop();
  await app.waitUntil(() => readout(app) === "a,c,b|idle|2>1|a:- c:- b:-");
});

test("dragging the first row to the end shifts every row it passes up by its own height plus the gap", async () => {
  const app = await openList();

  // 拖着 a（高 50）下行 140pt：越过 b、c 两个中心，两行各让出 58pt。
  await app.dragAndHold("id:row-a", { y: 140 });
  await moveHeld(app, "a", 140);
  await app.waitUntil(() =>
    readout(app) === "a,b,c|dragging|-|a:pan b:translateY(-58px) c:translateY(-58px)",
  );

  await app.drop();
  await app.waitUntil(() => readout(app) === "b,c,a|idle|0>2|b:- c:- a:-");
});

test("a drop that lands on the row's own slot commits nothing", async () => {
  const app = await openList();

  // b 上行 10pt：还没越过 a 的中心，落回原槽，没有落子。
  await app.drag("id:row-b", { y: -10 });
  await app.waitUntil(() => readout(app) === "a,b,c|idle|-|a:- b:- c:-");
});
