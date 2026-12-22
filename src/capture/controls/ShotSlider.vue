<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(defineProps<{
  label: string;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  track?: string;
}>(), { step: 1, unit: "" });
const value = defineModel<number>({ required: true });
const progress = computed(() => {
  const fraction = (value.value - props.min) / (props.max - props.min);
  return `${100 * Math.min(1, Math.max(0, fraction))}%`;
});

</script>

<template>
  <span class="shot-slider" :style="{ '--progress': progress }">
    <span class="rail" :class="{ tinted: track }" :style="{ background: track }" aria-hidden="true">
      <span v-if="!track" class="progress" />
      <span class="thumb" />
    </span>
    <input
      type="range" :aria-label="label" :aria-valuetext="`${value}${unit}`"
      :min="min" :max="max" :step="step" :value="value"
      @input="value = ($event.target as HTMLInputElement).valueAsNumber"
    />
  </span>
</template>

<style scoped>
.shot-slider {
  --diameter: 14px;
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
  height: 26px;
  padding-inline: calc(var(--diameter) / 2);
}
.rail {
  position: relative;
  width: 100%;
  height: 5px;
  border-radius: 4px;
  background: var(--shot-border);
}
.tinted { height: 7px; box-shadow: inset 0 0 0 1px #66708526; }
.progress {
  display: block;
  width: var(--progress);
  height: 100%;
  border-radius: inherit;
  background: var(--shot-key);
}
.thumb {
  position: absolute;
  left: calc(var(--progress) - var(--diameter) / 2);
  top: 50%;
  transform: translateY(-50%);
  width: var(--diameter);
  height: var(--diameter);
  border: 1.5px solid var(--shot-key);
  background: var(--shot-panel);
  border-radius: 50%;
  box-shadow: 0 1px 3px #0f172a30;
  transition: box-shadow 150ms;
}
.shot-slider:is(:active, :has(:focus-visible)) .thumb {
  box-shadow: 0 0 0 3px var(--shot-active), 0 0 0 4px var(--shot-key);
}
@media (hover: hover) and (pointer: fine) {
  .shot-slider:hover:not(:active, :focus-within) .thumb { box-shadow: 0 0 0 4px var(--shot-active); }
}
input {
  position: absolute;
  inset: 0;
  min-width: 0;
  width: 100%;
  height: 100%;
  margin: 0;
  padding: 0;
  border: 0;
  opacity: 0;
  appearance: none;
  touch-action: none;
  cursor: pointer;
}
input::-webkit-slider-thumb { appearance: none; width: var(--diameter); height: var(--diameter); }
input::-moz-range-thumb { width: var(--diameter); height: var(--diameter); border: 0; }
@media (prefers-reduced-motion: reduce) { .thumb { transition: none; } }
</style>
