<script setup lang="ts">
import { computed } from "vue";
import { glyph } from "../glyphs";
import ShotButton from "../ShotButton.vue";
import { controlGlyph } from "../controls/glyphs";
import ShotSlider from "../controls/ShotSlider.vue";
import ValueField from "../annotations/ValueField.vue";
import { tr } from "../text";
import { ratios, type Style } from "./composition";
import { studioGlyph } from "./studioGlyphs";
import BackdropPicker from "./BackdropPicker.vue";
import StudioChoices from "./StudioChoices.vue";

const props = defineProps<{ join: boolean; count: number }>();
const model = defineModel<Style>({ required: true });
function set<K extends keyof Style>(key: K, value: Style[K]) {
  if (model.value[key] !== value) model.value = { ...model.value, [key]: value };
}
const frames = [
  ["plain", tr("无框", "None")], ["glass", tr("玻璃", "Glass")],
  ["light", tr("浅色窗", "Light")], ["dark", tr("深色窗", "Dark")],
] as const;
const aspects = ratios.map(ratio => [ratio, ratio === "auto" ? tr("自动", "Auto") : ratio] as const);
const directions = [
  ["vertical", tr("纵向", "Vertical"), controlGlyph.rows],
  ["horizontal", tr("横向", "Horizontal"), controlGlyph.columns],
  ["grid", tr("网格", "Grid"), studioGlyph.grid],
] as const;
const vertical = computed(() => model.value.direction === "vertical");
const sizes = computed(() => [
  [false, tr("原尺寸", "Original")], [true, vertical.value ? tr("等宽", "Equal width") : tr("等高", "Equal height")],
] as const);
const alignments = computed(() => vertical.value ? [
  ["start", tr("左对齐", "Align left"), studioGlyph.left], ["center", tr("水平居中", "Center"), studioGlyph.middle],
  ["end", tr("右对齐", "Align right"), studioGlyph.right],
] as const : [
  ["start", tr("顶端对齐", "Align top"), studioGlyph.top], ["center", tr("垂直居中", "Middle"), studioGlyph.center],
  ["end", tr("底端对齐", "Align bottom"), studioGlyph.bottom],
] as const);
const fits = [[false, tr("完整显示", "Fit")], [true, tr("裁切填满", "Crop to fill")]] as const;
const maxColumns = computed(() => Math.max(2, Math.min(6, props.count)));
const columns = computed(() => Math.min(maxColumns.value, model.value.columns));
const ranges = ([
  ["gap", tr("间距", "Spacing"), 160], ["padding", tr("留白", "Padding"), 480],
  ["radius", tr("圆角", "Radius"), 96], ["shadow", tr("阴影", "Shadow"), 160],
] as const).filter(([key]) => props.join ? key !== "shadow" : key !== "gap");
</script>

<template>
  <div class="inspector" :class="{ join }">
    <div v-if="join" class="group">
      <StudioChoices
        :label="tr('布局', 'Layout')" :items="directions" :model-value="model.direction"
        @update:model-value="set('direction', $event)"
      />
      <div v-if="model.direction === 'grid'" class="line">
        <StudioChoices :label="tr('图片填充', 'Image fit')" :items="fits" :model-value="model.crop" @update:model-value="set('crop', $event)" />
        <div class="columns">
          <ShotButton compact :icon="glyph.minus" :label="tr('减少列数', 'Fewer columns')" :disabled="columns <= 2" @click="set('columns', columns - 1)" />
          <output>{{ columns }} {{ tr('列', 'cols') }}</output>
          <ShotButton compact :icon="glyph.plus" :label="tr('增加列数', 'More columns')" :disabled="columns >= maxColumns" @click="set('columns', columns + 1)" />
        </div>
      </div>
      <div v-else class="line">
        <StudioChoices :label="tr('图片尺寸', 'Image size')" :items="sizes" :model-value="model.equal" @update:model-value="set('equal', $event)" />
        <StudioChoices
          v-if="!model.equal" icons-only :label="tr('对齐', 'Alignment')" :items="alignments"
          :model-value="model.align" @update:model-value="set('align', $event)"
        />
      </div>
    </div>
    <BackdropPicker class="background-picker" :model-value="model.background" @update:model-value="set('background', $event)" />
    <template v-if="!join">
      <div class="group" role="group" :aria-label="tr('外框', 'Frame')">
        <h3>{{ tr('外框', 'Frame') }}</h3>
        <div class="frames">
          <button v-for="[frame, name] in frames" :key="frame" type="button" :aria-pressed="model.frame === frame" @click="set('frame', frame)">
            <component :is="studioGlyph[frame]" :size="25" />{{ name }}
          </button>
        </div>
      </div>
      <div class="group">
        <h3>{{ tr('画幅比例', 'Aspect ratio') }}</h3>
        <StudioChoices :label="tr('画幅比例', 'Aspect ratio')" :items="aspects" :model-value="model.ratio" @update:model-value="set('ratio', $event)" />
      </div>
    </template>
    <div class="ranges">
      <div v-for="[key, name, max] of ranges" :key="key" class="range">
        <span>{{ name }}</span>
        <ShotSlider :label="name" unit="px" :min="0" :max="max" :model-value="model[key]" @update:model-value="set(key, $event)" />
        <ValueField :label="name" unit="px" :min="0" :max="max" :value="model[key]" @change="set(key, $event)" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.inspector, .group, .ranges { display: grid; grid-template-columns: minmax(0, 1fr); }
.inspector { gap: 20px; }
.group, .ranges { gap: 10px; }
h3 { font-size: 12px; font-weight: 600; }
.line { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.line > .choices:first-child { flex: 1 1 142px; }
.line > .choices:last-child:not(:only-child) { flex: 1 1 86px; }
.line .choices { font-size: 11px; }
.columns { display: flex; align-items: center; gap: 4px; padding: 3px; border-radius: 8px; background: var(--shot-hover); }
.columns output { width: 33px; text-align: center; font-size: 11px; }
.columns .shot-button:enabled:hover { background: var(--shot-panel); }
.join .background-picker { order: 1; border-top: 1px solid var(--shot-border); padding-top: 15px; }
.frames { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 7px; }
.frames button {
  display: grid;
  place-items: center;
  gap: 2px;
  padding: 6px 2px;
  border-radius: 8px;
  box-shadow: inset 0 0 0 1px var(--shot-border);
  color: var(--shot-icon);
  font-size: 11px;
  font-weight: 500;
  transition: background-color 150ms, box-shadow 150ms;
}
.frames button:hover { background: var(--shot-hover); }
.frames button[aria-pressed=true] {
  color: var(--shot-key);
  background: var(--shot-active);
  box-shadow: inset 0 0 0 1.5px var(--shot-key);
}
.ranges { padding-top: 16px; border-top: 1px solid var(--shot-border); }
.range { display: grid; grid-template-columns: 3.9em minmax(0, 1fr) auto; align-items: center; gap: 10px; font-weight: 500; }
@media (prefers-reduced-motion: reduce) { .frames button { transition: none; } }
</style>
