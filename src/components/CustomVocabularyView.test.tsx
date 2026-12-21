import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { AppSettings, CustomVocabEntry } from "../types";
import { CustomVocabularyView } from "./CustomVocabularyView";

const settingsWith = (customVocabulary: CustomVocabEntry[]): AppSettings => ({
  apiKey: "",
  languages: ["en"],
  activationMode: "push-to-talk",
  audioDevice: "",
  audioDeviceSelection: { mode: "automatic" },
  hotkey: "Fn",
  codeSwitching: false,
  copyToClipboard: false,
  liveTyping: false,
  endpointing: 0.1,
  customVocabulary,
});

const render = (customVocabulary: CustomVocabEntry[]) =>
  renderToStaticMarkup(
    <CustomVocabularyView
      settings={settingsWith(customVocabulary)}
      setSettings={vi.fn()}
    />,
  );

describe("CustomVocabularyView global intensity", () => {
  it("hides the all-terms slider when the vocabulary is empty", () => {
    expect(render([])).not.toContain("Intensity for all terms");
  });

  it("shows the shared value when every term matches", () => {
    const html = render([
      { value: "GladiaFlow", intensity: 0.5 },
      { value: "Solaria", intensity: 0.5 },
    ]);
    expect(html).toContain("Intensity for all terms");
    expect(html).toContain("0.50 · Recommended");
  });

  it("shows Mixed when terms differ", () => {
    const html = render([
      { value: "GladiaFlow", intensity: 0.4 },
      { value: "Solaria", intensity: 0.8 },
    ]);
    expect(html).toContain("Mixed");
    expect(html).toContain('value="0.6"');
  });
});
