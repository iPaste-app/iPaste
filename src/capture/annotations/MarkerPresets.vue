<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { tr } from "../text";
import { drawMarkerSample, markerPresets, type MarkerStyle } from "./markers";

withDefaults(defineProps<{ active?: MarkerStyle }>(), { active: markerPresets[0].key });
const emit = defineEmits<{ choose: [preset: typeof markerPresets[number]] }>();
const strip = ref<HTMLElement>();
let observer: ResizeObserver;

function paint() {
  const node = strip.value;
  if (!node?.offsetWidth) return;
  // A single webview can span monitors. The HUD scales independently of window DPR.
  const zoom = node.getBoundingClientRect().width / node.offsetWidth;
  const ratio = (window.devicePixelRatio || 1) * zoom;
  node.querySelectorAll("canvas").forEach((canvas, index) => {
    const { key, color } = markerPresets[index];
    const { clientWidth: w, clientHeight: h } = canvas;
    const ctx = canvas.getContext("2d");
    if (!ctx || !w || !h) return;
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
    ctx.setTransform(canvas.width / w, 0, 0, canvas.height / h, 0, 0);
    drawMarkerSample(ctx, key, color, w, h);
  });
}
onMounted(() => {
  observer = new ResizeObserver(paint);
  const node = strip.value!;
  observer.observe(node);
  const hud = node.closest?.("[data-capture-hud]");
  if (hud) observer.observe(hud);
  window.addEventListener("resize", paint);
});
onBeforeUnmount(() => {
  observer.disconnect();
  window.removeEventListener("resize", paint);
});
</script>

<template>
  <div ref="strip" class="presets" role="group" :aria-label="tr('荧光笔样式', 'Marker style')">
    <button
      v-for="preset in markerPresets" :key="preset.key" type="button"
      :aria-pressed="active === preset.key"
      :aria-label="tr(preset.zh, preset.en)" :data-tooltip="tr(preset.zh, preset.en)" @click="emit('choose', preset)"
    >
      <canvas aria-hidden="true" />
      <span aria-hidden="true">Aa</span>
    </button>
  </div>
</template>

<style scoped>
.presets {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  gap: 2px;
  padding: 2px;
  background: var(--shot-hover);
  border-radius: 8px;
}
button {
  position: relative;
  display: grid;
  place-items: center;
  height: 32px;
  border-radius: 6px;
  transition: background-color 150ms, box-shadow 150ms;
}
canvas {
  position: absolute;
  inset: 0;
  margin: auto;
  width: min(82%, 56px);
  height: 23px;
  transform: rotate(-3deg);
}
span { position: relative; font: 600 16px/1 Georgia, "Times New Roman", serif; }
@media (hover: hover) and (pointer: fine) { button:hover { background: var(--shot-panel); } }
button[aria-pressed=true] {
  color: var(--shot-key);
  background: var(--shot-panel);
  box-shadow: var(--preset-selection);
}
@container (width < 288px) { .presets { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
@media (prefers-reduced-motion: reduce) { button { transition: none; } }
</style>
