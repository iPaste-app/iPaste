import { invoke } from "@tauri-apps/api/core";
import { computed, ref, shallowRef, watch } from "vue";
import type { Rect } from "../geometry";
import { loadRecordingSettings, outputSize, type Format, type RecordingMode, type RecordingPlan } from "./options";

type Check = "checking" | "slow" | "ready" | "unavailable" | "oversize" | "area";

export function useRecordingPlan(mode: RecordingMode, area: Rect) {
  const settings = shallowRef(loadRecordingSettings());
  const encoding = computed(() => settings.value[mode]);
  const check = ref<Check>("checking");
  const useAvi = ref(false);
  const retry = ref(0);
  const format = computed<Format>(() => mode === "gif" ? "gif" : useAvi.value ? "avi" : "mp4");
  const plan = computed<RecordingPlan>(() => ({ ...encoding.value, effects: settings.value.effects, format: format.value }));
  const size = computed(() => outputSize(area, encoding.value.edge, format.value));
  const ready = computed(() => check.value === "ready" || ((check.value === "unavailable" || check.value === "slow") && useAvi.value));
  const verified = new Set<string>();
  let previous = Promise.resolve();

  // Ignore changes to colors, pointer style, countdown etc. A rapid sequence
  // of encoding edits probes only the last combination, never concurrently.
  const fingerprint = computed(() => {
    const { fps, quality, edge } = encoding.value;
    const { width, height } = outputSize(area, edge, "mp4");
    return `${width}x${height}:${fps}:${quality}`;
  });
  watch([fingerprint, retry] as const, ([key], _, invalidate) => {
    useAvi.value = false;
    const { width, height } = outputSize(area, encoding.value.edge, mode === "gif" ? "gif" : "avi");
    if (width * height > 34 * 1024 * 1024) {
      check.value = "oversize";
      return;
    }
    if (mode === "gif" || verified.has(key)) {
      check.value = "ready";
      return;
    }
    if (width < 2 || height < 2) {
      check.value = "unavailable";
      return;
    }
    check.value = "checking";
    let current = true;
    // A stalled media driver should not trap the user in the setup dialog.
    const slow = setTimeout(() => { if (current && check.value === "checking") check.value = "slow"; }, 4000);
    const timer = setTimeout(() => {
      previous = previous.then(async () => {
        if (!current) return;
        try {
          // A queued probe is still for MP4 even if the user has since opted
          // into AVI while waiting for a slow driver.
          await invoke("live_probe", { area, recording: { ...plan.value, format: "mp4" } });
          verified.add(key);
          if (current && !useAvi.value) check.value = "ready";
        } catch (cause) {
          if (current) check.value = String(cause) === "area" ? "area" : "unavailable";
        } finally { clearTimeout(slow); }
      });
    }, 180);
    invalidate(() => { current = false; clearTimeout(timer); clearTimeout(slow); });
  }, { immediate: true, flush: "sync" });

  return { settings, plan, size, ready, check, useAvi, recheck: () => retry.value++ };
}
