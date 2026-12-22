<script setup lang="ts">
import { computed, ref, shallowRef } from "vue";
import { glyph } from "../../capture/glyphs";
import {
  defaultLayout, isSupported, loadLayout, saveLayout, toolbarItem,
  type ToolbarGroup, type ToolbarKey, type ToolbarLayout,
} from "../../capture/toolbarLayout";
import { t } from "../../i18n";
import ToolbarPreview from "./ToolbarPreview.vue";
import { useToolbarDrag, type ToolbarMove } from "./useToolbarDrag";

const props = defineProps<{ scrollArea?: HTMLElement }>();
const preview = ref<HTMLElement>();
const layout = shallowRef(loadLayout());
const failedLayout = shallowRef<ToolbarLayout>();
const groups = ["markup", "actions"] as const;
const steps = [
  { offset: -1, label: "apps.capture.moveUp", icon: glyph.up },
  { offset: 1, label: "apps.capture.moveDown", icon: glyph.down },
] as const;
const lists = computed(() => groups.map(group => {
  const rows = layout.value[group].filter(entry => isSupported(entry.key))
    .map(({ key, visible }) => ({ ...toolbarItem(key), visible }));
  return { group, rows, count: rows.filter(row => row.visible).length };
}));

function persist(next: ToolbarLayout) {
  try {
    saveLayout(next);
    layout.value = next;
    failedLayout.value = undefined;
  } catch {
    // The live dock reads storage. Never show an unsaved change as applied.
    failedLayout.value = next;
  }
}

function toggle(group: ToolbarGroup, key: ToolbarKey) {
  const entries = layout.value[group].map(entry => entry.key === key ? { key, visible: !entry.visible } : entry);
  persist({ ...layout.value, [group]: entries });
}

function reordered({ group, from, to }: ToolbarMove): ToolbarLayout {
  const entries = layout.value[group];
  const available = entries.filter(entry => isSupported(entry.key));
  if (from === to || !available[from] || !available[to]) return layout.value;
  const [moved] = available.splice(from, 1);
  available.splice(to, 0, moved);
  // Preserve unavailable tools and their positions when editing on another OS.
  let index = 0;
  return { ...layout.value, [group]: entries.map(entry => isSupported(entry.key) ? available[index++] : entry) };
}

const previewBottom = () => preview.value?.getBoundingClientRect().bottom ?? 0;
const { drag, start, move, drop, cancelDrag } = useToolbarDrag(
  () => props.scrollArea, previewBottom, change => persist(reordered(change)),
);
const previewLayout = computed(() => drag.value ? reordered(drag.value) : layout.value);

function revealFocusedRow(event: FocusEvent) {
  // Shift+Tab can move focus underneath the sticky, variable-height preview.
  const row = (event.target as HTMLElement).closest("li");
  if (!props.scrollArea || !row) return;
  const offset = row.getBoundingClientRect().top - previewBottom();
  if (offset < 0) props.scrollArea.scrollTop += offset;
}

defineExpose({ cancelDrag });
</script>

<template>
  <section class="toolbar-editor">
    <div class="toolbar-heading">
      <h3 id="capture-toolbar">{{ t("apps.capture.toolbar") }}</h3>
      <button type="button" class="reset" @click="persist(defaultLayout())">
        <glyph.reset :size="14" />{{ t("apps.capture.reset") }}
      </button>
    </div>
    <div ref="preview" class="preview">
      <ToolbarPreview :layout="previewLayout" />
      <div v-if="failedLayout" class="storage-error" role="alert">
        {{ t("apps.capture.saveFailed") }}
        <button type="button" @click="persist(failedLayout)">{{ t("settings.retry") }}</button>
      </div>
    </div>
    <div class="groups" @focusin="revealFocusedRow">
      <section v-for="{ group, rows, count } in lists" :key="group" class="group">
        <h4 :id="`capture-${group}`">
          {{ t(group === 'markup' ? 'apps.capture.markup' : 'apps.capture.actions') }}
          <span>{{ count }} / {{ rows.length }}</span>
        </h4>
        <ol
          :aria-labelledby="`capture-${group}`" :class="{ grabbing: drag?.group === group }"
          @pointermove="move" @pointerup="drop" @pointercancel="cancelDrag" @lostpointercapture="cancelDrag"
        >
          <li
            v-for="(tool, index) in rows" :key="tool.key"
            :class="{
              muted: !tool.visible,
              source: drag?.group === group && drag.from === index,
              before: drag?.group === group && drag.to === index && drag.from > index,
              after: drag?.group === group && drag.to === index && drag.from < index,
            }"
          >
            <span class="handle" data-tooltip-overflow=".name" @pointerdown.prevent="start($event, group, index)">
              <glyph.grip class="grip" :size="14" />
              <component :is="tool.icon" class="tool-icon" :size="18" />
              <span class="name">{{ tool.name }}</span>
            </span>
            <button
              v-for="{ offset, label, icon } in steps" :key="offset"
              type="button" class="step" :disabled="!rows[index + offset]"
              :aria-label="`${t(label)} · ${tool.name}`" :data-tooltip="t(label)"
              @click="persist(reordered({ group, from: index, to: index + offset }))"
            >
              <component :is="icon" :size="16" />
            </button>
            <button
              type="button" class="visibility" :aria-pressed="tool.visible" :aria-label="tool.name"
              :data-tooltip="t(tool.visible ? 'apps.capture.hide' : 'apps.capture.show')" @click="toggle(group, tool.key)"
            >
              <component :is="tool.visible ? glyph.eye : glyph.eyeOff" :size="16" />
            </button>
          </li>
        </ol>
      </section>
    </div>
  </section>
</template>

<style scoped>
.toolbar-editor { container-type: inline-size; }
.toolbar-heading, h4, li, .handle, button, .storage-error { display: flex; align-items: center; }
.toolbar-heading, h4 { justify-content: space-between; gap: 6px; font-weight: 600; }
.toolbar-heading { padding-top: 8px; }
button {
  justify-content: center;
  min-height: 26px;
  border-radius: 5px;
  color: #64748b;
  transition: background-color 160ms, color 160ms;
}
button:enabled:hover { background: #e5efff; color: #1d4ed8; }
button:disabled { color: #cbd5e1; cursor: default; }
button:focus-visible { outline-offset: -1px; }
.reset { gap: 5px; padding-inline: 6px; font-size: 12px; font-weight: 500; }
.preview { position: sticky; top: 0; z-index: 1; padding-block: 8px 12px; background: #fff; }
.storage-error { flex-wrap: wrap; gap: 4px; margin-top: 6px; font-size: 12px; color: #b91c1c; }
.storage-error button { padding-inline: 6px; color: #1d4ed8; }
.groups { display: grid; gap: 12px; }
.group { min-width: 0; }
h4 { padding: 6px 8px; color: #475569; background: #f5f7fa; border-radius: 5px; font-size: 12px; }
h4 span { color: #64748b; font-weight: 500; font-variant-numeric: tabular-nums; }
ol { margin-top: 4px; }
li { position: relative; min-height: 36px; border-radius: 6px; padding-inline: 3px; }
li:hover, li:focus-within { background: #f5f8fc; }
.handle { min-width: 0; flex: 1; gap: 7px; min-height: 36px; cursor: grab; user-select: none; touch-action: none; }
.handle :deep(svg) { flex: none; }
.grip { color: #b0bdcd; }
.tool-icon { color: #566270; }
.muted .tool-icon { opacity: .7; }
.source .tool-icon { color: inherit; }
.name { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.step { width: 25px; }
.visibility { width: 28px; margin-left: 3px; color: #2563eb; }
.muted .handle, .muted .visibility { color: #64748b; }
.grabbing { cursor: grabbing; }
.grabbing li { pointer-events: none; }
.source { background: #eaf2ff; color: #1d4ed8; }
.before::before, .after::after { content: ""; position: absolute; inset-inline: 3px; height: 2px; background: #2563eb; }
.before::before { top: -1px; }
.after::after { bottom: -1px; }
@container (min-width: 480px) {
  .groups { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 18px; }
}
@media (hover: hover) {
  li:not(:hover):not(:focus-within) .step { opacity: 0; }
}
</style>
