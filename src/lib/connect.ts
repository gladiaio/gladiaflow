import { invoke } from "@tauri-apps/api/core";

export type ConnectRegionId = "eu" | "us";

export interface ConnectRegion {
  id: ConnectRegionId;
  label: string;
  apiBaseUrl: string;
  /** API keys live under the workspace slug, unknown before sign-up. */
  signupUrl: string;
}

/** Gladia Connect regions: an account, its keys and history belong to one. */
export const CONNECT_REGIONS: readonly ConnectRegion[] = [
  {
    id: "eu",
    label: "Europe",
    apiBaseUrl: "https://eu.api.gladia.io",
    signupUrl: "https://eu.app.gladia.io/signup",
  },
  {
    id: "us",
    label: "United States",
    apiBaseUrl: "https://us.api.gladia.io",
    signupUrl: "https://us.app.gladia.io/signup",
  },
];

export const DEFAULT_CONNECT_REGION: ConnectRegionId = "eu";

export function getConnectRegion(id: ConnectRegionId): ConnectRegion {
  return CONNECT_REGIONS.find((region) => region.id === id)!;
}

/** The Connect region an API base URL belongs to, if it is a Connect one. */
export function findConnectRegion(
  apiBaseUrl: string | null | undefined,
): ConnectRegion | undefined {
  return CONNECT_REGIONS.find((region) => region.apiBaseUrl === apiBaseUrl);
}

/**
 * The address onboarding checks and saves the key against: an address set in
 * the developer settings stays, otherwise the chosen region's.
 */
export function onboardingApiBaseUrl(
  savedApiBaseUrl: string | null | undefined,
  regionId: ConnectRegionId,
): string {
  return savedApiBaseUrl && !findConnectRegion(savedApiBaseUrl)
    ? savedApiBaseUrl
    : getConnectRegion(regionId).apiBaseUrl;
}

/**
 * Check `apiKey` against `apiBaseUrl` (`null` = the configured address), then
 * save both. Resolves `false`, saving nothing, when the key is rejected.
 */
export async function verifyAndSaveApiKey(
  apiKey: string,
  apiBaseUrl: string | null,
  call: typeof invoke = invoke,
): Promise<boolean> {
  const connectionOk = await call<boolean>("test_gladia_connection", {
    apiKey,
    apiBaseUrl,
  });
  if (!connectionOk) return false;
  await call("save_api_key", { apiKey, apiBaseUrl });
  return true;
}
