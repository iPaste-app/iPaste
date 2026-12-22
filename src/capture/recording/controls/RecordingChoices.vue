<script setup lang="ts" generic="T extends string | number">
import { useId, type Component } from "vue";

defineProps<{
  label: string;
  items: ReadonlyArray<readonly [T, string, Component?]>;
  icon?: Component;
  unit?: string;
  variant?: "presets" | "pointers";
}>();
defineSlots<{ art?(props: { value: T }): unknown }>();
const selected = defineModel<T>({ required: true });
const group = useId();
</script>

<template>
  <div class="field" :class="variant" role="radiogroup" :aria-label="label">
    <span v-if="icon" class="caption" aria-hidden="true">
      <component :is="icon" :size="17" />{{ label }}<small v-if="unit">{{ unit }}</small>
    </span>
    <div class="segments">
      <label v-for="[value, text, symbol] in items" :key="value" :class="{ chosen: selected === value }">
        <input
          type="radio" :name="group" :checked="selected === value" :value="value"
          :aria-label="unit && value !== 0 ? `${text} ${unit}` : text" @change="selected = value"
        />
        <slot name="art" :value="value"><component :is="symbol" v-if="symbol" :size="17" /></slot>
        <span>{{ text }}</span>
      </label>
    </div>
  </div>
</template>

<style scoped>
.field {
  container: choices / inline-size;
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.caption {
  display: flex;
  align-items: center;
  gap: 7px;
  flex: 0 0 var(--caption-width, 78px);
  font-weight: 500;
}
.caption svg { color: var(--shot-icon); flex: none; }
small { margin-inline-start: -3px; color: var(--shot-muted); font-size: 10px; font-weight: 450; }
.segments {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(min-content, 1fr);
  flex: 1;
  min-width: 0;
  gap: 2px;
  padding: 3px;
  border-radius: 9px;
  background: var(--shot-hover);
}
label {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 26px;
  padding: 3px 4px;
  border-radius: 6px;
  color: var(--shot-icon);
  font-weight: 500;
  cursor: pointer;
  transition: color 140ms, background-color 140ms, box-shadow 140ms;
}
input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: pointer; }
label:has(:focus-visible) { outline: 2px solid var(--shot-key); outline-offset: -1px; }
label:hover { color: var(--shot-key); }
.chosen {
  color: var(--shot-key);
  background-color: var(--shot-panel);
  box-shadow: 0 1px 4px #1626481a, 0 0 0 1px #364e780a;
  font-weight: 600;
}
.presets label { min-height: 30px; }
.pointers .segments { padding: 0; background: none; gap: 5px; }
.pointers label {
  flex-direction: column;
  gap: 3px;
  min-height: 54px;
  padding: 5px 1px;
  font-size: 11px;
  border-radius: 8px;
  box-shadow: inset 0 0 0 1px var(--shot-border);
}
.pointers label:not(.chosen):hover { background: var(--shot-hover); }
.pointers .chosen { background: var(--shot-active); box-shadow: inset 0 0 0 1.5px var(--shot-key); }
@container choices (width < 346px) {
  label { padding-inline: 2px; font-size: 11px; }
  .presets label { gap: 3px; }
  .caption { gap: 5px; }
}
@container choices (width < 310px) {
  .caption { flex-basis: 78px; font-size: 11px; }
  .caption svg, .presets label svg { display: none; }
  .pointers .segments { gap: 3px; }
}
@container choices (width < 270px) {
  .caption { flex-basis: 62px; flex-wrap: wrap; row-gap: 0; }
  small { margin-inline-start: 0; }
  .pointers .segments { grid-auto-flow: row; grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .pointers label { flex-direction: row; min-height: 35px; }
}
@container choices (width < 246px) {
  .segments { grid-auto-columns: minmax(0, 1fr); }
  label span { overflow-wrap: anywhere; }
}
@media (prefers-reduced-motion: reduce) { label { transition: none; } }
</style>
