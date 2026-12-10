import {
  Canvas,
  Overlay,
  Path2D,
  Scroll,
  Text,
  View,
  cleanup,
  computed,
  signal,
  type Accessor,
  type JSX,
  type ViewRef,
} from "nsh";
import { paletteToken } from "../../services/themeMode";
import { Tip } from "../../chrome/tooltip";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { createPopoverMotion } from "../../chrome/motion";
import { readerLineTheme, type ReaderLineTheme } from "./readerStyle";
import { rt } from "./readerStrings";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
// 译文样式菜单（reader_style.rs）—— 阅读器头部行里的样式按钮、它锚定的弹层
// 菜单，以及「当前保存样式 → 译文行主题」的读数。从 skillReaderSlot.tsx 拆出
// （单文件约 1000 行上限），由 createReaderStyleMenu 注入桥与代数：桥是 slot
// 的模块级可换变量（真桥 / 测试假桥），代数是译文落地与换样式后的重绘节拍。

/** 菜单只用到桥的这三样（结构类型：slot 的 ReaderBridge 直接满足）。 */
interface StyleBridge {
  /** 样式菜单目录（reader_themes，菜单顺序）。 */
  readerThemes(): { id: string; labelKey: string }[];
  /** 保存的译文行样式（canonicalized，默认 quote）。 */
  readerTheme(): string;
  /** 写译文行样式（apply_theme :143），不写其他设置。 */
  setReaderTheme(id: string): void | Promise<void>;
}

export interface ReaderStyleMenu {
  /** 头部行里的样式按钮（弹层锚在它上面）。 */
  StyleButton(): JSX.Element;
  /** 当前保存样式对应的译文行主题（代数里重读：换样式 / 译文落地）。 */
  activeLineTheme: Accessor<ReaderLineTheme>;
  /** 收起菜单（阅读器关闭时）。 */
  close(): void;
}

// ---- 本地图形（chrome/icons 无 highlighter 字形；切片自持，24×24 stroke
//      网格同款） -----------------------------------------------------------

const GLYPHS: Record<string, string[]> = {
  // Lucide "highlighter"：笔尖加笔杆。
  highlighter: [
    "m9 11-6 6v3h9l3-3",
    "m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4",
  ],
  // Lucide "check"：样式菜单的选中勾（chrome/icons 同形）。
  check: ["M20 6 9 17l-5-5"],
};

function Glyph(props: { name: keyof typeof GLYPHS; size?: number; color: string }): JSX.Element {
  const size = props.size ?? 14;
  const scale = size / 24;
  return (
    <Canvas
      style={{ width: size, height: size, flexShrink: 0 }}
      draw={(cx) => {
        cx.scale(scale, scale);
        cx.strokeStyle = props.color;
        cx.lineWidth = 2;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        for (const d of GLYPHS[props.name]) {
          cx.stroke(new Path2D(d));
        }
      }}
    />
  );
}

export function createReaderStyleMenu(deps: {
  /** 当前生效的桥（slot 在宿主挂载时换假桥）。 */
  bridge(): StyleBridge;
  /** 代数：译文落地 / 拒绝 / 清标记 / 换样式后 bump。 */
  generation(): number;
  /** 换样式后让译文行重绘。 */
  bump(): void;
}): ReaderStyleMenu {
  const menuOpen = signal(false);
  const triggerRef = signal<ViewRef | null>(null);

  /** 当前保存样式（代数里重读：换样式/译文落地后只读一次桥）。 */
  const currentTheme = computed(() => {
    void deps.generation();
    return deps.bridge().readerTheme();
  });
  const activeLineTheme = computed(() => readerLineTheme(currentTheme()));

  /** 样式按钮：highlighter 图标，弹层锚定触发器（sortMenu 同款 Overlay），
   * 320 宽菜单、8 行可见（VISIBLE_ROWS×ROW_H）内滚。 */
  function StyleButton(): JSX.Element {
    return (
      <View style={{ position: "relative", display: "flex", flexShrink: 0 }}>
        <View
          ref={(node) => {
            triggerRef.set(node);
          }}
        >
          <View
            testID="skill-md-style"
            tooltip={<Tip text={rt("settings.tranReaderTheme")} />}
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              width: 26,
              height: 26,
              borderRadius: 6,
              cursor: "pointer",
            }}
            hoverStyle={glassHover("ghost")}
            onPress={() => menuOpen.update((open) => !open)}
          >
            <Glyph name="highlighter" size={14} color={paletteToken("fg_muted")} />
          </View>
        </View>
        <If when={menuOpen()}>
          <Overlay
            anchor={triggerRef()}
            placement="top"
            align="end"
            offset={6}
            onPressOutside={() => menuOpen.set(false)}
            onCancel={() => menuOpen.set(false)}
          >
            <StyleMenu />
          </Overlay>
        </If>
      </View>
    );
  }

  function StyleMenu(): JSX.Element {
    const themes = deps.bridge().readerThemes();
    const menu = createPopoverMotion("up");
    cleanup(() => menu.stop());
    return (
      <View
        testID="skill-md-style-menu"
        style={{
          display: "flex",
          width: 320,
          borderRadius: 12,
          borderWidth: 1,
          ...glassSurface("elevated"),
          ...menu.style,
        }}
        onPress={() => {
          // 吞掉按压，透明幕不收菜单。
        }}
      >
        <View style={{ width: "100%", height: 8 * 44 }}>
          <Scroll testID="skill-md-style-list" smoothWheel wheelLineHeight={WHEEL_LINE_HEIGHT} style={{ width: "100%", height: "100%" }}>
            <View style={{ display: "flex", flexDirection: "column", gap: 4, padding: 4 }}>
              <Each of={themes} key={(theme) => theme.id}>
                {(theme: () => { id: string; labelKey: string }) => (
                  <StyleRow
                    id={theme().id}
                    labelKey={theme().labelKey}
                    selected={theme().id === currentTheme()}
                  />
                )}
              </Each>
            </View>
          </Scroll>
        </View>
      </View>
    );
  }

  /** 样式行（style_row :89-141）：样式样例 + 名称（96 宽）+ 选中 Check。 */
  function StyleRow(props: { id: string; labelKey: string; selected: boolean }): JSX.Element {
    const line = readerLineTheme(props.id);
    return (
      <View
        testID={`skill-md-style-${props.id}`}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          width: "100%",
          minWidth: 0,
          paddingHorizontal: 8,
          paddingVertical: 4,
          borderRadius: 6,
          backgroundColor: props.selected ? paletteToken("accent_soft") : "transparent",
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
        onPress={() => applyTheme(props.id)}
      >
        <View
          style={{
            flex: 1,
            minWidth: 0,
            overflow: "hidden",
            display: "flex",
            ...line.view,
          }}
        >
          <Text style={{ fontSize: 14, fontWeight: "600", ...line.text }}>
            {rt("settings.tranStyleSample")}
          </Text>
        </View>
        <Text
          style={{
            width: 96,
            flexShrink: 0,
            fontSize: 12,
            color: props.selected ? paletteToken("fg") : paletteToken("fg_muted"),
          }}
        >
          {rt(props.labelKey)}
        </Text>
        <View style={{ width: 14, height: 14, flexShrink: 0 }}>
          <If when={props.selected}>
            <Glyph name="check" size={14} color={paletteToken("accent")} />
          </If>
        </View>
      </View>
    );
  }

  function applyTheme(id: string): void {
    menuOpen.set(false);
    try {
      const result = deps.bridge().setReaderTheme(id);
      if (result && typeof (result as Promise<void>).then === "function") {
        void (result as Promise<void>)
          .catch((err) => {
            console.warn("failed to save the reader style:", String(err));
          })
          .finally(() => {
            deps.bump();
          });
        return;
      }
    } catch (err) {
      console.warn("failed to save the reader style:", String(err));
    }
    deps.bump();
  }

  return {
    StyleButton,
    activeLineTheme,
    close: () => menuOpen.set(false),
  };
}
