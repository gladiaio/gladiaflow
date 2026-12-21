import { describe, expect, it } from "vitest";
import type { CustomVocabEntry } from "../types";
import {
  applyIntensityToAll,
  clampPage,
  getGlobalIntensitySliderValue,
  getIntensityGuidance,
  getSharedIntensity,
  normalizePronunciationCandidate,
  validateVocabularyTerm,
} from "./vocabularyEditor";

const entries: CustomVocabEntry[] = [
  { value: "GladiaFlow", intensity: 0.4 },
  { value: "WebSocket", intensity: 0.5 },
];

describe("validateVocabularyTerm", () => {
  it("requires a non-empty term", () => {
    expect(validateVocabularyTerm(entries, "  ", null)).toBe("Enter a term.");
  });

  it("rejects case-insensitive duplicates", () => {
    expect(validateVocabularyTerm(entries, " gladiaflow ", null)).toBe(
      "This term is already in your vocabulary.",
    );
  });

  it("allows the currently edited term", () => {
    expect(validateVocabularyTerm(entries, "gladiaflow", 0)).toBeNull();
  });
});

describe("normalizePronunciationCandidate", () => {
  it("trims a unique pronunciation", () => {
    expect(
      normalizePronunciationCandidate(["gladioflow"], " gladiaflaw "),
    ).toBe("gladiaflaw");
  });

  it("rejects empty and case-insensitive duplicate pronunciations", () => {
    expect(
      normalizePronunciationCandidate(["Gladioflow"], "gladioflow"),
    ).toBeNull();
    expect(normalizePronunciationCandidate([], "  ")).toBeNull();
  });
});

describe("getIntensityGuidance", () => {
  it("marks the inclusive 0.4–0.6 band as recommended", () => {
    expect(getIntensityGuidance(0.4).tone).toBe("recommended");
    expect(getIntensityGuidance(0.6).tone).toBe("recommended");
  });

  it("warns above 0.6 without changing the value", () => {
    expect(getIntensityGuidance(0.65)).toMatchObject({
      label: "High",
      tone: "warning",
    });
  });
});

describe("clampPage", () => {
  it("clamps after removing the final page", () => {
    expect(clampPage(3, 8, 4)).toBe(2);
    expect(clampPage(2, 0, 4)).toBe(1);
  });
});

describe("global intensity", () => {
  it("reports the shared intensity only when every term matches", () => {
    expect(
      getSharedIntensity([
        { value: "a", intensity: 0.4 },
        { value: "b", intensity: 0.4 },
      ]),
    ).toBe(0.4);
    expect(getSharedIntensity(entries)).toBeNull();
    expect(getSharedIntensity([])).toBeNull();
  });

  it("treats a missing intensity as the default", () => {
    expect(
      getSharedIntensity([{ value: "a" }, { value: "b", intensity: 0.5 }]),
    ).toBe(0.5);
  });

  it("positions the slider on the shared value, else the snapped average", () => {
    expect(
      getGlobalIntensitySliderValue([{ value: "a", intensity: 0.7 }]),
    ).toBe(0.7);
    expect(getGlobalIntensitySliderValue(entries)).toBe(0.45);
    expect(
      getGlobalIntensitySliderValue([
        { value: "a", intensity: 0.4 },
        { value: "b", intensity: 0.5 },
        { value: "c", intensity: 0.5 },
      ]),
    ).toBe(0.45);
    expect(getGlobalIntensitySliderValue([])).toBe(0.5);
  });

  it("sets every term to the clamped intensity and keeps other fields", () => {
    const source: CustomVocabEntry[] = [
      { value: "GladiaFlow", intensity: 0.4, pronunciations: ["gladioflow"] },
      { value: "Solaria", language: "en" },
    ];
    expect(applyIntensityToAll(source, 0.8)).toEqual([
      { value: "GladiaFlow", intensity: 0.8, pronunciations: ["gladioflow"] },
      { value: "Solaria", intensity: 0.8, language: "en" },
    ]);
    expect(applyIntensityToAll(source, 3).every((e) => e.intensity === 1)).toBe(
      true,
    );
    expect(source[1].intensity).toBeUndefined();
  });
});
