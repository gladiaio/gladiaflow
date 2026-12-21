import type { CustomVocabEntry } from "../types";
import {
  DEFAULT_VOCAB_INTENSITY,
  clampVocabIntensity,
} from "./customVocabulary";

export const RECOMMENDED_INTENSITY_MIN = 0.4;
export const RECOMMENDED_INTENSITY_MAX = 0.6;
export const INTENSITY_SLIDER_STEP = 0.05;

export type IntensityGuidance = {
  label: "Low" | "Recommended" | "High";
  tone: "neutral" | "recommended" | "warning";
  message: string;
};

export function getIntensityGuidance(intensity: number): IntensityGuidance {
  if (intensity > RECOMMENDED_INTENSITY_MAX) {
    return {
      label: "High",
      tone: "warning",
      message: "Higher values can cause unrelated words to be replaced.",
    };
  }
  if (intensity >= RECOMMENDED_INTENSITY_MIN) {
    return {
      label: "Recommended",
      tone: "recommended",
      message: "Gladia recommends values between 0.4 and 0.6.",
    };
  }
  return {
    label: "Low",
    tone: "neutral",
    message: "Lower values apply a gentler vocabulary boost.",
  };
}

export function validateVocabularyTerm(
  entries: CustomVocabEntry[],
  value: string,
  editingIndex: number | null,
): string | null {
  const normalized = value.trim().toLowerCase();
  if (!normalized) return "Enter a term.";
  const duplicate = entries.some(
    (entry, index) =>
      index !== editingIndex && entry.value.trim().toLowerCase() === normalized,
  );
  return duplicate ? "This term is already in your vocabulary." : null;
}

export function normalizePronunciationCandidate(
  pronunciations: string[],
  value: string,
): string | null {
  const trimmed = value.trim();
  if (!trimmed) return null;
  const duplicate = pronunciations.some(
    (pronunciation) => pronunciation.toLowerCase() === trimmed.toLowerCase(),
  );
  return duplicate ? null : trimmed;
}

function entryIntensity(entry: CustomVocabEntry): number {
  return clampVocabIntensity(entry.intensity ?? DEFAULT_VOCAB_INTENSITY);
}

function snapToSliderStep(value: number): number {
  const snapped =
    Math.round(value / INTENSITY_SLIDER_STEP) * INTENSITY_SLIDER_STEP;
  return Number(snapped.toFixed(2));
}

/** The intensity every term shares, or null when terms differ (or none exist). */
export function getSharedIntensity(entries: CustomVocabEntry[]): number | null {
  if (entries.length === 0) return null;
  const first = entryIntensity(entries[0]);
  return entries.every((entry) => entryIntensity(entry) === first)
    ? first
    : null;
}

/** Position of the all-terms slider: the shared value, else the snapped average. */
export function getGlobalIntensitySliderValue(
  entries: CustomVocabEntry[],
): number {
  if (entries.length === 0) return DEFAULT_VOCAB_INTENSITY;
  const shared = getSharedIntensity(entries);
  if (shared !== null) return shared;
  const total = entries.reduce((sum, entry) => sum + entryIntensity(entry), 0);
  return snapToSliderStep(total / entries.length);
}

export function applyIntensityToAll(
  entries: CustomVocabEntry[],
  intensity: number,
): CustomVocabEntry[] {
  const clamped = clampVocabIntensity(intensity);
  return entries.map((entry) => ({ ...entry, intensity: clamped }));
}

export function clampPage(page: number, itemCount: number, pageSize: number) {
  const totalPages = Math.max(1, Math.ceil(itemCount / pageSize));
  return Math.min(Math.max(1, page), totalPages);
}
