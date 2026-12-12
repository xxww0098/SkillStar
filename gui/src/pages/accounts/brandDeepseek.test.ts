// DeepSeek 在账号页的落点（纯逻辑）：品牌底纹，与钱包账号在卡上读的是金额、不是点数。额度卡的
// 氛围每家一份，漏了的那家会悄悄落到兜底底纹、不报错，所以这里钉住 DeepSeek 解析得到自己的
// 键；三行读数怎么从真实回答里来由 ss-accounts 定（usage/fetch/deepseek.rs），怎么写在卡上
// 在 moneyReadings.test.tsx。

import { expect, test } from "nsh/test";
import { BRAND_CARD_ATMOSPHERES, resolveBrandAtmosphere, resolveBrandMarkKey } from "./brandBackdrop";
import { BRAND_BACKDROP_URIS } from "./brandBackdropData";

test("deepseek has its own brand backdrop, never the fallback", () => {
  expect(resolveBrandMarkKey("deepseek")).toBe("deepseek");
  // 图标表把 MCP 侧的 `dsh` 也认成 DeepSeek，底纹跟着认。
  expect(resolveBrandMarkKey(" DeepSeek ")).toBe("deepseek");
  expect(resolveBrandMarkKey("deepseek-harness")).toBe("deepseek");
  expect(resolveBrandMarkKey("dsh")).toBe("deepseek");

  const backdrop = BRAND_BACKDROP_URIS.deepseek;
  expect(backdrop.startsWith("data:image/jpeg;base64,/9j/")).toBe(true);
  expect(backdrop).not.toBe(BRAND_BACKDROP_URIS.fallback);

  const atmosphere = resolveBrandAtmosphere("deepseek");
  const fallback = BRAND_CARD_ATMOSPHERES.fallback;
  for (const field of ["cardBg", "borderIdle", "borderHover", "borderServing"] as const) {
    expect(atmosphere[field]).not.toBe(fallback[field]);
  }
  expect(atmosphere.cardBg).toMatch(/^#[0-9a-f]{6}$/);
});
