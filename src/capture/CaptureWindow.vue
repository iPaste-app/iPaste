<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { controlGlyph } from "./controls/glyphs";
import { dismissTooltipWithin, setTooltipViewport } from "../lib/tooltips";
import { loadTypefaces } from "./annotations/typefaces";
import type { AnnotationTool } from "./annotations/types";
import AnnotationLayer from "./annotations/AnnotationLayer.vue";
import BoundsPanel from "./BoundsPanel.vue";
import CaptureBackdrop from "./CaptureBackdrop.vue";
import DiscardDialog from "./DiscardDialog.vue";
import EditorToolbar from "./EditorToolbar.vue";
import PixelLoupe from "./PixelLoupe.vue";
import SelectionBar from "./SelectionBar.vue";
import ShotButton from "./ShotButton.vue";
import { contains, cssBox, full, handles, placeInside, project, type Handle, type Rect } from "./geometry";
import type { CaptureRequest, FinishCapture, LoadedFrame } from "./frame";
import { glyph } from "./glyphs";
import { useCapture } from "./useCapture";
import { tr } from "./text";
import "./capture.css";

const props = defineProps<{ request: CaptureRequest; finish: FinishCapture; prepared: LoadedFrame }>();
const LiveCapture = defineAsyncComponent(() => import("./live/LiveCapture.vue"));
const RecordingSetup = defineAsyncComponent(() => import("./recording/RecordingSetup.vue"));
const OutputDialog = defineAsyncComponent(() => import("./outputs/OutputDialog.vue"));
const StudioDialog = defineAsyncComponent(() => import("./studio/StudioDialog.vue"));
const {
  source, frame, edited, mode, rect, saved, regions, trail, drag, pointer, monitor, hud, ratio, view, selected, pixel,
  box, visual, fit, clearSelection, select, nudge, multiDone, start, move, end, cancelDrag, zoom, pan, tool, layer,
  history, dialog, busy, live, sizeOpen, format, error, cursor, close, complete, retake, applyImage,
  finishScroll, setup, beginRecording, action, back, stepHistory, selectDisplay, switchWindowLevel,
} = useCapture(props.request, props.finish, props.prepared);
watch([hud, live], ([ui, recording]) => {
  setTooltipViewport(recording ? undefined : { ...ui.monitor, zoom: ui.zoom });
}, { immediate: true });
onBeforeUnmount(() => setTooltipViewport());
const inside = ref(true);
const hand = ref(false);
const discarding = ref(false);
const toolbar = ref<InstanceType<typeof EditorToolbar>>();
// Only text uses the local ink subsets. Resolve them before the very first
// measurement (also when the user has saved a handwritten face as default).
let toolRequest = 0;
async function chooseTool(next: AnnotationTool) {
  const request = ++toolRequest;
  if (next === "text" || next === "bubble") await loadTypefaces();
  if (request !== toolRequest || !selected.value || dialog.value || live.value || setup.value) return;
  hand.value = false;
  tool.value = next;
}
const steps = new Map([
  ["ArrowLeft", { x: -1, y: 0 }], ["ArrowRight", { x: 1, y: 0 }],
  ["ArrowUp", { x: 0, y: -1 }], ["ArrowDown", { x: 0, y: 1 }],
]);
function requestExit() {
  if (setup.value) { setup.value = undefined; return; }
  if (discarding.value) { discarding.value = false; return; }
  if (sizeOpen.value) { sizeOpen.value = false; return; }
  if (toolbar.value?.interacting) return;
  ++toolRequest;
  cancelDrag();
  const marked = layer.value?.prepareExit();
  if (!marked && !edited.value && !regions.value.length) return void close();
  dismissTooltipWithin(document.body);
  discarding.value = true;
}
function historyShortcut(event: KeyboardEvent) {
  if (event.ctrlKey && event.metaKey) return;
  const key = event.key.toLowerCase();
  if (key === "z") return event.shiftKey ? "redo" : "undo";
  if (key === "y" && event.ctrlKey && !event.shiftKey) return "redo";
}
function onKeydown(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing) return;
  if (busy.value || live.value || dialog.value) return;
  // The launch shortcut's modifiers can still be down on the first Escape.
  if (event.key === "Escape") {
    event.preventDefault();
    if (!event.repeat) requestExit();
    return;
  }
  if (event.altKey || setup.value || discarding.value || drag.value || sizeOpen.value || toolbar.value?.interacting) return;
  const target = event.target as HTMLElement | null;
  if (target?.isContentEditable || target?.closest?.("input,textarea,select,[role=slider],[role=textbox]")) return;
  if (event.ctrlKey || event.metaKey) {
    const command = historyShortcut(event);
    if (command && stepHistory(command)) event.preventDefault();
    return;
  }
  const step = steps.get(event.key);
  if (!step || event.shiftKey || !selected.value || tool.value !== "none" || hand.value) return;
  event.preventDefault();
  nudge(step);
}
onMounted(() => window.addEventListener("keydown", onKeydown));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));

// Keep objects alive across a reselect without allocating a new full-size
// annotation canvas on every pointer move during the first crop.
const previous = shallowRef<Rect>();
watch([rect, selected], ([area, ready]) => { if (ready && area) previous.value = area; });
watch(source, () => { previous.value = rect.value ?? undefined; hand.value = false; });
watch(tool, () => { hand.value = false; });
const bounds = computed(() => previous.value && (rect.value ?? previous.value));
const magnify = computed(() => inside.value && !edited.value && !selected.value && drag.value?.kind !== "move");
const hudBox = computed(() => box.value && project(box.value, hud.value.basis));
const hudPoint = computed(() => ({ x: pointer.value.x / hud.value.zoom, y: pointer.value.y / hud.value.zoom }));
const center = computed(() => {
  const m = hud.value.monitor;
  return { left: `${m.x + m.width / 2}px`, top: `${m.y + 16}px` };
});
const dimensions = computed(() => {
  const b = hudBox.value;
  if (!b || hand.value) return;
  const above = b.y >= hud.value.monitor.y + 36;
  if (!above && tool.value !== "none") return;
  const p = placeInside({ x: b.x - 1, y: above ? b.y - 34 : b.y + 9 }, { width: 112, height: 25 }, hud.value.monitor);
  return { top: `${p.y}px`, left: `${p.x}px` };
});
const actualSize = () => zoom(1 / (view.value.scale * ratio.value));
const zoomLabel = computed(() => `${Math.round(view.value.scale * ratio.value * 100)}%`);
function down(event: PointerEvent) {
  const target = event.target as HTMLElement;
  const edge = target.dataset.handle as Handle | "move" | undefined;
  if (event.button === 0 && tool.value !== "none" && !edge && !hand.value) {
    tool.value = "none";
    return;
  }
  const whole = rect.value?.width === source.value?.width && rect.value?.height === source.value?.height;
  start(event, hand.value ? "pan" : whole && edge === "move" ? "draw" : edge);
}
function doubleClick(event: MouseEvent) {
  // Pointer capture redirects the release, and therefore click events, to the surface.
  if (selected.value && box.value && tool.value === "none" && !hand.value &&
      contains(box.value, { x: event.clientX, y: event.clientY })) action("copy");
}
function wheel(event: WheelEvent) {
  if (drag.value || busy.value || discarding.value) return;
  if (!edited.value) return switchWindowLevel(event);
  const delta = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
  if (source.value!.height * view.value.scale > monitor.value.height || event.deltaX) {
    pan({ x: -delta * event.deltaX, y: -delta * event.deltaY });
  } else {
    zoom(event.deltaY > 0 ? 1 / 1.2 : 1.2, { x: event.clientX, y: event.clientY });
  }
}
</script>

<template>
  <LiveCapture v-if="live" v-bind="live" @image="finishScroll" @close="close" />
  <main v-else class="shot-root" :class="{ edited }" @contextmenu.prevent="!discarding && (hand ? hand = false : back())">
    <template v-if="source && frame">
      <div
        class="surface" :class="{ hand, sampling: mode === 'picker' }" :style="{ '--hud-zoom': hud.zoom }"
        @pointerdown="down" @pointermove="move" @dblclick="doubleClick" @pointerup="end" @pointercancel="cancelDrag" @lostpointercapture.self="cancelDrag"
        @pointerenter="inside = true" @pointerleave="inside = false" @wheel.prevent="wheel"
      >
        <CaptureBackdrop :source="source" :edited="edited" :view="view" :box="box" :regions="regions" :trail="trail" />
        <div v-if="box" class="border-box" :class="{ confirmed: !!rect }" :style="cssBox(box)" />
        <div v-if="bounds" v-show="rect && mode === 'region'" class="selection" data-handle="move" :style="box ? cssBox(box) : {}"
          @pointerdown.capture.left="toolbar?.collapseOptions()">
          <AnnotationLayer
            ref="layer" :source="source" :tool="hand ? 'none' : tool" :bounds="bounds" :scale="view.scale" :control-zoom="hud.zoom"
            @change="history = $event" @tool="tool = $event"
          />
          <template v-if="tool === 'none' && !hand">
            <i v-for="edge in handles" :key="edge" class="grip" :class="edge" :data-handle="edge" :style="{ cursor: `${edge}-resize` }" />
          </template>
        </div>
      </div>
    </template>
    <div class="capture-hud" :style="hud.style" data-capture-hud @pointerdown.capture="dismissTooltipWithin($event.currentTarget as HTMLElement)">
      <template v-if="source && frame">
        <button
          v-if="dimensions && visual" type="button" class="dimensions" :class="{ inactive: !selected }"
          :style="dimensions" :aria-label="tr('调整尺寸和位置', 'Adjust size and position')" :disabled="!selected"
          @click="sizeOpen = true"
        >{{ visual.width }} <span>×</span> {{ visual.height }}</button>
        <PixelLoupe v-if="magnify" :source="source" :pointer="hudPoint" :pixel="pixel" :monitor="hud.monitor" :origin="frame.bounds" :format="mode === 'picker' ? format : 'HEX'" />
        <SelectionBar
          v-if="!edited && !rect && !drag" :mode="mode" :format="format" :monitor="hud.monitor" :count="regions.length"
          :multiple="frame.monitors.length > 1" :has-last="!!saved" :cursor="cursor" @mode="clearSelection" @format="format = $event"
          @last="saved && select(saved)" @screen="selectDisplay" @undo="stepHistory('undo')" @done="multiDone" @retake="retake" @close="close"
        />
        <div v-if="edited && !drag" class="zoom shot-strip shot-shell" :style="center">
          <ShotButton :icon="glyph.hand" :active="hand" :label="tr('移动画布', 'Pan canvas')" @click="hand = !hand" />
          <span class="shot-divider" />
          <ShotButton :icon="glyph.minus" :label="tr('缩小', 'Zoom out')" @click="zoom(1 / 1.25)" />
          <output>{{ zoomLabel }}</output>
          <ShotButton :icon="glyph.plus" :label="tr('放大', 'Zoom in')" @click="zoom(1.25)" />
          <ShotButton :icon="glyph.actualSize" :label="tr('原始大小', 'Actual size')" @click="actualSize" />
          <ShotButton :icon="glyph.fit" :label="tr('适应窗口', 'Fit image')" @click="fit" />
          <span class="shot-divider" />
          <ShotButton :icon="glyph.region" :label="tr('全部', 'Full image')" @click="select(full(source))" />
        </div>
        <EditorToolbar
          v-if="selected && rect && hudBox && !setup" ref="toolbar" :box="hudBox" :monitor="hud.monitor" :zoom="hud.zoom" :edited="edited"
          :layer="layer" :state="history" :tool="tool" @action="action" @tool="chooseTool" @size="sizeOpen = true"
        />
        <BoundsPanel v-if="sizeOpen && hudBox && rect" :box="hudBox" :rect="rect" :size="source" :monitor="hud.monitor"
          :origin="edited ? undefined : frame.bounds" @update="rect = $event" @close="sizeOpen = false" />
        <div v-if="discarding" class="modal-block discard-shade" @pointerdown.self="discarding = false">
          <div class="dialog-screen" :style="cssBox(hud.monitor)">
            <DiscardDialog @keep="discarding = false" @discard="close" />
          </div>
        </div>
        <div v-else-if="setup" class="modal-block recording-shade" @pointerdown.left.self="setup = undefined" @contextmenu.prevent.stop="setup = undefined">
          <div class="dialog-screen" :style="cssBox(hud.monitor)">
            <RecordingSetup v-bind="setup" @close="setup = undefined" @start="beginRecording" />
          </div>
        </div>
        <div v-else-if="dialog" class="modal-block">
          <div class="dialog-screen" :style="cssBox(hud.monitor)">
            <StudioDialog v-if="dialog.mode === 'style' || dialog.mode === 'join'" :mode="dialog.mode" :image="dialog.image" @close="dialog = undefined" @apply="applyImage" />
            <OutputDialog v-else :mode="dialog.mode" :image="dialog.image" @close="dialog = undefined" @done="complete" />
          </div>
        </div>
      </template>
      <div v-if="busy" class="blocking"><controlGlyph.busy :size="24" :style="center" /></div>
      <div v-if="error" class="problem shot-shell shot-row" :style="center" role="alert">
        {{ error }} <ShotButton :icon="glyph.close" :label="tr('关闭', 'Close')" @click="source ? error = '' : close()" />
      </div>
    </div>
  </main>
</template>

<style scoped>
.edited { background: #181f2b; }
.surface, .blocking, .modal-block { position: absolute; inset: 0; }
.surface { cursor: crosshair; }
.capture-hud { position: absolute; top: 0; left: 0; transform-origin: top left; pointer-events: none; }
.capture-hud > :deep(:not(.loupe, .inactive)) { pointer-events: auto; }
.zoom output { min-width: 45px; text-align: center; font-size: 12px; font-weight: 600; }
.surface.hand, .surface.hand .selection { cursor: grab; }
.surface.hand:active, .surface.hand .selection:active { cursor: grabbing; }
.surface.sampling { cursor: cell; }
.border-box, .selection { position: absolute; }
.border-box { pointer-events: none; outline: 2px solid var(--shot-line); box-shadow: 0 0 0 3px #0f172a35; }
.border-box.confirmed { outline-width: 1.5px; }
.selection { cursor: move; }
.grip { position: absolute; display: grid; place-items: center; width: 14px; height: 14px; transform: translate(-50%, -50%) scale(var(--hud-zoom)); }
.grip::after { content: ""; width: 8px; height: 8px; border-radius: 2px; background: white; border: 1.5px solid #2575ed; box-shadow: 0 1px 3px #0003; }
.nw, .n, .ne { top: 0; }
.n, .s { left: 50%; }
.ne, .e, .se { left: 100%; }
.e, .w { top: 50%; }
.se, .s, .sw { top: 100%; }
.sw, .w, .nw { left: 0; }
.dimensions { position: fixed; z-index: 3; padding: 4px 8px; border: 1px solid #ffffff24; border-radius: 5px; color: white; background: #0f1929ea; box-shadow: 0 1px 6px #0002; font: 12px/1.3 ui-monospace, Consolas, monospace; }
.dimensions.inactive { pointer-events: none; opacity: 1; }
.dimensions span { color: #9fbbdc; }
.dimensions:not(.inactive):hover { background: var(--theme-accent-text); }
.zoom, .problem { position: fixed; transform: translateX(-50%); z-index: 6; font-variant-numeric: tabular-nums; }
.problem { z-index: 25; max-width: min(440px, 92vw); overflow-wrap: anywhere; color: #b91c1c; padding-left: 12px; background: #fff; }
.modal-block { z-index: 15; }
.modal-block.discard-shade { z-index: 30; background: #09142445; }
.modal-block.recording-shade { z-index: 30; background: #07142752; }
.dialog-screen { position: absolute; transform: translateZ(0); }
.blocking { z-index: 22; animation: busy-feedback 180ms step-end both; }
@keyframes busy-feedback { from { opacity: 0; cursor: default; } to { opacity: 1; cursor: progress; } }
.blocking svg { position: fixed; color: white; filter: drop-shadow(0 0 3px #111); animation: turning .75s .2s linear infinite; }
@keyframes turning { to { transform: rotate(360deg); } }
</style>
