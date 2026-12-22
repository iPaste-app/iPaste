<script setup lang="ts">
import { nextTick, ref, watch, type ObjectDirective } from "vue";
import { controlGlyph } from "../controls/glyphs";
import { glyph } from "../glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import type { StudioImage } from "./composition";

const props = defineProps<{ images: StudioImage[]; busy: boolean }>();
const emit = defineEmits<{ reorder: [from: number, to: number | null] }>();
const list = ref<HTMLOListElement>();
const dragging = ref<number>();
const over = ref<number>();
const keys = new WeakMap<StudioImage, number>();
let serial = 0;
function key(image: StudioImage) {
  if (!keys.has(image)) keys.set(image, ++serial);
  return keys.get(image)!;
}
// Keying by source preserves the tiny thumbnail across reorders without data
// URLs, Blob URLs, or conversions of the full-resolution original.
const vThumbnail: ObjectDirective<HTMLCanvasElement, StudioImage> = {
  mounted(canvas, { value }) {
    const scale = Math.min(120 / value.width, 80 / value.height);
    canvas.width = Math.max(1, Math.round(value.width * scale));
    canvas.height = Math.max(1, Math.round(value.height * scale));
    canvas.getContext("2d")?.drawImage(value, 0, 0, canvas.width, canvas.height);
  },
};
function show(index: number) {
  list.value?.children[index]?.scrollIntoView({ block: "nearest" });
}
watch(() => props.images.length, (count, old) => {
  if (count > old) show(count - 1);
}, { flush: "post" });
function move(from: number, to: number) {
  emit("reorder", from, to);
  void nextTick(() => show(to));
}
function end() {
  dragging.value = undefined;
  over.value = undefined;
}
function drop(to: number) {
  if (dragging.value !== undefined && dragging.value !== to) move(dragging.value, to);
  end();
}
</script>

<template>
  <ol ref="list" :aria-label="tr('图片顺序', 'Image order')">
    <li
      v-for="(image, index) in images" :key="key(image)" :draggable="!busy && images.length > 1"
      :class="{ dragging: dragging === index, target: dragging !== undefined && over === index }"
      @dragstart="dragging = index" @dragover.prevent="over = index" @drop.prevent="drop(index)" @dragend="end"
    >
      <span class="number"><span>{{ index + 1 }}</span><glyph.grip :size="15" /></span>
      <canvas v-thumbnail="image" aria-hidden="true" />
      <span class="size">{{ image.width }} × {{ image.height }}</span>
      <div class="buttons">
        <ShotButton compact :icon="controlGlyph.raise" :label="tr('前移', 'Move up')" :disabled="busy || !index" @click="move(index, index - 1)" />
        <ShotButton compact :icon="controlGlyph.lower" :label="tr('后移', 'Move down')" :disabled="busy || index === images.length - 1" @click="move(index, index + 1)" />
        <ShotButton compact class="remove" :icon="controlGlyph.remove" :label="tr('移除', 'Remove')" :disabled="busy || images.length < 2" @click="emit('reorder', index, null)" />
      </div>
    </li>
  </ol>
</template>

<style scoped>
ol { max-height: 152px; overflow-y: auto; overscroll-behavior: contain; border-radius: 9px; border: 1px solid var(--shot-border); }
li {
  display: grid;
  grid-template-columns: 17px 44px minmax(0, 1fr) auto;
  align-items: center;
  gap: 6px;
  padding: 7px 6px;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
li + li { border-top: 1px solid var(--shot-border); }
li[draggable=true] { cursor: grab; }
li:hover { background: color-mix(in srgb, var(--shot-hover) 64%, transparent); }
li.target { background: var(--shot-active); }
li.dragging { opacity: .5; }
.number { display: grid; place-items: center; color: var(--shot-muted); }
.number svg, li[draggable=true]:hover .number span { display: none; }
li[draggable=true]:hover .number svg { display: block; }
canvas { min-width: 0; width: 100%; height: 32px; object-fit: contain; border-radius: 4px; background: var(--shot-hover); }
.size { overflow-wrap: anywhere; }
.buttons { display: flex; gap: 1px; }
.buttons .remove:hover:enabled { color: #ec465b; }
@container (width < 230px) {
  li { grid-template-columns: 15px 34px minmax(0, 1fr) auto; gap: 3px; padding-inline: 3px; }
}
</style>
