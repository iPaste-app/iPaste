import { invoke } from "@tauri-apps/api/core";
import type { I18nKey } from "../i18n";
import type { AppSettings, CloudCategories, CloudSettings, CloudTestResult } from "../types";

export function disconnectedCloudSettings(): CloudSettings {
  return {
    enabled: false,
    apiAddress: "",
    hasApiKey: false,
    workspaceId: null,
    lastSyncedAt: null,
    pendingCount: 0,
    status: "disconnected",
    error: null,
  };
}

export function normalizeApiAddress(value: string) {
  return value.trim().replace(/\/+$/, "");
}

// Never display raw IPC errors (which may contain connection details).
export function cloudErrorKey(error: unknown): I18nKey {
  const code = error instanceof Error ? error.message : error;
  switch (code) {
    case "WORKSPACE_MISMATCH":
    case "CONFIRM_MERGE": return "settings.cloud.error.workspace";
    case "INSECURE_ADDRESS":
    case "INVALID_ADDRESS": return "settings.cloud.error.address";
    case "AUTH_FAILED":
    case "INVALID_KEY":
    case "UNAUTHORIZED": return "settings.cloud.error.key";
    case "KEYRING_UNAVAILABLE":
    case "KEY_NOT_FOUND":
    case "CREDENTIALS": return "settings.cloud.error.credentials";
    case "TIMEOUT":
    case "NETWORK": return "settings.cloud.error.network";
    case "PROTOCOL":
    case "INVALID_RESPONSE": return "settings.cloud.error.protocol";
    case "PAYLOAD_TOO_LARGE":
    case "RESPONSE_TOO_LARGE": return "settings.cloud.error.size";
    case "SERVER_ERROR":
    case "RATE_LIMITED": return "settings.cloud.error.busy";
    default: return "settings.cloud.error.failed";
  }
}

// Only the native client owns stored credentials, transport and sync scheduling.
export const cloudApi = {
  testCloudSettings(apiAddress: string, apiKey: string) {
    return invoke<CloudTestResult>("test_cloud_settings", { apiAddress, apiKey });
  },
  updateCloudSettings(apiAddress: string, apiKey: string, workspaceId: string) {
    return invoke<AppSettings>("update_cloud_settings", { apiAddress, apiKey, workspaceId, confirmMerge: true });
  },
  setCloudSyncEnabled(enabled: boolean) {
    return invoke<AppSettings>("set_cloud_sync_enabled", { enabled });
  },
  disconnectCloudSync() {
    return invoke<AppSettings>("disconnect_cloud_sync");
  },
  syncCloudNow() {
    return invoke<CloudSettings>("sync_cloud_now");
  },
  syncCloudInBackground() {
    return invoke<void>("sync_cloud_in_background");
  },
  getCloudCategories() {
    return invoke<CloudCategories>("get_cloud_categories");
  },
};
