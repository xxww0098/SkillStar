import { effect } from "nsh";
import { expect, test } from "nsh/test";
import { setLocale } from "../../services/locale";
import { translationPrefsChanged } from "../../shell/events";
import {
  cardTranslatedText,
  cardTranslationCache,
  ensureCardDescriptionTranslation,
  resetCardTranslateForTest,
  type TranslationFillBridge,
} from "./cardTranslate";
import { skills } from "./state";
import type { SkillRecord } from "./filters";

function makeSkill(name: string, description: string): SkillRecord {
  return {
    name,
    description,
    skillType: "hub",
    stars: 0,
    installed: true,
    updateAvailable: false,
    upstreamChange: null,
    lastUpdated: "",
    gitUrl: "",
    agentLinks: [],
  };
}

test("warm cache hits coalesce across a viewport batch into a single reactive commit", async () => {
  const prevSkills = skills();
  setLocale("zh-CN");
  resetCardTranslateForTest();
  let tracking = true;
  let cacheWrites = 0;
  let skillsWrites = 0;
  effect(() => {
    void cardTranslationCache();
    if (tracking) cacheWrites += 1;
  });
  effect(() => {
    void skills();
    if (tracking) skillsWrites += 1;
  });

  try {
    skills.set([
      makeSkill("alpha", "First english summary"),
      makeSkill("beta", "Second english summary"),
      makeSkill("gamma", "Third english summary"),
    ]);
    cacheWrites = 0;
    skillsWrites = 0;

    let lookups = 0;
    const bridge: TranslationFillBridge = {
      descriptionsEnabled: () => true,
      needsTranslation: () => true,
      lookup: (src) => {
        lookups += 1;
        return `译：${src}`;
      },
      blocked: () => false,
      fillDescriptions: async () => ({ done: [], rejection: null }),
    };

    ensureCardDescriptionTranslation("alpha", "First english summary", undefined, bridge);
    ensureCardDescriptionTranslation("beta", "Second english summary", undefined, bridge);
    ensureCardDescriptionTranslation("gamma", "Third english summary", undefined, bridge);
    // Duplicate card in same frame skips repeated FFI lookup.
    ensureCardDescriptionTranslation("alpha", "First english summary", undefined, bridge);
    // Empty or already-localized cards skip lookup cleanly.
    ensureCardDescriptionTranslation("delta", "   ", undefined, bridge);
    ensureCardDescriptionTranslation("epsilon", "Ignored", "已有译文", bridge);

    expect(lookups).toBe(3);
    // Flush the single microtask.
    await Promise.resolve();

    expect(cacheWrites).toBe(1);
    expect(skillsWrites).toBe(1);
    expect(cardTranslatedText("First english summary")).toBe("译：First english summary");
    expect(cardTranslatedText("Second english summary")).toBe("译：Second english summary");
    expect(cardTranslatedText("Third english summary")).toBe("译：Third english summary");
    expect(skills().map((s) => s.localizedDescription)).toEqual([
      "译：First english summary",
      "译：Second english summary",
      "译：Third english summary",
    ]);
  } finally {
    tracking = false;
    skills.set(prevSkills);
    resetCardTranslateForTest();
  }
});

test("translationPrefsChanged discards pending microtask warm hits from the previous epoch", async () => {
  const prevSkills = skills();
  setLocale("zh-CN");
  resetCardTranslateForTest();

  try {
    const bridge: TranslationFillBridge = {
      descriptionsEnabled: () => true,
      needsTranslation: () => true,
      lookup: () => "旧译文",
      blocked: () => false,
      fillDescriptions: async () => ({ done: [], rejection: null }),
    };

    ensureCardDescriptionTranslation("alpha", "Stale summary", undefined, bridge);
    translationPrefsChanged.publish();
    await Promise.resolve();

    expect(cardTranslatedText("Stale summary")).toBe(null);
  } finally {
    skills.set(prevSkills);
    resetCardTranslateForTest();
  }
});

test("card queueing effects do not fan-out when another card updates cardTranslationCache", async () => {
  const prevSkills = skills();
  setLocale("zh-CN");
  resetCardTranslateForTest();

  let effectRuns = 0;
  let active = true;
  const bridge: TranslationFillBridge = {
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
      ensureCardDescriptionTranslation("alpha", "First english summary", undefined, bridge);
    });
    expect(effectRuns).toBe(1);

    // Another card's translation arriving in cardTranslationCache must NOT
    // re-trigger this card's queueing effect.
    cardTranslationCache.set({ "Other skill description": "其他技能描述" });
    await Promise.resolve();
    expect(effectRuns).toBe(1);

    // Changing translation prefs DOES re-trigger via cacheGeneration.
    translationPrefsChanged.publish();
    await Promise.resolve();
    expect(effectRuns).toBe(2);
  } finally {
    active = false;
    skills.set(prevSkills);
    resetCardTranslateForTest();
  }
});
