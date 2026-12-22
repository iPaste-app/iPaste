<script setup lang="ts">
import { computed, onMounted, watch } from "vue";
import type { AnnotationTool } from "../annotations/types";
import { toolbarItem, type ToolbarAction } from "../toolbarLayout";
import { divider, nextItem, toolColumns } from "./layout";
import type { OpenPopup } from "./useToolbarPopup";

const props = defineProps<{
  id: string;
  menu: OpenPopup;
  tools: AnnotationTool[];
  actions: ToolbarAction[];
  tool: AnnotationTool;
  width: number;
}>();
const emit = defineEmits<{ tool: [key: AnnotationTool]; action: [key: ToolbarAction] }>();
const palette = computed(() => props.menu.kind === "tools");
const keys = computed(() => palette.value ? props.tools : props.actions);
const columns = computed(() => palette.value ? toolColumns(keys.value.length, props.width) : 1);
const toolItems = computed(() => props.tools.map(toolbarItem));
const actionItems = computed(() => props.actions.map(toolbarItem));

const buttons: (HTMLButtonElement | null)[] = [];
function focus(index: number) {
  const button = buttons[index];
  if (!button) return;
  button.focus({ preventScroll: true });
  // Scroll only the fixed popup, never the transformed virtual desktop behind it.
  const panel = button.offsetParent;
  if (!panel) return;
  const top = button.offsetTop - 4, bottom = button.offsetTop + button.offsetHeight + 4;
  if (top < panel.scrollTop) panel.scrollTop = top;
  else if (bottom > panel.scrollTop + panel.clientHeight) panel.scrollTop = bottom - panel.clientHeight;
}
function enter() {
  const current = palette.value ? props.tools.indexOf(props.tool) : -1;
  if (props.menu.edge === "last") focus(keys.value.length - 1);
  else focus(props.menu.edge === "first" ? 0 : Math.max(0, current));
}
onMounted(enter);
watch(() => keys.value.join(), enter, { flush: "post" });
function navigate(event: KeyboardEvent) {
  if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return;
  const index = buttons.indexOf(event.target as HTMLButtonElement);
  if (index < 0) return;
  const next = nextItem(event.key, index, keys.value.length, columns.value);
  if (next === undefined) return;
  event.preventDefault();
  event.stopPropagation();
  focus(next);
}
</script>

<template>
  <div :id="id" role="menu" :aria-labelledby="`${id}-${menu.kind}`" :class="palette ? 'tool-palette shot-strip' : 'action-list'"
    :style="{ '--columns': columns }" @keydown="navigate" @pointerdown.stop @wheel.stop>
    <template v-if="palette">
      <button v-for="(item, index) in toolItems" :key="item.key" :ref="el => buttons[index] = el as HTMLButtonElement | null"
        type="button" tabindex="-1" role="menuitemradio" :aria-label="item.name" :aria-checked="item.key === tool"
        class="shot-button" :class="{ chosen: item.key === tool }" :data-tooltip="item.name" @click="emit('tool', item.key)">
        <component :is="item.icon" :size="20" />
      </button>
    </template>
    <template v-else>
      <button v-for="(item, index) in actionItems" :key="item.key" :ref="el => buttons[index] = el as HTMLButtonElement | null"
        type="button" tabindex="-1" role="menuitem" :aria-label="item.name" :class="{ divider: divider(actions, index) }"
        @click="emit('action', item.key)">
        <component :is="item.icon" :size="18" />
        <span>{{ item.name }}</span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.tool-palette, .action-list {
  display: grid;
  grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
  max-width: 100%;
}
.tool-palette { gap: 2px; }
.tool-palette .shot-button { min-width: 0; max-width: 100%; }
.action-list { width: 190px; row-gap: 1px; padding: 6px; }
.action-list button {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
  min-height: 31px;
  padding: 5px 10px;
  gap: 10px;
  color: var(--shot-text);
  font-size: 12.5px;
  font-weight: 500;
  line-height: 1.3;
  text-align: left;
  overflow-wrap: anywhere;
  border-radius: 8px;
  transition: background-color 120ms, color 120ms;
}
.action-list svg { color: var(--shot-icon); }
.divider { margin-top: 7px; }
.divider::before {
  content: "";
  position: absolute;
  inset: -4px 9px auto;
  height: 1px;
  background: var(--shot-border);
}
@media (hover: hover) and (pointer: fine) {
  .action-list button:hover { background: var(--shot-hover); }
  .action-list button:hover svg { color: var(--shot-key); }
}
button:focus-visible { outline: 2px solid var(--shot-key); }
.action-list button:active { color: var(--shot-key); background: var(--shot-active); }
.action-list button:active svg { color: inherit; }
@media (prefers-reduced-motion: reduce) { .action-list button { transition: none; } }
</style>
