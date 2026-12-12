// 账号额度卡的各家专属品牌暗色温背景层与深色恒定表面原语：
// 1. 每家受管 Agent 拥有独立设计的暗色温氛围渐变与半调点阵（设计矢量源文件见
//    gui/assets/usage-backdrops/*.svg，运行时加载预渲染并内联的 data:image/jpeg;base64,…），
//    兼顾单文件二进制零路径依赖与系统原生图片硬解（首帧直出、零卡顿）。
// 2. 无论应用处于深色（current）还是浅色（paper）主题，所有额度卡片统一保持恒定深色卡面，
//    语义色直接对齐 theme.json 的 current 暗色系（paletteToken(token, "current")）。
// 3. 配额内舱（QuotaArea / CompactQuotaWell）采用与外层卡片 1:1 同坐标对齐的双层光学磨砂：
//    不依赖 macOS AppKit `backdropFilter`（NSVisualEffectView 在卡片子树内会退化为不透明浅灰底板），
//    而是在内舱裁切框内对齐叠加原生离屏解码的 `<Image blurRadius={15}>` 模糊品牌层与深色玻璃光泽，
//    让外圈保持锐利半调点阵、内舱呈现温润通透的真实品牌色毛玻璃。

import { Image, View, type JSX, type ViewStyle } from "nsh";
import { hexAlpha, paletteToken, type PaletteToken } from "../../services/themeMode";
import { BRAND_BACKDROP_URIS, type BrandMarkKey } from "./brandBackdropData";

export type { BrandMarkKey };
export type UsageCardToken = PaletteToken;

/** 读取额度卡内部恒定深色语义色（严格对齐 theme.json current 暗色系，不随浅色模式反转）。 */
export function usageCardToken(token: UsageCardToken): string {
  return paletteToken(token, "current");
}

interface BrandCardAtmosphere {
  /** 图片加载前或角落露底时的同色温暗色底板。 */
  readonly cardBg: string;
  /** 常态细描边（带微弱品牌色温高光）。 */
  readonly borderIdle: string;
  /** 悬停细描边。 */
  readonly borderHover: string;
  /** 当前在役卡片的强调描边。 */
  readonly borderServing: string;
}

/** 每家受管智能体 + fallback 的专属暗色温表面氛围表。 */
export const BRAND_CARD_ATMOSPHERES: Readonly<Record<BrandMarkKey, BrandCardAtmosphere>> = {
  codex: {
    cardBg: "#15161d",
    borderIdle: "rgba(203, 213, 225, 0.16)",
    borderHover: "rgba(226, 232, 240, 0.30)",
    borderServing: "rgba(148, 163, 184, 0.44)",
  },
  "claude-code": {
    cardBg: "#2b1711",
    borderIdle: "rgba(242, 157, 124, 0.22)",
    borderHover: "rgba(248, 180, 152, 0.38)",
    borderServing: "rgba(232, 132, 94, 0.52)",
  },
  antigravity: {
    cardBg: "#121a2e",
    borderIdle: "rgba(147, 197, 253, 0.20)",
    borderHover: "rgba(191, 219, 254, 0.34)",
    borderServing: "rgba(96, 165, 250, 0.48)",
  },
  cursor: {
    cardBg: "#17191f",
    borderIdle: "rgba(226, 232, 240, 0.16)",
    borderHover: "rgba(241, 245, 249, 0.28)",
    borderServing: "rgba(148, 163, 184, 0.44)",
  },
  grok: {
    cardBg: "#181524",
    borderIdle: "rgba(199, 210, 254, 0.18)",
    borderHover: "rgba(224, 231, 255, 0.32)",
    borderServing: "rgba(165, 180, 252, 0.46)",
  },
  kiro: {
    cardBg: "#201230",
    borderIdle: "rgba(216, 180, 254, 0.22)",
    borderHover: "rgba(233, 213, 255, 0.36)",
    borderServing: "rgba(192, 132, 252, 0.50)",
  },
  zcode: {
    cardBg: "#0e2029",
    borderIdle: "rgba(103, 232, 249, 0.20)",
    borderHover: "rgba(165, 243, 252, 0.34)",
    borderServing: "rgba(34, 211, 238, 0.48)",
  },
  "devin-desktop": {
    cardBg: "#0f212e",
    borderIdle: "rgba(125, 211, 252, 0.20)",
    borderHover: "rgba(186, 230, 253, 0.34)",
    borderServing: "rgba(56, 189, 248, 0.48)",
  },
  workbuddy: {
    cardBg: "#0e241d",
    borderIdle: "rgba(110, 231, 183, 0.20)",
    borderHover: "rgba(167, 243, 208, 0.34)",
    borderServing: "rgba(52, 211, 153, 0.48)",
  },
  "qoder-cn": {
    cardBg: "#112518",
    borderIdle: "rgba(134, 239, 172, 0.20)",
    borderHover: "rgba(187, 247, 208, 0.34)",
    borderServing: "rgba(74, 222, 128, 0.48)",
  },
  opencode: {
    // 官方站是黑白两色，Zen 另有一个暖陶土色（#cf9c80）：近黑的暖炭底配陶土色的光。
    cardBg: "#141110",
    borderIdle: "rgba(236, 220, 208, 0.16)",
    borderHover: "rgba(245, 232, 222, 0.28)",
    borderServing: "rgba(207, 156, 128, 0.46)",
  },
  deepseek: {
    // 官方的品牌蓝（#4D6BFE）：近黑的深蓝底配冷蓝的光。
    cardBg: "#0c1229",
    borderIdle: "rgba(165, 184, 255, 0.18)",
    borderHover: "rgba(205, 216, 255, 0.32)",
    borderServing: "rgba(99, 132, 255, 0.46)",
  },
  fallback: {
    cardBg: "#161621",
    borderIdle: "rgba(199, 210, 254, 0.16)",
    borderHover: "rgba(224, 231, 255, 0.28)",
    borderServing: "rgba(129, 140, 248, 0.44)",
  },
};

/** 将受管 agent id 或历史别名归一化到品牌背景资源键。 */
export function resolveBrandMarkKey(agentId: string): BrandMarkKey {
  const normalized = agentId.trim().toLowerCase();
  switch (normalized) {
    case "codex":
    case "chatgpt":
      return "codex";
    case "claude-code":
    case "claude":
    case "claude-desktop":
      return "claude-code";
    case "cursor":
    case "grok-build-desktop":
      return "cursor";
    case "antigravity":
    case "agy":
      return "antigravity";
    case "grok":
    case "grok-app":
    case "grok-build-tui":
      return "grok";
    case "kiro":
    case "kiro-cli":
      return "kiro";
    case "zcode":
      return "zcode";
    case "devin-desktop":
    case "devin":
    case "windsurf":
      return "devin-desktop";
    case "workbuddy":
    case "workbuddy-ai":
      return "workbuddy";
    case "qoder-cn":
    case "qoder":
      return "qoder-cn";
    case "opencode":
      return "opencode";
    case "deepseek":
    case "deepseek-harness":
    case "dsh":
      return "deepseek";
    default:
      return "fallback";
  }
}

export function resolveBrandAtmosphere(agentId?: string): BrandCardAtmosphere {
  return BRAND_CARD_ATMOSPHERES[resolveBrandMarkKey(agentId ?? "")];
}

const prefetchedKeys = new Set<BrandMarkKey>();

/** 返回预渲染后的品牌背景 `data:image/jpeg;base64,…` URI，并触发一次原生内存预热。 */
export function resolveBrandBackdropUri(agentId: string): string {
  const key = resolveBrandMarkKey(agentId);
  const uri = BRAND_BACKDROP_URIS[key];
  if (!prefetchedKeys.has(key)) {
    prefetchedKeys.add(key);
    if (typeof Image.prefetch === "function") {
      try {
        void Promise.resolve(Image.prefetch(uri)).catch(() => {});
      } catch {
        // Headless test hosts may not implement Image.prefetch.
      }
    }
  }
  return uri;
}

/**
 * 贴在单张独立额度卡片最底层的品牌背景层（外圈保持清晰半调点阵暗纹）：
 * 按各表面卡片的固定设计宽度采用严格 2:1 原始比例物理尺寸（网格名片卡与紧凑卡 336×168、
 * 托盘卡 340×170），锚定右上角且不随卡片内容行数做 cover 拉伸或放大；以适度暗纹对比度
 * （opacity 0.68）配合顶缘、左缘与底缘同色温线性渐变融入卡片专属暗色底板（cardBg）。
 */
export function AgentBrandBackdrop(props: {
  agentId: string;
  density?: "card" | "compact" | "popover";
  testID?: string;
}): JSX.Element {
  const mode = () => props.density ?? "card";
  const width = () => (mode() === "popover" ? 340 : 336);
  const height = () => (mode() === "popover" ? 170 : 168);
  const baseBg = () => resolveBrandAtmosphere(props.agentId).cardBg;

  return (
    <View
      testID={props.testID}
      accessibilityElementsHidden
      style={{
        position: "absolute",
        top: 0,
        right: 0,
        width: width(),
        height: height(),
        pointerEvents: "none",
        overflow: "hidden",
      }}
    >
      <Image
        accessibilityElementsHidden
        src={resolveBrandBackdropUri(props.agentId)}
        fadeDuration={0}
        style={{
          width: "100%",
          height: "100%",
          opacity: 0.68,
          objectFit: "contain",
          objectPosition: "right top",
        }}
      />
      {/* 顶栏身份区轻柔压暗，避免右上角最亮点阵与邮箱后缀、警告角标及套餐胶囊抢对比度 */}
      <View
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          top: 0,
          height: 30,
          backgroundImage: `linear-gradient(0deg, ${hexAlpha(baseBg(), 0)}, ${hexAlpha(baseBg(), 0.36)})`,
        }}
      />
      {/* 底部边缘柔和消隐到品牌底色，多进度条卡片底部自然过渡无硬边 */}
      <View
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 0,
          height: 42,
          backgroundImage: `linear-gradient(180deg, ${hexAlpha(baseBg(), 0)}, ${baseBg()})`,
        }}
      />
      {/* 左侧边缘柔和消隐到品牌底色 */}
      <View
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          bottom: 0,
          width: 34,
          backgroundImage: `linear-gradient(270deg, ${hexAlpha(baseBg(), 0)}, ${baseBg()})`,
        }}
      />
    </View>
  );
}

/**
 * 仅作用于配额进度条内舱（QuotaArea / CompactQuotaWell）的 1:1 同坐标对齐光学毛玻璃层：
 * 1. 先用卡片自身同色温底色（cardBg）遮住正下方的锐利点阵，避免尖锐颗粒透出；
 * 2. 按内舱相对外卡右上角的精确偏移（-offsetTop / -insetRight）对齐绘制原生离屏高斯模糊
 *    （`blurRadius={15}`）的品牌图像，使跨越内舱边界的点阵图案无缝化开为柔和品牌色晕；
 * 3. 叠加深邃暗色半透明折射层（绝不发灰），且跨平台与离屏长截图均 100% 一致生效。
 */
export function QuotaFrostedBackdrop(props: {
  agentId?: string;
  density?: "card" | "popover";
  offsetTop?: number;
  insetRight?: number;
}): JSX.Element {
  const mode = () => props.density ?? "card";
  const width = () => (mode() === "popover" ? 340 : 336);
  const height = () => (mode() === "popover" ? 170 : 168);
  const top = () => -(props.offsetTop ?? 34);
  const right = () => -(props.insetRight ?? (mode() === "popover" ? 11 : 12));
  const baseBg = () => resolveBrandAtmosphere(props.agentId).cardBg;

  return (
    <View
      accessibilityElementsHidden
      style={{
        position: "absolute",
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        borderRadius: mode() === "popover" ? 9 : 8,
        borderCurve: "continuous",
        backgroundColor: baseBg(),
        pointerEvents: "none",
        overflow: "hidden",
      }}
    >
      <View
        style={{
          position: "absolute",
          top: top(),
          right: right(),
          width: width(),
          height: height(),
          overflow: "hidden",
        }}
      >
        <Image
          accessibilityElementsHidden
          src={resolveBrandBackdropUri(props.agentId ?? "")}
          blurRadius={15}
          fadeDuration={0}
          style={{
            width: "100%",
            height: "100%",
            opacity: 0.92,
            objectFit: "contain",
            objectPosition: "right top",
          }}
        />
        <View
          style={{
            position: "absolute",
            left: 0,
            right: 0,
            bottom: 0,
            height: 44,
            backgroundImage: `linear-gradient(180deg, ${hexAlpha(baseBg(), 0)}, ${baseBg()})`,
          }}
        />
        <View
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            bottom: 0,
            width: 36,
            backgroundImage: `linear-gradient(270deg, ${hexAlpha(baseBg(), 0)}, ${baseBg()})`,
          }}
        />
      </View>
      {/* 深邃暗色玻璃调光层 + 微弱斜向折射光泽，消除发灰感并衬托亮色进度条 */}
      <View
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          right: 0,
          bottom: 0,
          backgroundColor: "rgba(5, 7, 14, 0.42)",
          backgroundImage:
            "linear-gradient(135deg, rgba(255, 255, 255, 0.06), rgba(255, 255, 255, 0.01) 52%, rgba(0, 0, 0, 0.20))",
        }}
      />
    </View>
  );
}

/** 托盘弹窗中独立于主品牌卡片下方的「备选账号」抽屉底面（纯中性深色，不含品牌点阵背景，不随浅色主题发白）。 */
export function quotaAlternatesDrawerSurface(): ViewStyle {
  return {
    borderCurve: "continuous",
    backgroundColor: "#14151c",
    borderColor: "rgba(255, 255, 255, 0.11)",
  };
}

/** 额度卡片外框表面（深浅主题恒定深色，按 Agent 呈现专属暗色温底板与名片细高光描边）。 */
export function usageCardSurface(
  selected: boolean,
  serving: boolean,
  agentId?: string,
): ViewStyle {
  const atm = resolveBrandAtmosphere(agentId);
  return {
    borderCurve: "continuous",
    backgroundColor: atm.cardBg,
    borderColor: selected
      ? usageCardToken("accent")
      : serving
        ? atm.borderServing
        : atm.borderIdle,
    boxShadow: [
      { x: 0, y: 1, blur: 0, color: "rgba(255, 255, 255, 0.08)", inset: true },
    ],
  };
}

/** 额度卡片悬停描边高亮。 */
export function usageCardHover(
  selected: boolean,
  serving: boolean,
  agentId?: string,
): ViewStyle {
  const atm = resolveBrandAtmosphere(agentId);
  return {
    borderColor: selected || serving ? usageCardToken("accent") : atm.borderHover,
  };
}

/** 深色磨砂配额舱外框（不挂 AppKit backdropFilter 以免产生 NSVisualEffectView 死灰底板）。 */
export function quotaWellSurface(): ViewStyle {
  return {
    borderCurve: "continuous",
    backgroundColor: "rgba(8, 8, 13, 0.44)",
    borderColor: "rgba(255, 255, 255, 0.13)",
    boxShadow: [
      { x: 0, y: 1, blur: 0, color: "rgba(255, 255, 255, 0.07)", inset: true },
    ],
  };
}

/** 半透明深色配额舱内部分隔细线。 */
export function quotaWellDividerColor(): string {
  return "rgba(255, 255, 255, 0.09)";
}

/** 卡片底部紧凑操作按钮的深色通透胶囊底面（保持同色温深暗，不发灰）。 */
export function quotaActionButtonSurface(): ViewStyle {
  return {
    borderCurve: "continuous",
    backgroundColor: "rgba(7, 9, 16, 0.56)",
    borderColor: "rgba(255, 255, 255, 0.14)",
  };
}

/** 紧凑卡片与元数据胶囊的深色通透底面。 */
export function quotaChipSurface(): ViewStyle {
  return {
    borderCurve: "continuous",
    backgroundColor: "rgba(8, 8, 13, 0.56)",
    borderColor: "rgba(255, 255, 255, 0.13)",
  };
}
