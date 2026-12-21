import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { ApiKeyOnboardingView } from "./ApiKeyOnboardingView";

const render = (apiBaseUrl: string | null) =>
  renderToStaticMarkup(
    <ApiKeyOnboardingView
      displayValue=""
      isLocked={false}
      isTesting={false}
      onChangeKey={vi.fn()}
      onSave={vi.fn()}
      error={null}
      apiBaseUrlSettings={{
        apiBaseUrl,
        effectiveApiBaseUrl: apiBaseUrl ?? "https://api.gladia.io",
        defaultApiBaseUrl: "https://api.gladia.io",
      }}
      onSaveApiBaseUrl={vi.fn()}
    />,
  );

const checkedRegion = (html: string) =>
  html.match(/role="radio" aria-checked="true"[^>]*>([^<]+)</)?.[1];

describe("ApiKeyOnboardingView", () => {
  it("offers Europe and United States, with Europe selected by default", () => {
    const html = render(null);

    expect(html).toContain('role="radiogroup"');
    expect(html).toContain(">United States<");
    expect(checkedRegion(html)).toBe("Europe");
    expect(html).not.toMatch(/<details[^>]* open/);
  });

  it("preselects the region of a saved Connect address", () => {
    expect(checkedRegion(render("https://us.api.gladia.io"))).toBe(
      "United States",
    );
  });

  it("hides the region choice when the developer settings set an address", () => {
    const html = render("http://localhost:8080");

    expect(html).not.toContain('role="radiogroup"');
    expect(html).toMatch(/<details[^>]* open/);
  });
});
