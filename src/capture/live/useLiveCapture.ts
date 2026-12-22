import { invoke } from "@tauri-apps/api/core";
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import type { LiveMode } from "../frame";
import type { Rect } from "../geometry";
import type { RecordingPlan } from "../recording/options";

export interface LiveOptions {
  mode: LiveMode;
  area: Rect;
  recording?: RecordingPlan;
  countdown?: number;
}

export interface Status {
  elapsed: number;
  /** MP4 frames accepted over the recent recording timeline, excluding pauses. */
  fps?: number;
  frameMs?: { capture: number; compose: number; encode: number };
  height: number;
  viewportTop: number;
  paused: boolean;
  finished: boolean;
  limited: boolean;
  canUndo: boolean;
  missed: boolean;
  preview: string | null;
}

type Step = "sample" | "pause" | "resume" | "undo" | "stop";
export type Control = Exclude<Step, "sample"> | "copy" | "save" | "cancel" | "retry";
export type InkTool = "off" | "pen" | "arrow" | "rectangle";

export function duration(ms: number) {
  const seconds = Math.floor(ms / 1000);
  const parts = [Math.floor(seconds / 60) % 60, seconds % 60];
  if (seconds >= 3600) parts.unshift(Math.floor(seconds / 3600));
  return parts.map(value => String(value).padStart(2, "0")).join(":");
}

export function useLiveCapture(
  options: LiveOptions,
  decode: (bytes: ArrayBuffer) => Promise<HTMLCanvasElement>,
  finish: (canvas?: HTMLCanvasElement) => void,
  copy: (png: Blob) => Promise<void>,
  hints?: Record<"scroll" | "paused" | "missed" | "limit", string>,
) {
  const status = shallowRef<Status>();
  const preview = ref("");
  const busy = ref(false);
  const copied = ref(false);
  const error = ref("");
  const session = ref<number>();
  const remaining = ref(0);
  const ink = ref<InkTool>("off");
  const switching = ref(false);
  const inkFailed = ref(false);
  // Only scroll sampling is pull-driven. The recorder has its own native
  // frame clock; polling here just keeps its lease alive and updates the HUD.
  const interval = options.mode === "scroll" ? 32 : 180;
  const canRetry = computed(() => !!error.value && error.value !== "encoder" && session.value !== undefined && !status.value);
  let disposed = false;
  let timer: ReturnType<typeof setTimeout>;
  let pending = Promise.resolve();

  async function release() {
    clearTimeout(timer);
    remaining.value = 0;
    if (session.value === undefined) return;
    const id = session.value;
    session.value = undefined;
    await invoke("live_cancel", { id }).catch(() => undefined);
  }

  async function step(action: Step) {
    const id = session.value;
    const next = await invoke<Status>("live_step", { id, action });
    if (disposed || id !== session.value) return;
    status.value = next;
    if (next.paused || next.finished) ink.value = "off";
    if (next.preview) preview.value = next.preview;
  }

  async function toggleInk(tool: InkTool) {
    const id = session.value;
    if (busy.value || switching.value || id === undefined || !status.value || status.value.paused || status.value.finished) return;
    const next = ink.value === tool ? "off" : tool;
    switching.value = true;
    inkFailed.value = false;
    try {
      await invoke("live_ink", { id, tool: next });
      if (!disposed && !status.value.paused && !status.value.finished) ink.value = next;
    } catch {
      inkFailed.value = true;
    } finally {
      switching.value = false;
    }
  }

  function schedule(delay: number) {
    if (disposed || busy.value || session.value === undefined || status.value?.paused || status.value?.finished) return;
    timer = setTimeout(() => { pending = sample(); }, Math.max(0, delay));
  }

  async function sample() {
    const start = performance.now();
    try {
      await step("sample");
      schedule(interval - (performance.now() - start));
    } catch (cause) {
      // A lost display or obstruction must not silently stretch the recording.
      if (disposed || session.value === undefined) return;
      if (status.value && String(cause) !== "encoder") await step("pause").catch(() => undefined);
      error.value = String(cause);
    }
  }

  function countdown(seconds: number) {
    if (busy.value || disposed) return;
    remaining.value = seconds;
    if (seconds > 0) timer = setTimeout(() => countdown(seconds - 1), 1000);
    else pending = sample();
  }

  async function start() {
    try {
      const { mode, area, recording } = options;
      session.value = await invoke<number>("live_start", { mode, area, ...(recording && { recording }), ...(hints && { hints }) });
      if (disposed) return release();
      // Allow the compositor to retire the full-screen editor first.
      if (mode !== "scroll" && options.countdown) countdown(options.countdown);
      else schedule(mode === "scroll" ? 48 : 140);
    } catch (cause) {
      error.value = String(cause);
    }
  }

  async function close(canvas?: HTMLCanvasElement) {
    await release();
    if (!disposed) finish(canvas);
    else if (canvas) canvas.width = 0;
  }

  async function exportScroll(id: number, action: "copy" | "save" | "stop") {
    // Freeze only after the final viewport has been sampled. The PNG and
    // preview stay owned by this session until the handoff actually succeeds.
    const resume = !status.value?.paused;
    await step("stop");
    if (disposed) return;
    const bytes = await invoke<ArrayBuffer>("live_image", { id });
    if (disposed) return;
    if (action === "copy") {
      await copy(new Blob([bytes], { type: "image/png" }));
      copied.value = true;
      return close();
    }
    if (action === "save") {
      if (await invoke<boolean>("save_capture_png", bytes)) return close();
      if (!disposed) await step(resume && !status.value?.limited ? "resume" : "pause");
      return;
    }
    const image = await decode(bytes);
    if (disposed) { image.width = 0; return; }
    try { await invoke("restore_capture"); }
    catch (cause) { image.width = 0; throw cause; }
    await close(image);
  }

  async function control(action: Control) {
    if (busy.value || disposed) return;
    busy.value = true;
    inkFailed.value = false;
    clearTimeout(timer);
    try {
      // Native cancellation also interrupts an outstanding heartbeat. Waiting
      // for it first would leave Cancel at the mercy of a stalled video driver.
      if (action === "cancel" && options.mode !== "scroll" && session.value !== undefined) return await close();
      // Never race pause, undo, finalization or cleanup against an in-flight frame.
      await pending;
      if (disposed) return;
      if (action === "cancel") return await close();
      const id = session.value;
      if (id === undefined) return;
      if (action === "retry") {
        // The first read can fail before we have a status to resume from.
        // Reuse the existing native session and the bar's new position.
        if (!canRetry.value) return;
        error.value = "";
        return await step("sample");
      }
      if (!status.value) return;
      error.value = "";
      if (options.mode === "scroll" && (action === "stop" || action === "copy" || action === "save")) {
        return await exportScroll(id, action);
      }
      if (action === "copy") return;
      if (action !== "save") await step(action);
      if (disposed) return;
      if (action === "save" || action === "stop") {
        // Dismissing the native dialog leaves the finished file available to retry.
        if (await invoke<boolean>("live_save", { id })) await close();
      }
    } catch (cause) {
      // A failed export still owns its image and controls. Restore the paused
      // state (including Esc) without starting the reader a second time.
      if (options.mode === "scroll" && !disposed && session.value !== undefined &&
          (action === "copy" || action === "save" || action === "stop")) {
        await step("pause").catch(() => undefined);
      }
      const reason = String(cause);
      if (action === "copy") error.value = "copy";
      else if (action === "save" || status.value?.finished) error.value = reason === "extension" ? reason : "save";
      else error.value = reason;
    } finally {
      busy.value = false;
      if (!error.value && session.value !== undefined && (action === "resume" || action === "save")) schedule(0);
      if (action === "retry" && status.value && !error.value) schedule(interval);
    }
  }

  onMounted(() => { pending = start(); });
  onBeforeUnmount(() => {
    disposed = true;
    void release();
  });
  return { status, preview, busy, copied, error, remaining, canRetry, control, ink, switching, inkFailed, toggleInk };
}
