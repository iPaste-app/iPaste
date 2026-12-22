<script setup lang="ts">
import { computed } from "vue";
import { glyph } from "../glyphs";
import { controlGlyph } from "../controls/glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import ColorPresets from "./ColorPresets.vue";
import FontPicker from "./FontPicker.vue";
import MarkerPresets from "./MarkerPresets.vue";
import { presetFields } from "./presets";
import SelectionActions from "./SelectionActions.vue";
import SizePresets from "./SizePresets.vue";
import ValueField from "./ValueField.vue";
import type { AnnotationLayerApi, AnnotationTool, Style } from "./types";

const props = defineProps<{ layer: AnnotationLayerApi | null; tool: AnnotationTool }>();
const state = computed(() => props.layer?.inspector);
const has = (field: keyof Style) => state.value?.fields.includes(field) ?? false;
const showNumber = computed(() => state.value?.kind === "number" && state.value.count < 2);
const sizes = computed(() => presetFields.filter(has));
const mosaicModes = computed(() => [
  { key: "pixelate", icon: glyph.mosaic, label: tr("像素化", "Pixelate") },
  { key: "blur", icon: controlGlyph.blur, label: tr("模糊", "Blur") },
  { key: "solid", icon: controlGlyph.fill, label: tr("实色遮挡", "Solid cover") },
] as const);
const toggles = computed(() => ([
  { key: "bold", icon: controlGlyph.bold, label: tr("粗体", "Bold") },
  { key: "italic", icon: controlGlyph.italic, label: tr("斜体", "Italic") },
  { key: "fill", icon: controlGlyph.fill, label: state.value?.kind === "text" ? tr("文字背景", "Text background") : tr("填充", "Fill") },
  { key: "outline", icon: controlGlyph.outline, label: tr("文字描边", "Text outline") },
  { key: "dashed", icon: controlGlyph.dashed, label: tr("虚线", "Dashed stroke") },
  { key: "corner", icon: controlGlyph.corner, label: tr("圆角", "Rounded corners") },
  { key: "elbow", icon: controlGlyph.elbow, label: tr("折线", "Elbow connector") },
  { key: "bothEnds", icon: controlGlyph.bothEnds, label: tr("双向箭头", "Double-headed arrow") },
] as const).filter(toggle => has(toggle.key)));

// Keep the insertion point in a note when clicking a style button, but allow keyboard focus.
function keepCaret(event: MouseEvent) {
  if (document.activeElement?.tagName === "TEXTAREA" && (event.target as Element).closest("button")) {
    event.preventDefault();
  }
}
</script>

<template>
  <div
    v-if="layer && state && tool !== 'none' && state.kind !== 'none'"
    class="annotation-options" role="group" :aria-label="tr('标注选项', 'Annotation options')"
    @wheel.stop @pointerdown.stop @dblclick.stop
  >
    <div v-if="state.fields.length" class="properties" data-annotation-style @mousedown="keepCaret">
      <template v-if="has('mosaicMode')">
        <div class="segments" role="group" :aria-label="tr('遮挡样式', 'Cover style')">
          <ShotButton
            v-for="mode in mosaicModes" :key="mode.key" compact :icon="mode.icon" :label="mode.label"
            :active="state.style.mosaicMode === mode.key" @click="layer.setStyle({ mosaicMode: mode.key })"
          />
        </div>
        <div v-if="has('brush') && tool === 'mosaic'" class="segments">
          <ShotButton compact :icon="controlGlyph.square" :label="tr('区域马赛克', 'Cover area')" :active="!state.style.brush" @click="layer.setStyle({ brush: false })" />
          <ShotButton compact :icon="glyph.pen" :label="tr('马赛克画笔', 'Cover brush')" :active="state.style.brush" @click="layer.setStyle({ brush: true })" />
        </div>
      </template>
      <ColorPresets v-if="has('color')" :value="state.style.color" :marker="has('marker')" @choose="layer.setStyle({ color: $event })" />
      <SizePresets
        v-for="field in sizes" :key="field" class="segments" :field="field" :state="state"
        @choose="layer.setStyle({ [field]: $event })"
      />
      <div v-if="has('round')" class="segments">
        <ShotButton compact :icon="controlGlyph.round" :label="tr('圆形', 'Round')" :active="state.style.round" @click="layer.setStyle({ round: true })" />
        <ShotButton compact :icon="controlGlyph.square" :label="tr('矩形', 'Rectangle')" :active="!state.style.round" @click="layer.setStyle({ round: false })" />
      </div>
      <ValueField
        v-if="showNumber" :label="tr('编号', 'Number')" :data-tooltip="tr('编号', 'Number')"
        :value="state.number" :min="1" :max="9999" @change="layer.setNumber($event)"
      >
        <controlGlyph.hash :size="14" />
      </ValueField>
      <div v-if="toggles.length" class="segments">
        <ShotButton
          v-for="toggle in toggles" :key="toggle.key" compact :icon="toggle.icon" :label="toggle.label"
          :active="state.style[toggle.key]" @click="layer.setStyle({ [toggle.key]: !state.style[toggle.key] })"
        />
      </div>
      <div v-if="has('family') || has('marker')" class="samples">
        <FontPicker v-if="has('family')" :value="state.style.family" @choose="layer.setStyle({ family: $event })" />
        <MarkerPresets
          v-else :active="state.style.marker"
          @choose="layer.setStyle({ marker: $event.key, color: $event.color, width: $event.width, opacity: $event.opacity })"
        />
      </div>
    </div>
    <SelectionActions v-if="tool === 'select' || state.count" :layer="layer" :select="tool === 'select'" />
  </div>
</template>

<style scoped>
.annotation-options {
  --preset-selection: inset 0 0 0 1px color-mix(in srgb, var(--shot-key) 42%, transparent), 0 1px 2px #0f172a0d;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 4px;
  max-width: 100%;
  padding: 5px 7px;
  color: var(--shot-text);
}
.properties {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 4px 8px;
}
/* The first row sets the intrinsic width. The samples fit that row, not the desktop. */
.samples { flex: 1 0 100%; min-width: 0; container-type: inline-size; }
.segments {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  min-width: 0;
  gap: 1px;
  padding: 2px;
  background: var(--shot-hover);
  border-radius: 8px;
}
.segments :deep(button) {
  display: grid;
  place-items: center;
  min-width: 26px;
  height: 26px;
  padding: 0 2px;
  border-radius: 6px;
  color: var(--shot-icon);
  transition: background-color 150ms, color 150ms;
}
@media (hover: hover) and (pointer: fine) {
  .segments :deep(button:not([aria-pressed=true]):hover) { color: var(--shot-text); background: var(--shot-panel); }
}
.segments :deep(button[aria-pressed=true]), .segments :deep(button[aria-pressed=true]:hover) {
  color: var(--shot-key);
  background: var(--shot-panel);
  box-shadow: var(--preset-selection);
}
.properties + .object-tools { container-type: inline-size; border-top: 1px solid var(--shot-border); padding-top: 4px; }
@media (prefers-reduced-motion: reduce) {
  .segments :deep(button) { transition: none; }
}
</style>
