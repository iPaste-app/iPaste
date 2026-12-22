<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { clamp, type Point, type Size } from "../geometry";
import { glyph } from "../glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import { paint, type StudioImage, type Style, type Viewport } from "./composition";

const props = defineProps<{ images: StudioImage[]; settings: Style; size: Size }>();
const emit = defineEmits<{ error: [failed: boolean] }>();
const stage = ref<HTMLElement>();
const canvas = ref<HTMLCanvasElement>();
const area = ref({ width: 1, height: 1, density: 1 });
const fit = computed(() => Math.min(1, area.value.width / props.size.width, area.value.height / props.size.height));
const zoom = ref(0);
const scale = computed(() => zoom.value ? Math.max(fit.value, zoom.value) : fit.value);
const center = ref<Point>({ x: .5, y: .5 });
const view = computed<Viewport>(() => {
  const w = Math.max(1, Math.round(props.size.width * scale.value));
  const h = Math.max(1, Math.round(props.size.height * scale.value));
  const width = Math.min(area.value.width, w), height = Math.min(area.value.height, h);
  return {
    width, height, scale: scale.value,
    x: clamp(Math.round(w * center.value.x - width / 2), 0, w - width),
    y: clamp(Math.round(h * center.value.y - height / 2), 0, h - height),
  };
});
const zoomLabel = computed(() => `${Math.round(scale.value * 1000) / 10 || "<0.1"}%`);

function measure() {
  if (!stage.value) return;
  const { clientWidth: w, clientHeight: h } = stage.value;
  if (!w || !h) return;
  // The HUD can itself be scaled on a mixed-DPI desktop. Bound only the preview.
  const density = Math.min(2400 / Math.max(w, h), devicePixelRatio * stage.value.getBoundingClientRect().width / w);
  if (density > 0) area.value = { width: Math.round(w * density), height: Math.round(h * density), density };
}
let observer: ResizeObserver | undefined;
let frame = 0;
function invalidate() {
  if (frame) return;
  frame = requestAnimationFrame(() => {
    frame = 0;
    if (!canvas.value) return;
    try {
      paint(canvas.value, props.images, props.settings, view.value);
      emit("error", false);
    } catch { emit("error", true); }
  });
}
watch([view, () => props.settings, () => props.images], invalidate, { flush: "post" });
onMounted(() => {
  measure();
  observer = new ResizeObserver(measure);
  observer.observe(stage.value!);
  window.addEventListener("resize", measure);
  invalidate();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  window.removeEventListener("resize", measure);
  cancelAnimationFrame(frame);
  if (canvas.value) canvas.value.width = 0;
});

function setZoom(value: number) {
  zoom.value = value <= fit.value ? 0 : Math.min(4, value);
  if (!zoom.value) center.value = { x: .5, y: .5 };
}
let drag: { id: number; x: number; y: number; factor: number } | undefined;
function start(event: PointerEvent) {
  if (!canvas.value || event.button !== 0 || scale.value === fit.value) return;
  canvas.value.setPointerCapture(event.pointerId);
  const { x, y, width, height } = view.value;
  const factor = width / canvas.value.getBoundingClientRect().width;
  drag = { id: event.pointerId, x: x + width / 2 + event.clientX * factor, y: y + height / 2 + event.clientY * factor, factor };
}
function move(event: PointerEvent) {
  if (drag?.id !== event.pointerId) return;
  const { width, height } = props.size;
  center.value = {
    x: clamp((drag.x - event.clientX * drag.factor) / (width * scale.value), 0, 1),
    y: clamp((drag.y - event.clientY * drag.factor) / (height * scale.value), 0, 1),
  };
}
</script>

<template>
  <div class="preview">
    <div ref="stage" class="stage" @wheel.prevent="setZoom(scale * (Math.sign($event.deltaY) > 0 ? .8 : 1.25))">
      <canvas
        ref="canvas" :aria-label="tr('画布预览', 'Canvas preview')" :class="{ pannable: scale > fit }"
        :style="{ width: `${view.width / area.density}px`, height: `${view.height / area.density}px` }"
        @pointerdown="start" @pointermove="move" @lostpointercapture="drag = undefined"
        @dblclick="setZoom(zoom ? 0 : 1)"
      />
    </div>
    <div class="tools" role="group" :aria-label="tr('预览缩放', 'Preview zoom')">
      <ShotButton compact :icon="glyph.minus" :label="tr('缩小', 'Zoom out')" :disabled="scale <= fit" @click="setZoom(scale / 1.5)" />
      <output>{{ zoomLabel }}</output>
      <ShotButton compact :icon="glyph.plus" :label="tr('放大', 'Zoom in')" :disabled="scale >= 4" @click="setZoom(scale * 1.5)" />
      <span class="shot-divider" />
      <ShotButton compact :icon="glyph.actualSize" :label="tr('原始大小', 'Actual size')" @click="setZoom(1)" />
      <ShotButton compact :icon="glyph.fit" :label="tr('适应窗口', 'Fit image')" :active="!zoom" @click="setZoom(0)" />
    </div>
  </div>
</template>

<style scoped>
.preview {
  display: grid;
  grid-template: minmax(0, 1fr) auto / minmax(0, 1fr);
  min-width: 0;
  min-height: 0;
  gap: 16px;
  padding: 24px 24px 14px;
  background-color: var(--shot-hover);
  background-image: radial-gradient(circle, #8392ad33 .8px, transparent 1px);
  background-size: 16px 16px;
  background-position: center;
}
.stage { display: grid; place-items: center; min-width: 0; min-height: 0; grid-template: minmax(0, 1fr) / minmax(0, 1fr); }
canvas {
  min-height: 0;
  min-width: 0;
  max-height: 100%;
  max-width: 100%;
  background: repeating-conic-gradient(var(--shot-panel) 0 25%, var(--shot-border) 0 50%) center / 14px 14px;
  box-shadow: 0 0 0 1px #243d6210, 0 3px 18px #26355414;
}
.pannable { cursor: grab; }
.pannable:active { cursor: grabbing; }
.tools {
  display: flex;
  align-items: center;
  justify-content: center;
  justify-self: center;
  gap: 2px;
  padding: 4px;
  border-radius: 10px;
  background: var(--shot-panel);
  box-shadow: 0 0 0 1px #37456712, 0 2px 6px #1c355714;
}
.tools output { width: 49px; font-size: 11px; font-weight: 550; text-align: center; font-variant-numeric: tabular-nums; }
@media (prefers-color-scheme: dark) { .preview { background-color: #161c27; } }
@container studio (width < 740px) or (height < 520px) {
  .preview { padding: 10px; gap: 8px; }
}
</style>
