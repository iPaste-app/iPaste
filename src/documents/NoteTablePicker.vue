<script setup lang="ts">
import { onMounted, ref, useId } from "vue";
import { d, tableSize } from "./labels";
import type { TableSize } from "./tableTools";

const emit = defineEmits<{ insert: [size: TableSize] }>();
const maxRows = 6, maxCols = 10;
const rows = ref(3), cols = ref(3), withHeaderRow = ref(true);
const grid = ref<HTMLElement>();
const id = useId();

onMounted(() => grid.value?.focus({ preventScroll: true }));

function preview(row: number, col: number) {
  rows.value = row;
  cols.value = col;
}
function insert(row: number, col: number) {
  emit("insert", { rows: row, cols: col, withHeaderRow: withHeaderRow.value });
}
function navigate(event: KeyboardEvent) {
  const { key } = event;
  switch (key) {
    case "ArrowUp": rows.value = Math.max(1, rows.value - 1); break;
    case "ArrowDown": rows.value = Math.min(maxRows, rows.value + 1); break;
    case "ArrowLeft": cols.value = Math.max(1, cols.value - 1); break;
    case "ArrowRight": cols.value = Math.min(maxCols, cols.value + 1); break;
    case "Home": cols.value = 1; break;
    case "End": cols.value = maxCols; break;
    case "Enter":
    case " ": insert(rows.value, cols.value); break;
    default: return;
  }
  event.preventDefault();
}
</script>

<template>
  <div class="table-picker">
    <div class="dimensions">
      <output>{{ tableSize(rows, cols) }}</output>
      <label><input v-model="withHeaderRow" type="checkbox" />{{ d("headerRow") }}</label>
    </div>
    <div
      ref="grid" role="grid" tabindex="0" aria-multiselectable="true" :aria-label="d('insertTable')"
      :aria-activedescendant="`${id}-${rows}-${cols}`" @keydown="navigate"
    >
      <div v-for="row in maxRows" :key="row" role="row">
        <span
          v-for="col in maxCols" :id="`${id}-${row}-${col}`" :key="col" role="gridcell"
          :aria-label="tableSize(row, col)" :aria-selected="row <= rows && col <= cols"
          :class="{ header: row === 1 && withHeaderRow, corner: row === rows && col === cols }"
          @pointerenter="preview(row, col)" @mousedown.prevent @click="insert(row, col)"
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.table-picker {
  width: max-content;
  padding: 3px;
  font-size: 12px;
  user-select: none;
}
.dimensions, label, [role="row"] {
  display: flex;
  align-items: center;
}
.dimensions {
  justify-content: space-between;
  margin: 0 2px 5px;
}
output {
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--ink);
}
label {
  gap: 5px;
  cursor: pointer;
}
.table-picker input {
  cursor: pointer;
  accent-color: var(--theme-accent);
}
.table-picker input[type="checkbox"]:focus-visible {
  outline: 2px solid var(--theme-accent);
  outline-offset: 2px;
}
[role="grid"] {
  outline: none;
}
[role="gridcell"] {
  padding: 1.5px;
  cursor: pointer;
}
[role="gridcell"]::before {
  content: "";
  display: block;
  width: 19px;
  height: clamp(12px, (100dvh - 170px) / 6, 19px);
  border: 1px solid #cbd5e1;
  border-radius: 3px;
}
[aria-selected="true"]::before {
  border-color: var(--theme-accent);
  background: var(--field-focus);
}
.header[aria-selected="true"]::before {
  background: var(--theme-accent-border);
}
[role="grid"]:focus-visible .corner::before {
  box-shadow: inset 0 0 0 1px var(--theme-accent);
}
</style>
