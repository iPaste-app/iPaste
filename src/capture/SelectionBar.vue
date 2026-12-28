<script setup lang="ts">
import { computed, ref } from "vue";
import type { ColorFormat } from "./color";
import type { SelectionMode } from "./frame";
import type { Rect } from "./geometry";
import { glyph } from "./glyphs";
import ShotButton from "./ShotButton.vue";
import { tr } from "./text";

const props = defineProps<{
  monitor: Rect; mode: SelectionMode; format: ColorFormat; count: number; hasLast: boolean; multiple: boolean; cursor: boolean;
}>();
const emit = defineEmits<{
  mode: [mode: SelectionMode]; format: [format: ColorFormat]; screen: [all: boolean]; last: []; retake: [delay: number, cursor: boolean];
  undo: []; done: []; close: [];
}>();
type Menu = "screen" | "timer" | "color";
const popover = ref<Menu | null>(null);
const include = ref(props.cursor);
const kinds = [
  { id: "region", icon: glyph.region, label: tr("区域截图", "Region") },
  { id: "lasso", icon: glyph.lasso, label: tr("自由形状", "Freeform") },
  { id: "multi", icon: glyph.multi, label: tr("多区域截图", "Multiple regions") },
  { id: "picker", icon: glyph.picker, label: tr("取色", "Pick color") },
] as const;
const formats: ColorFormat[] = ["HEX", "RGB", "HSL"];
const position = computed(() => ({
  left: `${props.monitor.x + props.monitor.width / 2}px`,
  top: `${props.monitor.y + props.monitor.height - 26}px`,
  maxWidth: `${props.monitor.width - 20}px`,
}));
function toggle(name: Menu) { popover.value = popover.value === name ? null : name; }
</script>

<template>
  <div class="start-bar" :style="position" @contextmenu.prevent="popover = null">
    <div v-if="popover === 'timer'" class="shot-shell time-menu">
      <label>
        <glyph.pointer :size="18" /> {{ tr('包含鼠标指针', 'Include pointer') }}
        <input v-model="include" type="checkbox" role="switch" />
      </label>
      <div class="timings">
        <ShotButton :icon="glyph.retake" :label="tr('立即重截', 'Retake now')" @click="popover = null; emit('retake', 0, include)" />
        <button v-for="time in [3, 5, 10]" :key="time" type="button" @click="popover = null; emit('retake', time, include)">{{ time }} s</button>
      </div>
    </div>
    <div v-else-if="popover === 'screen'" class="shot-shell shot-menu screen-menu">
      <ShotButton :icon="glyph.screen" :label="tr('当前屏幕', 'Current display')" @click="emit('screen', false)">{{ tr('当前屏幕', 'Current display') }}</ShotButton>
      <ShotButton :icon="glyph.screens" :label="tr('所有屏幕', 'All displays')" @click="emit('screen', true)">{{ tr('所有屏幕', 'All displays') }}</ShotButton>
    </div>
    <div v-else-if="popover === 'color'" class="shot-shell formats">
      <button v-for="key in formats" :key="key" type="button" class="shot-button" :class="{ chosen: format === key }" :aria-pressed="format === key"
        @click="emit('format', key); popover = null">{{ key }}</button>
    </div>
    <div class="shot-shell shot-strip tools" :class="{ narrow: monitor.width < 350 }" role="toolbar" :aria-label="tr('截图方式', 'Capture mode')">
      <template v-if="count">
        <output class="count" :aria-label="tr(`已选 ${count} 个区域`, `${count} selected`)"><component :is="glyph.multi" :size="18" />{{ count }}</output>
        <span class="shot-divider" />
        <ShotButton :icon="glyph.undo" :label="tr('移除最后一个区域', 'Remove last region')" aria-keyshortcuts="Control+Z Meta+Z" @click="emit('undo')" />
      </template>
      <template v-else>
        <div class="shot-cluster">
          <ShotButton v-for="kind in kinds" :key="kind.id" :icon="kind.icon" :active="mode === kind.id" :label="kind.label" @click="popover = null; emit('mode', kind.id)" />
        </div>
        <span class="shot-divider" />
        <ShotButton v-if="mode === 'picker'" :icon="glyph.palette" :active="popover === 'color'" :label="tr('取色格式', 'Color format')" @click="toggle('color')" />
        <div v-else class="shot-cluster">
          <ShotButton :icon="glyph.screen" :active="popover === 'screen'" :label="tr('全屏截图', 'Full screen')" @click="multiple ? toggle('screen') : emit('screen', false)" />
          <ShotButton v-if="hasLast" :icon="glyph.history" :label="tr('上次区域', 'Last region')" @click="emit('last')" />
          <ShotButton :icon="glyph.timer" :active="popover === 'timer'" :label="tr('延时截图与光标', 'Timer and pointer')" @click="toggle('timer')" />
        </div>
      </template>
      <span class="shot-divider" />
      <div class="shot-cluster">
        <ShotButton :icon="glyph.close" class="shot-cancel" :label="tr('取消截图', 'Cancel capture')" @click="emit('close')" />
        <ShotButton v-if="count" :icon="glyph.check" primary :label="tr('合并选区', 'Combine regions')" @click="emit('done')" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.start-bar { position: fixed; z-index: 6; transform: translate(-50%, -100%); line-height: 1.45; }
.tools { vertical-align: middle; }
.narrow :deep(.shot-button) { min-width: 27px; width: 27px; }
.narrow .shot-divider { margin-inline: 4px; }
.count { display: flex; align-items: center; gap: 8px; padding: 0 8px; color: var(--shot-key); font-weight: 650; font-variant-numeric: tabular-nums; }
.screen-menu, .time-menu, .formats { position: absolute; bottom: calc(100% + 8px); right: 0; }
.formats { display: flex; gap: 3px; padding: 5px; }
.time-menu { width: 212px; padding: 12px; }
.time-menu label { display: flex; align-items: center; gap: 7px; cursor: pointer; }
.time-menu label svg { color: var(--shot-icon); }
.time-menu input { appearance: none; margin-left: auto; width: 27px; height: 16px; border-radius: 12px; background: var(--shot-muted); cursor: pointer; }
.time-menu input::after { content: ""; display: block; width: 12px; height: 12px; background: #fff; margin: 2px; border-radius: 50%; }
.time-menu input:checked { background: #2869ed; }
.time-menu input:checked::after { transform: translateX(11px); }
.timings { margin-top: 12px; display: flex; gap: 4px; font-variant-numeric: tabular-nums; }
.timings button { flex: 1; padding-block: 6px; border-radius: 6px; background: var(--shot-hover); }
.timings button:hover { color: var(--shot-key); background: var(--shot-active); }
</style>
