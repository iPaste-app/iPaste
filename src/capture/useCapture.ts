import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AnnotationChange, AnnotationLayerApi, AnnotationTool } from "./annotations/types";
import { formatColor, type ColorFormat } from "./color";
import { context, loadFrame, type CaptureRequest, type EditorAction, type DialogMode } from "./frame";
import { full, type Point, type Rect } from "./geometry";
import type { LiveOptions } from "./live/useLiveCapture";
import type { RecordingMode, RecordingPlan } from "./recording/options";
import { deliver } from "./outputs/actions";
import { tr } from "./text";
import { useSelection } from "./useSelection";

export function useCapture(request: CaptureRequest, close: () => Promise<void>) {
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
  let errorTimer: number | undefined;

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

  async function complete() {
    remember();
    await close();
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
  // The host stays hidden until the canvas is mounted. The first visible
  // frame is already interactive, with no transient blocking spinner.
  onMounted(async () => {
    try {
      selection.load(await loadFrame(request));
      await nextTick();
      await invoke("present_capture", { ticket: request.ticket });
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
      const image = layer.value.render();
      if (key === "pin") {
        await invoke("pin_capture_image", { dataUrl: image.toDataURL("image/png") });
        return complete();
      }
      if (key === "copy" || key === "paste" || key === "save") {
        if (await deliver(key, image)) await complete();
        return;
      }
      dialog.value = { mode: key, image };
    });
  }

  function back() {
    if (busy.value || live.value || dialog.value) return;
    if (setup.value) setup.value = undefined;
    else if (sizeOpen.value) sizeOpen.value = false;
    else if (tool.value !== "none") tool.value = "none";
    else if (regions.value.length) regions.value.pop();
    else if (!edited.value && (rect.value || mode.value !== "region")) clearSelection();
    else void close();
  }

  function selectDisplay(all: boolean) {
    selection.select(all ? full(source.value!) : selection.displayRect.value);
  }
  return {
    ...selection, tool, layer, history, dialog, busy, live, sizeOpen, format, error, cursor,
    close, complete, retake, applyImage, finishScroll, setup, beginRecording, action, back, selectDisplay,
  };
}
