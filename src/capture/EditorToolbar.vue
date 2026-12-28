<script setup lang="ts">
import { computed, onMounted, onUnmounted, shallowRef, watch } from "vue";
import AnnotationOptions from "./annotations/AnnotationOptions.vue";
import type { AnnotationChange, AnnotationLayerApi, AnnotationTool } from "./annotations/types";
import type { EditorAction } from "./frame";
import type { Rect } from "./geometry";
import { glyph } from "./glyphs";
import ToolbarPopup from "./popup/ToolbarPopup.vue";
import { useToolbarPopup, type OpenPopup } from "./popup/useToolbarPopup";
import ShotButton from "./ShotButton.vue";
import { dockMinWidth, fitToolbar, layoutStorage, loadLayout, toolbarItem, type ToolbarAction } from "./toolbarLayout";
import { tr } from "./text";
import { useToolbarPosition } from "./useToolbarPosition";

const props = defineProps<{
  box: Rect; monitor: Rect; zoom: number; edited: boolean; state: AnnotationChange; layer: AnnotationLayerApi | null; tool: AnnotationTool;
}>();
const emit = defineEmits<{ action: [EditorAction]; tool: [AnnotationTool]; size: [] }>();
const menu = shallowRef<OpenPopup>();
const {
  main, popup, dock, popupStyle, needsToggle, manual, grab, startDrag, move,
} = useToolbarPosition(props, menu);
const { id, trigger, close, dockPress, dismiss } = useToolbarPopup(menu, main, popup);
// Show each tool's presets immediately, even when the crop fills the display.
// A canvas press can fold an overlapping panel; menus only replace it temporarily.
const hideOverlay = shallowRef(false);
const folded = computed(() => !menu.value && needsToggle.value && hideOverlay.value);
const expanded = computed(() => !menu.value && !folded.value);
function collapseOptions() {
  hideOverlay.value = true;
}
function toggleOptions() {
  hideOverlay.value = expanded.value;
  close(false);
}
watch(() => props.tool, () => { hideOverlay.value = false; });
defineExpose({ interacting: computed(() => Boolean(menu.value || grab.value)), collapseOptions });
const layout = shallowRef(loadLayout());
function reload(event: StorageEvent) {
  if (event.key && event.key !== layoutStorage) return;
  close(false);
  layout.value = loadLayout();
}
onMounted(() => window.addEventListener("storage", reload));
onUnmounted(() => window.removeEventListener("storage", reload));
const groups = computed(() => fitToolbar(layout.value, props.monitor.width, props.edited));
const visibleTools = computed(() => groups.value.shown.map(toolbarItem));
const quickActions = computed(() => groups.value.buttons.map(toolbarItem));
const toolLabel = computed(() => visibleTools.value.length ? tr("更多标注工具", "More annotation tools") : tr("全部标注工具", "All annotation tools"));
watch(groups, ({ extraTools, more }) => {
  if (menu.value && !(menu.value.kind === "tools" ? extraTools : more).length) close(false);
});
const selectedExtra = computed(() => props.tool !== "none" && !groups.value.shown.includes(props.tool));
const overflowIcon = computed(() => selectedExtra.value ? toolbarItem(props.tool).icon : visibleTools.value.length ? glyph.down : glyph.pen);
function choose(key: AnnotationTool) {
  close();
  emit("tool", key === props.tool ? "none" : key);
}
function act(key: ToolbarAction) {
  close();
  if (key === "size") emit("size");
  else emit("action", key);
}
</script>

<template>
  <div v-if="menu" class="dismiss" @pointerdown.stop.prevent="$event.button !== 2 && close(false)" @contextmenu="dismiss" @wheel.stop.prevent />
  <div ref="main" class="dock shot-shell shot-strip" :class="{ narrow: monitor.width < dockMinWidth, collapsible: needsToggle }" :style="dock"
    role="toolbar" :aria-label="tr('标注', 'Annotate')" @pointerdown.capture="dockPress" @contextmenu="dismiss">
    <button type="button" class="grip" :aria-label="tr('移动工具栏', 'Move toolbar')" @pointerdown="startDrag" @pointermove="move" @lostpointercapture="grab = undefined" @dblclick="manual = undefined">
      <component :is="glyph.grip" :size="16" />
    </button>
    <div class="shot-cluster" role="group" :aria-label="tr('标注工具', 'Markup')">
      <ShotButton v-if="needsToggle" :icon="glyph.options" :class="{ chosen: expanded }" data-annotation-style
        :aria-controls="menu ? undefined : `${id}-options`" :aria-expanded="expanded"
        :label="expanded ? tr('收起标注选项', 'Hide annotation options') : tr('展开标注选项', 'Show annotation options')"
        @mousedown.prevent @click="toggleOptions" />
      <ShotButton v-for="item in visibleTools" :key="item.key" :icon="item.icon" :active="item.key === tool" :label="item.name" @click="choose(item.key)" />
      <ShotButton v-if="groups.extraTools.length" v-bind="trigger('tools', toolLabel)" :icon="overflowIcon"
        :class="{ overflow: selectedExtra || !visibleTools.length }" :active="selectedExtra || menu?.kind === 'tools'" />
    </div>
    <span class="shot-divider" />
    <div class="shot-cluster" role="group" :aria-label="tr('编辑历史', 'History')">
      <ShotButton :icon="glyph.undo" :label="tr('撤销', 'Undo')" aria-keyshortcuts="Control+Z Meta+Z"
        :disabled="!state.undo" @click="layer?.undo()" />
      <ShotButton :icon="glyph.redo" :label="tr('重做', 'Redo')" aria-keyshortcuts="Control+Y Control+Shift+Z Meta+Shift+Z"
        :disabled="!state.redo" @click="layer?.redo()" />
    </div>
    <span class="shot-divider" />
    <div class="shot-cluster" role="group" :aria-label="tr('快捷操作', 'Actions')">
      <ShotButton v-for="item in quickActions" :key="item.key" :icon="item.icon" :label="item.name" @click="act(item.key)" />
      <ShotButton v-if="groups.more.length" v-bind="trigger('actions', tr('更多操作', 'More actions'))" :icon="glyph.more" :active="menu?.kind === 'actions'" />
    </div>
    <span class="shot-divider" />
    <div class="shot-cluster finish" role="group" :aria-label="tr('结束截图', 'Finish capture')">
      <ShotButton :icon="glyph.close" class="shot-cancel" :label="tr('取消', 'Cancel')" @click="emit('action', 'exit')" />
      <ShotButton :icon="glyph.check" primary :label="tr('复制并完成', 'Copy and finish')" @click="emit('action', 'copy')" />
    </div>
  </div>
  <div v-if="menu || tool !== 'none'" :key="menu?.kind ?? 'options'" ref="popup" class="shot-shell popup"
    :id="menu ? undefined : `${id}-options`" :class="{ options: !menu, folded }" :inert="folded" :style="popupStyle"
    @contextmenu="dismiss">
    <ToolbarPopup v-if="menu" :id="id" :menu="menu" :tools="groups.extraTools" :actions="groups.more" :tool="tool"
      :width="monitor.width" @tool="choose" @action="act" />
    <AnnotationOptions v-else :layer="layer" :tool="tool" />
  </div>
</template>

<style scoped>
.dock { position: fixed; z-index: 8; min-height: 46px; }
.grip { display: grid; place-items: center; color: var(--shot-muted); cursor: grab; width: 16px; margin-right: 2px; height: 32px; opacity: .65; }
.grip:hover { opacity: 1; }
.grip:active { cursor: grabbing; }
.overflow { position: relative; }
.overflow::after { content: ""; position: absolute; bottom: 4px; right: 4px; border: 2.5px solid; border-color: transparent currentColor currentColor transparent; }
.dismiss { position: fixed; inset: 0; z-index: 7; }
.popup {
  --scroll-thumb: color-mix(in srgb, var(--shot-muted) 30%, transparent);
  --scroll-thumb-hover: color-mix(in srgb, var(--shot-muted) 48%, transparent);
  --scroll-thumb-drag: color-mix(in srgb, var(--shot-muted) 75%, transparent);
  position: fixed;
  z-index: 9;
  width: max-content;
  overflow: auto;
  overscroll-behavior: contain;
}
.popup::-webkit-scrollbar-track { margin-block: 6px; }
.popup::-webkit-scrollbar-thumb { min-height: 26px; border-width: 2px; }
/* Keep the real tool dimensions measurable without a hit target or tab stops. */
.popup.folded { visibility: hidden; }
.narrow .grip { display: none; }
.narrow .shot-divider { margin-inline: 4px; }
.narrow :deep(.shot-button) { width: 30px; }
/* Share the space for the options toggle without moving tools in/out of More. */
.dock:is(.narrow, .collapsible) .shot-cluster,
.dock:is(.narrow, .collapsible) :deep(.shot-button) { min-width: 0; flex-shrink: 1; }
</style>
