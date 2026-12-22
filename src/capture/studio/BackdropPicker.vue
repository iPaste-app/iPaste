<script setup lang="ts">
import { computed, ref, watch, type ObjectDirective } from "vue";
import ColorPicker from "../controls/ColorPicker.vue";
import { glyph } from "../glyphs";
import { tr } from "../text";
import { backdrops, paintBackground } from "./backgrounds";
import StudioChoices from "./StudioChoices.vue";

const background = defineModel<string>({ required: true });
const groups = [
  ["preset", tr("预设", "Presets")], ["solid", tr("纯色", "Solid")], ["clear", tr("透明", "Clear")],
] as const;
const colors = [
  ["#ffffff", tr("白色", "White")], ["#eff3fa", tr("雾灰", "Fog")], ["#182334", tr("夜色", "Night")],
  ["#000000", tr("黑色", "Black")], ["#b4d9ff", tr("天蓝", "Sky")], ["#cfbfff", tr("香芋", "Lilac")],
  ["#ffcaca", tr("樱粉", "Blush")], ["#a9ead4", tr("薄荷", "Mint")],
] as const;
const preset = ref<string>(backdrops[0].id);
const solid = ref<string>(colors[0][0]);
const group = computed({
  get: () => background.value === "transparent" ? "clear" : background.value.startsWith("#") ? "solid" : "preset",
  set(value: typeof groups[number][0]) {
    background.value = value === "clear" ? "transparent" : value === "solid" ? solid.value : preset.value;
  },
});
watch(background, value => {
  if (group.value === "preset") preset.value = value;
  if (group.value === "solid") solid.value = value;
}, { immediate: true });
const vSwatch: ObjectDirective<HTMLCanvasElement, string> = {
  mounted(canvas, { value }) {
    const ctx = canvas.getContext("2d");
    if (ctx) paintBackground(ctx, canvas, value);
  },
};
</script>

<template>
  <div class="backdrop">
    <div class="heading">
      <h3>{{ tr('背景', 'Background') }}</h3>
      <StudioChoices v-model="group" :label="tr('背景类型', 'Background type')" :items="groups" />
    </div>
    <div v-if="group === 'preset'" class="swatches" role="group" :aria-label="tr('背景预设', 'Background presets')">
      <button
        v-for="{ id, zh, en } of backdrops" :key="id" type="button" :aria-label="tr(zh, en)" :data-tooltip="tr(zh, en)"
        :aria-pressed="background === id" @click="background = id"
      >
        <canvas v-swatch="id" width="168" height="108" aria-hidden="true" />
        <span v-if="background === id"><glyph.check :size="11" :stroke-width="2.8" /></span>
      </button>
    </div>
    <ColorPicker v-else-if="group === 'solid'" :value="background" :paints="colors" @input="background = $event" />
  </div>
</template>

<style scoped>
.backdrop { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; }
.heading { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
h3 { font-size: 12px; font-weight: 600; }
.choices { flex: 0 1 172px; font-size: 11px; }
.swatches { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 9px; }
.swatches button {
  position: relative;
  min-width: 0;
  height: 39px;
  border-radius: 7px;
  transition: box-shadow 150ms;
}
canvas { width: 100%; height: 100%; border-radius: inherit; outline: 1px solid #58648b20; outline-offset: -1px; }
.swatches button:hover { box-shadow: 0 0 0 2px var(--shot-border); }
.swatches button[aria-pressed=true] { box-shadow: 0 0 0 2px var(--shot-panel), 0 0 0 3.5px var(--shot-key); }
.swatches span {
  position: absolute;
  right: 4px;
  top: 4px;
  display: grid;
  place-items: center;
  width: 15px;
  height: 15px;
  border-radius: 50%;
  color: #fff;
  background: var(--shot-primary);
  box-shadow: 0 0 0 1px #ffffffb3;
}
@media (prefers-reduced-motion: reduce) { .swatches button { transition: none; } }
</style>
