<script setup lang="ts">
import { computed } from "vue";
import { glyph } from "../glyphs";
import { tr } from "../text";
import { contrast } from "./labels";
import { colorPresets } from "./presets";

const props = defineProps<{ value: string; marker?: boolean; paints?: readonly (readonly [string, string])[] }>();
const emit = defineEmits<{ choose: [color: string] }>();
const palette = computed(() => props.paints ?? colorPresets(props.marker).map(({ color, tone }) => [color, tr(...tone)] as const));
</script>

<template>
  <div class="palette" role="group" :aria-label="tr('颜色', 'Color')">
    <button
      v-for="[color, name] in palette" :key="color" type="button" :data-tooltip="name" :aria-label="name"
      :aria-pressed="value === color" @click="emit('choose', color)"
    >
      <span class="chip" :style="{ backgroundColor: color }">
        <glyph.check v-if="value === color" :size="12" :stroke-width="3" :color="contrast(color)" />
      </span>
    </button>
    <slot :custom="!palette.some(([color]) => color === value)" />
  </div>
</template>

<style scoped>
.palette {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  min-width: 0;
}
button {
  display: grid;
  place-items: center;
  width: 24px;
  height: 28px;
  border-radius: 6px;
}
.chip {
  display: grid;
  place-items: center;
  width: 16px;
  height: 16px;
  border-radius: 4px;
  box-shadow: inset 0 0 0 1px #66708540;
  transition: box-shadow 150ms;
}
@media (hover: hover) and (pointer: fine) {
  button:hover .chip { box-shadow: inset 0 0 0 1px #66708540, 0 0 0 3px var(--shot-hover); }
}
button[aria-pressed=true] .chip {
  box-shadow: inset 0 0 0 1px #66708540, 0 0 0 1.5px var(--shot-panel), 0 0 0 3px var(--shot-key);
}
@media (prefers-reduced-motion: reduce) { .chip { transition: none; } }
</style>
