import { computed, onMounted, ref, shallowRef } from "vue";
import { t, type I18nKey } from "../i18n";
import { ipasteApi } from "../lib/ipasteApi";
import { useIpasteStore } from "../stores/ipasteStore";
import type { StorageCleanupTarget, StorageUsage } from "../types";

type Operation = StorageCleanupTarget | "refresh" | "retention" | "open";
type Confirmation = { count: number; days: number } | { count: number; history: StorageUsage["history"] };

function errorKey(error: unknown): I18nKey {
  switch (String(error)) {
    case "STORAGE_HISTORY_CHANGED": return "storage.changed";
    case "STORAGE_DISK_FULL": return "storage.diskFull";
    default: return "storage.failed";
  }
}

export function useStorageManagement() {
  const store = useIpasteStore();
  const usage = shallowRef<StorageUsage>();
  const operation = ref<Operation>();
  const confirmation = shallowRef<Confirmation>();
  const error = ref<I18nKey>();
  const notice = ref(false);
  const busy = computed(() => !!operation.value);
  const reclaimable = computed(() => {
    const u = usage.value;
    return u ? u.cache + u.orphanImages + u.databaseFree : 0;
  });
  const breakdown = computed(() => {
    const u = usage.value;
    if (!u) return [];
    return (["images", "database", "cache", "ocr"] as const)
      .filter(key => key !== "ocr" || u.ocr > 0)
      .map(key => ({ key, label: t(`storage.${key}`), bytes: u[key] }));
  });
  const total = computed(() => breakdown.value.reduce((sum, item) => sum + item.bytes, 0));

  async function run(action: Operation, execute?: () => Promise<void>) {
    if (busy.value) return;
    operation.value = action;
    error.value = undefined;
    notice.value = false;
    try {
      await execute?.();
      notice.value = action !== "refresh" && action !== "open" && action !== "retention";
    } catch (reason) {
      error.value = errorKey(reason);
    }
    // A cleanup can partially succeed before a locked file or a busy database stops it.
    if (action !== "open") {
      try {
        usage.value = await ipasteApi.getStorageUsage();
      } catch (reason) {
        usage.value = undefined;
        error.value = errorKey(reason);
      }
    }
    operation.value = undefined;
  }

  function refresh() { return run("refresh"); }
  function openDirectory() { return run("open", () => ipasteApi.openStorageDirectory()); }
  function clean(target: Exclude<StorageCleanupTarget, "history">) {
    return run(target, () => ipasteApi.cleanupStorage(target));
  }
  function requestChange(days?: number) {
    if (!usage.value || busy.value || days === store.retentionDays) return;
    if (days === undefined) {
      const { history } = usage.value;
      if (history.count) confirmation.value = { count: history.count, history };
      return;
    }
    const count = days < store.retentionDays ? usage.value.expiring[days] : 0;
    if (count) confirmation.value = { count, days };
    else return run("retention", () => store.updateRetentionDays(days, 0));
  }
  function confirm() {
    const pending = confirmation.value;
    confirmation.value = undefined;
    if (!pending) return;
    return "history" in pending
      ? run("history", () => ipasteApi.cleanupStorage("history", pending.history))
      : run("retention", () => store.updateRetentionDays(pending.days, pending.count));
  }

  onMounted(refresh);
  return {
    usage, breakdown, total, reclaimable, operation, busy, error, notice, confirmation,
    refresh, openDirectory, clean, requestChange, confirm,
  };
}
