import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { ApiBaseUrlField } from "./ApiBaseUrlField";

const render = (apiBaseUrl: string | null) =>
  renderToStaticMarkup(
    <ApiBaseUrlField
      apiBaseUrlSettings={{
        apiBaseUrl,
        effectiveApiBaseUrl: apiBaseUrl ?? "https://api.gladia.io",
        defaultApiBaseUrl: "https://api.gladia.io",
      }}
      onSaveApiBaseUrl={vi.fn()}
    />,
  );

describe("ApiBaseUrlField", () => {
  it("names a Gladia Connect address by its region, not as custom", () => {
    const europe = render("https://eu.api.gladia.io");
    expect(europe).toContain("Gladia Connect, Europe");
    expect(europe).not.toContain("Custom endpoint");

    expect(render("https://us.api.gladia.io")).toContain(
      "Gladia Connect, United States",
    );
  });

  it("never offers Reset to Classic for a Connect address", () => {
    for (const connect of [
      "https://eu.api.gladia.io",
      "https://us.api.gladia.io",
    ]) {
      const html = render(connect);
      expect(html).not.toContain(">Reset<");
      expect(html).toContain(">Save<");
    }

    expect(render("http://localhost:8080")).toContain(">Reset<");
  });

  it("keeps the wording for a custom address and for the default", () => {
    expect(render("http://localhost:8080")).toContain("Custom endpoint in use");
    expect(render(null)).toContain("Leave empty for production");
  });
});
