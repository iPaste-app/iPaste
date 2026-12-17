import { computed, ref, watch } from "vue";
import { currentLocale, type I18nKey } from "../i18n";
import { cloudErrorKey, normalizeApiAddress } from "../lib/cloudApi";
import { useIpasteStore } from "../stores/ipasteStore";
import type { CloudTestResult } from "../types";

type Confirmation = "disable" | "disconnect";
type Operation = "test" | "save" | "toggle" | "disconnect";

export function useCloudSettings() {
  const store = useIpasteStore();
  const cloud = computed(() => store.cloud);
  const editing = ref(false);
  const showForm = computed(() => cloud.value.enabled && (!cloud.value.hasApiKey || editing.value));
  const confirmation = ref<Confirmation | null>(null);
  const syncing = ref(false);
  const apiAddress = ref(cloud.value.apiAddress);
  const apiKey = ref("");
  const tested = ref<CloudTestResult | null>(null);
  const consent = ref(false);
  const operation = ref<Operation | null>(null);
  const failure = ref<I18nKey | null>(null);
  const address = computed(() => normalizeApiAddress(apiAddress.value));
  const sameAddress = computed(() => !!address.value && address.value === normalizeApiAddress(cloud.value.apiAddress));
  const canReuseKey = computed(() => sameAddress.value && cloud.value.hasApiKey);
  const canTest = computed(() => showForm.value && !!address.value && (!!apiKey.value.trim() || canReuseKey.value));
  const needsMerge = computed(() => !cloud.value.hasApiKey || !sameAddress.value
    || tested.value?.workspaceId !== cloud.value.workspaceId);
  const canSave = computed(() => canTest.value && !!tested.value && (!needsMerge.value || consent.value));
  const status = computed(() => syncing.value ? "syncing" : cloud.value.status);
  const retry = computed(() => status.value === "error" || status.value === "retrying");
  const error = computed(() => {
    if (failure.value) return failure.value;
    if (confirmation.value || showForm.value || !cloud.value.enabled) return null;
    return cloud.value.error ? cloudErrorKey(cloud.value.error) : null;
  });
  const confirmationPrompt = computed<I18nKey>(() => {
    if (confirmation.value === "disconnect") return "settings.cloud.disconnectPrompt";
    return cloud.value.hasApiKey ? "settings.cloud.disablePrompt" : "settings.cloud.disableSetupPrompt";
  });
  const lastSuccess = computed(() => {
    const time = Date.parse(cloud.value.lastSyncedAt ?? "");
    return Number.isFinite(time)
      ? new Intl.DateTimeFormat(currentLocale.value, { dateStyle: "medium", timeStyle: "short" }).format(time)
      : null;
  });

  let revision = 0;
  function invalidateTest() {
    revision++;
    tested.value = null;
    consent.value = false;
    failure.value = null;
  }

  function reset() {
    editing.value = false;
    confirmation.value = null;
    apiAddress.value = cloud.value.apiAddress;
    apiKey.value = "";
    invalidateTest();
  }

  // Authorize exactly the tested credentials. Status-only events must not reset an edit.
  watch([apiAddress, apiKey], invalidateTest, { flush: "sync" });
  watch([
    () => cloud.value.enabled,
    () => cloud.value.apiAddress,
    () => cloud.value.workspaceId,
    () => cloud.value.hasApiKey,
  ], reset);
  watch(cloud, () => { if (!editing.value) failure.value = null; });

  async function run(action: Operation, task: () => Promise<void>) {
    if (operation.value) return;
    failure.value = null;
    operation.value = action;
    try {
      await task();
    } catch (cause) {
      if (action === "save") invalidateTest();
      failure.value = cloudErrorKey(cause);
    } finally {
      operation.value = null;
    }
  }

  function test() {
    if (!canTest.value) return;
    return run("test", async () => {
      invalidateTest();
      const request = revision;
      const result = await store.testCloudSettings(address.value, apiKey.value.trim());
      if (request === revision) tested.value = result;
    });
  }

  function save() {
    const result = tested.value;
    if (!canSave.value || !result) return;
    return run("save", async () => {
      await store.saveCloudSettings(address.value, apiKey.value.trim(), result.workspaceId);
      reset();
    });
  }

  function toggle() {
    failure.value = null;
    if (cloud.value.enabled) {
      confirmation.value = "disable";
      return;
    }
    return run("toggle", () => store.setCloudSyncEnabled(true));
  }

  function confirm() {
    if (!confirmation.value) return;
    const remove = confirmation.value === "disconnect";
    return run(remove ? "disconnect" : "toggle", async () => {
      if (remove) await store.disconnectCloudSync();
      else await store.setCloudSyncEnabled(false);
      reset();
    });
  }

  // The global switch stays available during a manual transfer.
  async function sync() {
    if (syncing.value || operation.value || !cloud.value.enabled) return;
    syncing.value = true;
    failure.value = null;
    try {
      await store.syncCloudNow();
    } catch (cause) {
      if (cloud.value.enabled && cause !== "CANCELLED") failure.value = cloudErrorKey(cause);
    } finally {
      syncing.value = false;
    }
  }

  return {
    cloud, editing, showForm, confirmation, confirmationPrompt, apiAddress, apiKey, tested, consent,
    operation, canReuseKey, canTest, needsMerge, canSave, status, retry, error, lastSuccess,
    reset, test, save, toggle, confirm, sync,
  };
}
