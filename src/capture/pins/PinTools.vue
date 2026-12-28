<script setup lang="ts">
import { computed } from "vue";
import { desktopPlatform } from "../../lib/platform";
import { glyph } from "../glyphs";
import { controlGlyph } from "../controls/glyphs";
import ShotSlider from "../controls/ShotSlider.vue";
import { tr } from "../text";
import ShotButton from "../ShotButton.vue";
import type { Shelf } from "./pinLayout";

export type PinAction = "copy" | "save" | "edit" | "ocr" | "lock" | "clickThrough" | "close"
  | "hideAll" | "showAll" | "closeAll";

const props = defineProps<{
  expanded: boolean;
  shelf?: Shelf;
  anchor: { x: number; y: number };
  locked: boolean;
  scale: number;
}>();
const opacity = defineModel<number>("opacity", { required: true });
const emit = defineEmits<{
  menu: [event: MouseEvent];
  action: [action: PinAction];
  zoom: [scale: number];
}>();

const actions = computed(() => [
  { id: "edit", icon: glyph.pen, label: tr("裁剪与标注", "Crop and annotate") },
  { id: "copy", icon: controlGlyph.copy, label: tr("复制", "Copy") },
  { id: "save", icon: glyph.save, label: tr("保存", "Save") },
  ...(desktopPlatform().supportsImageOcr ? [{ id: "ocr" as const, icon: glyph.ocr, label: tr("提取文字", "Extract text") }] : []),
  { id: "lock", icon: props.locked ? controlGlyph.lock : controlGlyph.unlock,
    label: props.locked ? tr("解锁", "Unlock") : tr("锁定位置和缩放", "Lock position and zoom") },
] as const);
const menu = computed(() => [
  { id: "clickThrough", icon: controlGlyph.clickThrough, label: tr("鼠标穿透", "Click-through") },
  { id: "hideAll", icon: glyph.eyeOff, label: tr("隐藏全部钉图", "Hide all pins") },
  { id: "showAll", icon: glyph.eye, label: tr("显示全部钉图", "Show all pins") },
  { id: "closeAll", icon: glyph.close, label: tr("关闭全部钉图", "Close all pins") },
] as const);
const menuLabel = computed(() => props.expanded ? tr("收起", "Collapse") : tr("更多操作", "More actions"));
const toolsStyle = computed(() => {
  if (props.expanded) return { "--x": `${props.anchor.x}px`, "--y": `${props.anchor.y}px` };
  if (props.shelf) return { top: props.shelf.top, left: props.shelf.left };
});
</script>

<template>
  <div
    class="pin-tools shot-shell" :class="{ expanded, shelf: !!shelf, vertical: shelf?.vertical }"
    role="toolbar" :aria-label="tr('钉图工具', 'Pin controls')" :aria-orientation="shelf?.vertical ? 'vertical' : 'horizontal'"
    :style="toolsStyle"
    @contextmenu.prevent.stop="emit('menu', $event)" @dblclick.stop
  >
    <!-- The native shelf is clipped to the strip and the image. On a regular
         pin, a sideways tooltip would cover the neighboring buttons. -->
    <div class="tools-row" :data-tooltip-placement="shelf ? 'none' : 'vertical'">
      <ShotButton
        v-for="item in actions" :key="item.id" :class="item.id" compact
        :icon="item.icon" :label="item.label" :active="item.id === 'lock' ? locked : undefined"
        @click="emit('action', item.id)"
      />
      <ShotButton compact :icon="glyph.more" :label="menuLabel" :aria-expanded="expanded"
        :active="expanded" @click="emit('menu', $event)" />
      <ShotButton compact class="close" :icon="glyph.close" :label="tr('关闭钉图', 'Close pin')" @click="emit('action', 'close')" />
    </div>
    <template v-if="expanded">
      <div class="controls">
        <label class="line">
          <controlGlyph.opacity /> {{ tr('不透明度', 'Opacity') }}
          <ShotSlider v-model="opacity" :label="tr('不透明度', 'Opacity')" unit="%" :min="10" :max="100" />
          <output>{{ opacity }}%</output>
        </label>
        <div class="line">
          <glyph.magnifier /><span class="zoom-label">{{ tr('缩放', 'Zoom') }}</span>
          <ShotButton compact :icon="glyph.minus" :disabled="locked" :label="tr('缩小', 'Zoom out')" @click="emit('zoom', scale / 1.2)" />
          <button :disabled="locked" class="ratio shot-button compact" :data-tooltip="tr('还原原始尺寸', 'Actual size')" @click="emit('zoom', 1)">
            {{ Math.round(scale * 100) }}%
          </button>
          <ShotButton compact :icon="glyph.plus" :disabled="locked" :label="tr('放大', 'Zoom in')" @click="emit('zoom', scale * 1.2)" />
        </div>
      </div>
      <ShotButton v-for="item in menu" :key="item.id" compact class="menu-item" :class="item.id"
        :label="item.label" :icon="item.icon"
        :data-tooltip="item.id === 'clickThrough' ? tr('从托盘的「钉图」菜单恢复', 'Restore from Pinned images in the tray') : undefined"
        @click="emit('action', item.id)">
        {{ item.label }}
      </ShotButton>
    </template>
  </div>
</template>

<style scoped>
.pin-tools {
  position: absolute;
  inset: 6px 6px auto auto;
  padding: 3px;
  font-variant-numeric: tabular-nums;
}
.pin-tools:not(.expanded, .shelf) {
  opacity: 0;
  pointer-events: none;
  transition: opacity 100ms;
}
.pin-tools:not(.expanded):is(:has(:focus-visible), .pin:hover > *) {
  opacity: 1;
  pointer-events: auto;
}
.shelf {
  inset: auto;
  width: max-content;
  border-radius: 8px;
  box-shadow: 0 0 0 1px rgb(15 23 42 / .12), 0 2px 5px rgb(15 23 42 / .14);
}
.shelf.vertical .tools-row { flex-direction: column; }
.shelf :is(.edit, .save, .ocr, .lock) { display: none; }
.expanded {
  width: min(224px, 100vw - 12px);
  max-height: calc(100vh - 12px);
  overflow: auto;
  inset: clamp(6px, var(--y), 100vh - 250px) auto auto clamp(6px, var(--x), 100vw - 230px);
  padding: 5px;
}
.tools-row, .line {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.tools-row .shot-button {
  width: 28px;
  height: 28px;
}
button.close:hover, button.closeAll:hover { color: #be123c; background: #ffe4e6; }
svg { width: 15px; height: 15px; color: var(--shot-icon); flex: none; }
.controls {
  margin-block: 4px;
  padding: 4px 8px;
  border-block: 1px solid var(--shot-border);
}
.line { height: 31px; gap: 6px; }
.line .shot-slider { flex: 1; }
.line output { width: 35px; text-align: right; }
.zoom-label { margin-right: auto; }
.ratio { width: 46px; font-weight: 600; }
button.menu-item { width: 100%; justify-content: flex-start; gap: 9px; padding: 0 9px; height: 30px; }
.menu-item.hideAll { border-top: 1px solid var(--shot-border); border-radius: 0; }
@media (max-width: 222px) {
  .pin-tools:not(.expanded) :is(.edit, .save, .ocr, .lock) { display: none; }
}
@media (width < 102px), (height < 52px) {
  /* Don't obscure a tiny crop during the short dwell before its shelf opens. */
  .pin-tools:not(.expanded, .shelf, :has(:focus-visible)) { visibility: hidden; }
}
</style>
