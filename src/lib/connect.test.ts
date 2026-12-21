import { describe, expect, it, vi } from "vitest";
import {
  DEFAULT_CONNECT_REGION,
  findConnectRegion,
  getConnectRegion,
  onboardingApiBaseUrl,
  verifyAndSaveApiKey,
} from "./connect";

describe("Gladia Connect regions", () => {
  it("defaults to Europe", () => {
    expect(DEFAULT_CONNECT_REGION).toBe("eu");
    expect(getConnectRegion(DEFAULT_CONNECT_REGION).label).toBe("Europe");
  });

  it("maps each region to its API address and sign-up page", () => {
    expect(getConnectRegion("eu")).toMatchObject({
      apiBaseUrl: "https://eu.api.gladia.io",
      apiKeysUrl: "https://eu.app.gladia.io/api-keys",
    });
    expect(getConnectRegion("us")).toMatchObject({
      label: "United States",
      apiBaseUrl: "https://us.api.gladia.io",
      apiKeysUrl: "https://us.app.gladia.io/api-keys",
    });
  });

  it("recognises only the Connect addresses", () => {
    expect(findConnectRegion("https://eu.api.gladia.io")?.id).toBe("eu");
    expect(findConnectRegion("https://us.api.gladia.io")?.id).toBe("us");
    for (const other of [
      null,
      undefined,
      "https://api.gladia.io",
      "https://eu1.api.gladia.io",
      "http://localhost:8080",
    ]) {
      expect(findConnectRegion(other)).toBeUndefined();
    }
  });
});

describe("onboardingApiBaseUrl", () => {
  it("uses the chosen region's address", () => {
    expect(onboardingApiBaseUrl(null, "eu")).toBe("https://eu.api.gladia.io");
    expect(onboardingApiBaseUrl(null, "us")).toBe("https://us.api.gladia.io");
    expect(onboardingApiBaseUrl("https://eu.api.gladia.io", "us")).toBe(
      "https://us.api.gladia.io",
    );
  });

  it("keeps an address set in the developer settings", () => {
    expect(onboardingApiBaseUrl("http://localhost:8080", "us")).toBe(
      "http://localhost:8080",
    );
  });
});

describe("verifyAndSaveApiKey", () => {
  it("checks and saves the key against the chosen address", async () => {
    const call = vi.fn(async (command: string) =>
      command === "test_gladia_connection" ? true : undefined,
    );

    await expect(
      verifyAndSaveApiKey(
        "acme_live_sk_key",
        "https://us.api.gladia.io",
        call as never,
      ),
    ).resolves.toBe(true);
    expect(call.mock.calls).toEqual([
      [
        "test_gladia_connection",
        { apiKey: "acme_live_sk_key", apiBaseUrl: "https://us.api.gladia.io" },
      ],
      [
        "save_api_key",
        { apiKey: "acme_live_sk_key", apiBaseUrl: "https://us.api.gladia.io" },
      ],
    ]);
  });

  it("saves nothing when the key is rejected", async () => {
    const call = vi.fn(async () => false);

    await expect(
      verifyAndSaveApiKey("bad-key", "https://eu.api.gladia.io", call as never),
    ).resolves.toBe(false);
    expect(call).toHaveBeenCalledOnce();
  });

  it("leaves the configured address to the backend when none is given", async () => {
    const call = vi.fn(async () => true);

    await verifyAndSaveApiKey("classic-key", null, call as never);
    expect(call).toHaveBeenCalledWith("test_gladia_connection", {
      apiKey: "classic-key",
      apiBaseUrl: null,
    });
    expect(call).toHaveBeenCalledWith("save_api_key", {
      apiKey: "classic-key",
      apiBaseUrl: null,
    });
  });
});
