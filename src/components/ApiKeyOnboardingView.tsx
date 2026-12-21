import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ApiBaseUrlSettings } from "../types";
import {
  CONNECT_REGIONS,
  DEFAULT_CONNECT_REGION,
  findConnectRegion,
  getConnectRegion,
  onboardingApiBaseUrl,
  type ConnectRegionId,
} from "../lib/connect";
import { ApiKeyField } from "./ApiKeyField";
import { ApiBaseUrlField } from "./ApiBaseUrlField";

export function ApiKeyOnboardingView({
  displayValue,
  isLocked,
  isTesting,
  onChangeKey,
  onSave,
  error,
  apiBaseUrlSettings,
  onSaveApiBaseUrl,
}: {
  displayValue: string;
  isLocked: boolean;
  isTesting: boolean;
  onChangeKey: (v: string) => void;
  /** Checks the key against `apiBaseUrl`, then saves both. */
  onSave: (apiBaseUrl: string) => void;
  error: string | null;
  apiBaseUrlSettings: ApiBaseUrlSettings | null;
  onSaveApiBaseUrl: (apiBaseUrl: string | null) => Promise<void>;
}) {
  const savedApiBaseUrl = apiBaseUrlSettings?.apiBaseUrl ?? null;
  const savedRegionId = findConnectRegion(savedApiBaseUrl)?.id;
  const [regionId, setRegionId] = useState<ConnectRegionId>(
    savedRegionId ?? DEFAULT_CONNECT_REGION,
  );
  useEffect(() => {
    if (savedRegionId) setRegionId(savedRegionId);
  }, [savedRegionId]);
  const usesCustomApi = savedApiBaseUrl !== null && !savedRegionId;

  return (
    <div className="setup-step setup-step-center">
      <h2 className="setup-title">Welcome to GladiaFlow</h2>
      <p className="setup-desc">Enter your Gladia API key to get started.</p>
      {!usesCustomApi && (
        <div
          className="region-choice"
          role="radiogroup"
          aria-label="Gladia region"
        >
          {CONNECT_REGIONS.map((region) => (
            <button
              key={region.id}
              type="button"
              role="radio"
              aria-checked={region.id === regionId}
              className="region-choice-option"
              disabled={isLocked || isTesting}
              onClick={() => setRegionId(region.id)}
            >
              {region.label}
            </button>
          ))}
        </div>
      )}
      <div className="setup-form">
        <ApiKeyField
          displayValue={displayValue}
          isLocked={isLocked}
          isTesting={isTesting}
          onChangeKey={onChangeKey}
          onSave={() => onSave(onboardingApiBaseUrl(savedApiBaseUrl, regionId))}
          error={error}
          secondaryAction={
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() =>
                void invoke("open_external_url", {
                  url: getConnectRegion(regionId).apiKeysUrl,
                })
              }
            >
              Get your API key ↗
            </button>
          }
        />
      </div>
      {apiBaseUrlSettings && (
        <details
          className="home-api-spoiler onboarding-developer-spoiler"
          open={usesCustomApi ? true : undefined}
        >
          <summary>Developer settings</summary>
          <ApiBaseUrlField
            apiBaseUrlSettings={apiBaseUrlSettings}
            onSaveApiBaseUrl={onSaveApiBaseUrl}
          />
        </details>
      )}
    </div>
  );
}
