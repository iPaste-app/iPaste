import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AnnotationChange, AnnotationLayerApi, AnnotationTool } from "./annotations/types";
import { formatColor, type ColorFormat } from "./color";
import { context, loadFrame, type CaptureRequest, type EditorAction, type DialogMode, type FinishCapture, type LoadedFrame } from "./frame";
import { full, type Point, type Rect } from "./geometry";
import type { LiveOptions } from "./live/useLiveCapture";
import type { RecordingMode, RecordingPlan } from "./recording/options";
import { deliver } from "./outputs/actions";
import { pinSelection } from "./pins/transfer";
import { guardPreview } from "./preview";
import { tr } from "./text";
import { useSelection } from "./useSelection";

export function useCapture(request: CaptureRequest, finish: FinishCapture, prepared?: LoadedFrame) {
  const setupStarted = performance.now();
  const win = getCurrentWindow();
  const busy = ref(false);
  const error = ref("");
  const tool = ref<AnnotationTool>("none");
  const layer = shallowRef<AnnotationLayerApi | null>(null);
  const history = shallowRef<AnnotationChange>({ undo: false, redo: false, hasSelection: false });
  const dialog = shallowRef<{ mode: DialogMode; image: HTMLCanvasElement }>();
  const live = shallowRef<LiveOptions>();
  const setup = shallowRef<{ mode: RecordingMode; area: Rect }>();
  const sizeOpen = ref(false);
  const format = ref<ColorFormat>("HEX");
  const selection = useSelection(pick, report);
  const { source, rect, frame, mode, edited, regions, absolute, clearSelection, remember } = selection;
  const cursor = computed(() => !!frame.value?.includeCursor);
  // Don't start a second WebView on the shortcut path. Once a selection is
  // confirmed we can prepare a blank pin in parallel with the user's edits.
  if (request.info.frameId != null) {
    watch(selection.selected, selected => {
      if (selected) void invoke("prepare_capture_pin").catch(() => {});
    }, { once: true, flush: "post" });
  }
  let errorTimer: number | undefined;
  let stopPreview: (() => void) | undefined;
  let closing = false;

  function close(state?: "parked") {
    closing = true;
    stopPreview?.();
    return finish(state);
  }

  function report(cause: unknown) {
    error.value = cause instanceof Error ? cause.message : String(cause);
    clearTimeout(errorTimer);
    if (source.value) errorTimer = window.setTimeout(() => { error.value = ""; }, 4200);
  }
  async function run(task: () => Promise<void>) {
    if (busy.value) return;
    busy.value = true;
    error.value = "";
    try { await task(); } catch (cause) { report(cause); }
    finally { busy.value = false; }
  }

  async function complete(state?: "parked") {
    remember();
    await close(state);
  }
  async function reveal() {
    await nextTick();
    await win.show();
    await win.setFocus();
  }
  function retake(delay: number, cursor = false) {
    return run(async () => {
      try {
        selection.load(await loadFrame(request, { delay, cursor }));
        tool.value = "none";
      } finally { await reveal(); }
    });
  }
  // Only a focused, drawable editor can request desktop-wide input on Windows.
  onMounted(async () => {
    try {
      const loaded = prepared ?? await loadFrame(request);
      selection.load(loaded);
      await nextTick();
      const { shared, transferMs, canvasMs, written } = loaded;
      // The editor is already imported. This gap now measures scheduling only.
      const mounting = Math.max(setupStarted, written);
      const timing = {
        shared, transferMs, canvasMs,
        waitMs: Math.round(mounting - written), mountMs: Math.round(performance.now() - mounting),
      };
      const { ticket } = request;
      const shown = await invoke<boolean>("present_capture", {
        ticket, ...(loaded.info.frameId == null ? {} : { timing }),
        ...(shared ? { sharedFrameId: loaded.info.frameId } : {}),
      });
      if (shown === false) return close(); // Esc while the native window was still hidden.
      if (!closing && loaded.info.frameId != null && source.value === loaded.source) {
        stopPreview = guardPreview(ticket, loaded.source, close);
      }
    } catch (cause) {
      // A failed transfer must never leave a transparent, input-blocking overlay.
      console.error("Capture setup failed", cause);
      await close();
    }
  });
  // The prewarmed WebView outlives the editor. After the DOM switches views,
  // release discarded full-resolution crops instead of waiting for a GC cycle.
  watch([source, () => dialog.value?.image], (current, previous) => {
    for (const canvas of previous) if (canvas && !current.includes(canvas)) canvas.width = 0;
  }, { flush: "post" });
  onUnmounted(() => {
    stopPreview?.();
    clearTimeout(errorTimer);
    if (dialog.value) dialog.value.image.width = 0;
    if (source.value) source.value.width = 0;
    source.value = undefined;
  });

  function pick(point: Point) {
    void run(async () => {
      const text = formatColor(context(source.value!).getImageData(point.x, point.y, 1, 1).data, format.value);
      await invoke("copy_clip", { clipType: "color", text });
      await close();
    });
  }

  function applyImage(image: HTMLCanvasElement) {
    if (!edited.value) remember();
    dialog.value = undefined;
    tool.value = "none";
    selection.edit(image);
  }

  function finishScroll(image: HTMLCanvasElement) {
    void run(async () => {
      live.value = undefined;
      applyImage(image);
      await reveal();
    });
  }
  function beginRecording(recording: RecordingPlan, countdown: number) {
    if (!setup.value || busy.value || live.value) return;
    remember();
    live.value = { ...setup.value, recording, countdown };
    setup.value = undefined;
    source.value = undefined;
  }
  function action(key: EditorAction) {
    if (setup.value) return;
    void run(async () => {
      if (key === "exit") return close();
      if (key === "reselect") {
        tool.value = "none";
        clearSelection();
        return;
      }
      if (key === "scroll" || key === "gif" || key === "video") {
        if (absolute.value) {
          if (layer.value?.inspector.total) {
            throw new Error(tr("实时采集不会保留标注，请先撤销标注或重新截图", "Live capture cannot include annotations. Undo them or start a new capture."));
          }
          if (key === "scroll") {
            remember();
            live.value = { mode: key, area: absolute.value };
            source.value = undefined;
          } else {
            // Retain the original crop until the user actually starts recording.
            setup.value = { mode: key, area: absolute.value };
          }
        }
        return;
      }
      if (!layer.value) return;
      if (key === "pin") {
        if (!source.value || !rect.value) return;
        const parked = await pinSelection(request.ticket, source.value, rect.value, layer.value);
        return complete(parked ? "parked" : undefined);
      }
      const image = layer.value.render();
      if (key === "copy" || key === "save") {
        if (await deliver(key, image)) await complete();
        return;
      }
      dialog.value = { mode: key, image };
    });
  }

  function stepHistory(action: "undo" | "redo") {
    if (mode.value === "multi") return selection.stepRegion(action);
    if (!selection.selected.value || !layer.value || !history.value[action]) return false;
    layer.value[action]();
    return true;
  }

  function back() {
    if (busy.value || live.value || dialog.value) return;
    if (setup.value) setup.value = undefined;
    else if (sizeOpen.value) sizeOpen.value = false;
    else if (tool.value !== "none") tool.value = "none";
    else if (regions.value.length) stepHistory("undo");
    else if (!edited.value && (rect.value || mode.value !== "region")) clearSelection();
    else void close();
  }

  function selectDisplay(all: boolean) {
    selection.select(all ? full(source.value!) : selection.displayRect.value);
  }
  return {
    ...selection, tool, layer, history, dialog, busy, live, sizeOpen, format, error, cursor,
    close, complete, retake, applyImage, finishScroll, setup, beginRecording, action, back, stepHistory, selectDisplay,
  };
}
