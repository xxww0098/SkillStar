import { effect } from "nsh";
import { expect, test } from "nsh/test";
import { setLocale } from "../../services/locale";
import { translationPrefsChanged } from "../../shell/events";
import {
  marketTranslatedText,
  marketTranslationCache,
  queueMarketDescription,
  resetMarketTranslateForTest,
  type MarketTranslateBridge,
} from "./translateQueue";

test("marketplace warm hits coalesce into a single cache commit and skip duplicate lookups", async () => {
  setLocale("zh-CN");
  resetMarketTranslateForTest();
  let tracking = true;
  let cacheWrites = 0;
  effect(() => {
    void marketTranslationCache();
    if (tracking) cacheWrites += 1;
  });

  try {
    cacheWrites = 0;
    let lookups = 0;
    const bridge: MarketTranslateBridge = {
      descriptionsEnabled: () => true,
      needsTranslation: () => true,
      lookup: (src) => {
        lookups += 1;
        return `译：${src}`;
      },
      blocked: () => false,
      fillDescriptions: async () => ({ done: [], rejection: null }),
    };

    queueMarketDescription({ description: "One", localizedDescription: null }, bridge);
    queueMarketDescription({ description: "Two", localizedDescription: null }, bridge);
    queueMarketDescription({ description: "One", localizedDescription: null }, bridge);
    queueMarketDescription({ description: "Already", localizedDescription: "已有" }, bridge);

    expect(lookups).toBe(2);
    await Promise.resolve();

    expect(cacheWrites).toBe(1);
    expect(marketTranslatedText("One")).toBe("译：One");
    expect(marketTranslatedText("Two")).toBe("译：Two");
  } finally {
    tracking = false;
    resetMarketTranslateForTest();
  }
});

test("queueMarketDescription inside a card effect does not re-run when another card updates cache", async () => {
  setLocale("zh-CN");
  resetMarketTranslateForTest();

  let effectRuns = 0;
  let active = true;
  const bridge: MarketTranslateBridge = {
    descriptionsEnabled: () => true,
    needsTranslation: () => false,
    lookup: () => null,
    blocked: () => false,
    fillDescriptions: async () => ({ done: [], rejection: null }),
  };

  try {
    effect(() => {
      if (!active) return;
      effectRuns += 1;
      queueMarketDescription({ description: "Card A", localizedDescription: null }, bridge);
    });
    expect(effectRuns).toBe(1);

    marketTranslationCache.set({ "Card B": "卡片 B" });
    await Promise.resolve();
    expect(effectRuns).toBe(1);

    translationPrefsChanged.publish();
    await Promise.resolve();
    expect(effectRuns).toBe(2);
  } finally {
    active = false;
    resetMarketTranslateForTest();
  }
});
