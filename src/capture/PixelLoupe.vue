<script setup lang="ts">
import { computed, ref, watchPostEffect } from "vue";
import { formatColor, type ColorFormat } from "./color";
import { placeInside, type Rect, type Point } from "./geometry";

const props = defineProps<{
  source: HTMLCanvasElement; pointer: Point; pixel: Point; monitor: Rect; origin: Point; format: ColorFormat;
}>();
const canvas = ref<HTMLCanvasElement>();
const color = ref("");
const placement = computed(() => {
  const { pointer: p, monitor: m } = props;
  const next = {
    x: p.x + 202 > m.x + m.width ? p.x - 192 : p.x + 21,
    y: p.y + 151 > m.y + m.height ? p.y - 138 : p.y + 21,
  };
  const pos = placeInside(next, { width: 170, height: 120 }, m);
  return { left: `${pos.x}px`, top: `${pos.y}px` };
});
watchPostEffect(() => {
  if (!canvas.value) return;
  const { x, y } = props.pixel;
  const ctx = canvas.value.getContext("2d", { willReadFrequently: true });
  if (!ctx) return;
  // Bound the copy to the loupe, including the first draw on a 4K desktop.
  ctx.clearRect(0, 0, 21, 9);
  ctx.drawImage(props.source, x - 10, y - 4, 21, 9, 0, 0, 21, 9);
  color.value = formatColor(ctx.getImageData(10, 4, 1, 1).data, props.format);
});
</script>

<template>
  <div class="loupe" :style="placement">
    <div class="grid-view"><canvas ref="canvas" width="21" height="9" /><i /></div>
    <div class="sample"><span :style="{ backgroundColor: color }" />{{ color }}</div>
    <div class="coords">X {{ pixel.x + origin.x }} <span>Y {{ pixel.y + origin.y }}</span></div>
  </div>
</template>

<style scoped>
.loupe { position: fixed; z-index: 4; overflow: hidden; pointer-events: none; color: #fff; border-radius: 7px; background: #111923f2; border: 1px solid #fff4; box-shadow: 0 3px 14px #0004; font: 11px/1.45 ui-monospace, Consolas, monospace; }
.grid-view { position: relative; background: #475569; }
canvas { width: 168px; height: 72px; image-rendering: pixelated; }
.grid-view::after { content: ""; position: absolute; inset: 0; background-size: 8px 8px; background-image: linear-gradient(to right,#17243422 1px,transparent 1px),linear-gradient(to bottom,#17243422 1px,transparent 1px); }
.grid-view i { position: absolute; left: 80px; top: 32px; width: 8px; height: 8px; box-shadow: 0 0 0 1px #111, 0 0 0 2px #fff; z-index: 1; }
.sample, .coords { display: flex; align-items: center; gap: 7px; padding: 5px 9px 0; }
.sample span { width: 12px; height: 12px; border-radius: 3px; box-shadow: inset 0 0 0 1px #fff6; }
.coords { padding: 1px 9px 5px; color: #b8c6d7; gap: 16px; }
</style>
