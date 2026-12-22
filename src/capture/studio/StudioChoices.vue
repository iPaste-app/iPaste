<script setup lang="ts" generic="T extends string | boolean">
import type { Component } from "vue";

defineProps<{
  label: string;
  items: ReadonlyArray<readonly [T, string, Component?]>;
  iconsOnly?: boolean;
}>();
const selected = defineModel<T>({ required: true });
</script>

<template>
  <div class="choices" role="group" :aria-label="label">
    <button
      v-for="[value, name, icon] of items" :key="String(value)" type="button" :aria-label="name"
      :data-tooltip="iconsOnly ? name : undefined" :aria-pressed="value === selected" @click="selected = value"
    >
      <component :is="icon" v-if="icon" :size="16" />
      <span v-if="!iconsOnly">{{ name }}</span>
    </button>
  </div>
</template>

<style scoped>
.choices {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(0, 1fr);
  min-width: 0;
  padding: 3px;
  gap: 2px;
  background: var(--shot-hover);
  border-radius: 8px;
}
button {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 4px;
  min-width: 0;
  min-height: 25px;
  padding: 3px 1px;
  color: var(--shot-icon);
  border-radius: 6px;
  font-weight: 500;
  line-height: 1.35;
  overflow-wrap: anywhere;
  transition: color 140ms, background-color 140ms;
}
button:hover { color: var(--shot-key); }
button[aria-pressed=true] {
  color: var(--shot-key);
  background: var(--shot-panel);
  box-shadow: 0 1px 4px #1626481a, 0 0 0 1px #364e780a;
  font-weight: 600;
}
@media (prefers-reduced-motion: reduce) { button { transition: none; } }
</style>
