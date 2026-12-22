<script setup lang="ts">
import { computed } from "vue";
import { tr } from "../text";
import { fontSizeLabels, sizePresets, type PresetField } from "./presets";
import type { Inspector } from "./types";

const props = defineProps<{ field: PresetField; state: Inspector }>();
const emit = defineEmits<{ choose: [value: number] }>();
const blur = computed(() => props.state.style.mosaicMode === "blur");
const presets = computed(() => sizePresets(props.field, props.state.kind, props.state.style.marker, blur.value));
const label = computed(() => ({
  width: tr("粗细", "Stroke width"),
  fontSize: tr("字号", "Font size"),
  blockSize: blur.value ? tr("模糊强度", "Blur strength") : tr("色块大小", "Block size"),
  opacity: tr("不透明度", "Opacity"),
  zoom: tr("放大倍数", "Magnification"),
})[props.field]);
const choices = computed(() => {
  const { sample, values } = presets.value;
  return values.map((value, index) => {
    let text = "";
    if (sample === "font") text = tr(...fontSizeLabels[value]);
    if (sample === "opacity") text = `${value}%`;
    if (sample === "zoom") text = `${value}×`;
    // Use the same visual scale for fine outlines and broad marker nibs.
    const size = sample === "dot" ? 4 + index * 3 : value / 2;
    return {
      value, text, title: `${label.value} ${text || `${value}px`}`,
      style: text ? undefined : { "--size": `${size}px` },
    };
  });
});
</script>

<template>
  <div class="size-presets" role="group" :aria-label="label">
    <button
      v-for="item in choices" :key="item.value" type="button" :aria-pressed="state.style[field] === item.value"
      :aria-label="item.title" :data-tooltip="item.title" @click="emit('choose', item.value)"
    >
      <span aria-hidden="true" :class="presets.sample" :style="item.style">{{ item.text }}</span>
    </button>
  </div>
</template>

<style scoped>
.dot {
  width: var(--size);
  height: var(--size);
  border-radius: 50%;
  background: currentColor;
}
.font, .zoom, .opacity {
  font-weight: 600;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}
.font, .zoom { min-width: 29px; font-size: 12px; white-space: nowrap; }
.opacity { min-width: 30px; font-size: 11px; }
.blocks, .blur {
  width: 16px;
  height: 16px;
  border-radius: 3px;
  background: repeating-conic-gradient(currentColor 0 25%, transparent 25% 50%) center / var(--size) var(--size);
}
.blur {
  background-size: 16px 16px;
  filter: blur(calc(var(--size) * .18));
}
</style>
