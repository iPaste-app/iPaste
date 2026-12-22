<script setup lang="ts">
import { computed, ref, watchPostEffect } from "vue";
import { cssBox, full, project, type Point, type Rect, type Transform } from "./geometry";

const props = defineProps<{
  source: HTMLCanvasElement; edited: boolean; view: Transform; box: Rect | null; regions: Rect[]; trail: Point[];
}>();
const holder = ref<HTMLElement>();
watchPostEffect(() => {
  if (holder.value && holder.value.firstChild !== props.source) holder.value.replaceChildren(props.source);
});
const shade = computed(() => {
  const boxes = props.regions.map(r => project(r, props.view));
  if (props.box) boxes.push(props.box);
  return boxes;
});
const path = computed(() => props.trail.map(p => `${p.x * props.view.scale},${p.y * props.view.scale}`).join(" "));
</script>

<template>
  <div ref="holder" class="bitmap" :class="{ sheet: edited }" :style="cssBox(project(full(source), view))" />
  <svg class="shade" width="100%" height="100%" aria-hidden="true">
    <defs>
      <mask id="outside">
        <rect width="100%" height="100%" fill="white" />
        <rect v-for="(r, i) in shade" :key="i" :x="r.x" :y="r.y" :width="r.width" :height="r.height" fill="black" />
        <polygon v-if="path" :points="path" fill="black" />
      </mask>
    </defs>
    <rect width="100%" height="100%" fill="#091326" :opacity="edited ? .3 : .45" mask="url(#outside)" />
    <polygon v-if="path" :points="path" fill="none" stroke="var(--shot-line)" stroke-width="2" />
    <template v-for="(r, i) in shade.slice(0, regions.length)" :key="i">
      <rect :x="r.x" :y="r.y" :width="r.width" :height="r.height" fill="none" stroke="var(--shot-line)" stroke-width="2" />
      <circle :cx="r.x + 14" :cy="r.y + 14" r="10" fill="#2563eb" />
      <text :x="r.x + 14" :y="r.y + 18" text-anchor="middle" fill="white">{{ i + 1 }}</text>
    </template>
  </svg>
</template>

<style scoped>
.shade, .bitmap { position: absolute; pointer-events: none; }
.shade { inset: 0; }
.bitmap :deep(canvas) { width: 100%; height: 100%; max-width: none; }
.bitmap:not(.sheet) :deep(canvas) { image-rendering: pixelated; }
.sheet { box-shadow: 0 16px 55px #0004; background: repeating-conic-gradient(#f8fafc 0 25%, #dbe2eb 0 50%) 50% / 14px 14px; }
</style>
