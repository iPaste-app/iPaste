<script setup lang="ts">
import { computed } from "vue";
import { glyph } from "../../capture/glyphs";
import { fitToolbar, toolbarItem, type ToolbarLayout } from "../../capture/toolbarLayout";

const props = defineProps<{ layout: ToolbarLayout }>();
// Show all requested icons here. Only the live toolbar needs to collapse items
// based on the actual destination monitor's available width.
const groups = computed(() => fitToolbar(props.layout, Infinity, false));
</script>

<template>
  <div class="dock-preview shot-palette" role="img" aria-labelledby="capture-toolbar">
    <div class="row">
      <span class="grip"><glyph.grip :size="16" /></span>
      <span v-for="tool in groups.shown.map(toolbarItem)" :key="tool.key" :data-tooltip="tool.name" :class="{ active: tool.key === 'none' }">
        <component :is="tool.icon" :size="20" />
      </span>
      <span v-if="groups.extraTools.length">
        <component :is="groups.shown.length ? glyph.down : glyph.pen" />
      </span>
    </div>
    <div class="row">
      <div class="pair history">
        <span><glyph.undo /></span>
        <span><glyph.redo /></span>
      </div>
      <span v-for="tool in groups.buttons.map(toolbarItem)" :key="tool.key" :data-tooltip="tool.name">
        <component :is="tool.icon" :size="20" />
      </span>
      <span v-if="groups.more.length"><glyph.more /></span>
      <div class="pair">
        <span><glyph.close /></span>
        <span class="finish"><glyph.check /></span>
      </div>
    </div>
  </div>
</template>

<style src="../../capture/capture.css"></style>
<style scoped>
.dock-preview, .row, .pair { display: flex; align-items: center; gap: 2px; }
.dock-preview, .row { flex-wrap: wrap; justify-content: center; max-width: 100%; }
.dock-preview {
  --cell: 34px;
  width: fit-content;
  margin-inline: auto;
  padding: 6px;
  row-gap: 4px;
  border: 1px solid var(--shot-border);
  border-radius: 12px;
  background: var(--shot-panel);
  color: var(--shot-icon);
  box-shadow: 0 2px 6px #0f172a0a, 0 4px 14px #0f172a08;
}
span { display: grid; place-items: center; width: var(--cell); height: var(--cell); border-radius: 8px; }
.grip { width: 16px; color: var(--shot-muted); opacity: .65; }
.pair::before, .history::after { content: ""; width: 1px; height: 19px; background: var(--shot-border); margin-inline: 5px; }
.history span { opacity: var(--shot-disabled); }
.active { color: var(--shot-key); background: var(--shot-active); }
.finish { color: white; background: var(--shot-primary); }
@container (max-width: 432px) {
  .dock-preview { --cell: 27px; }
  .row :deep(svg[width="20"]) { width: 18px; height: 18px; }
  .pair::before, .history::after { margin-inline: 2px; }
}
</style>
