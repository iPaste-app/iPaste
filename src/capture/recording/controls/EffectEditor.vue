<script setup lang="ts">
import { computed } from "vue";
import ColorPicker from "../../controls/ColorPicker.vue";
import ValueField from "../../annotations/ValueField.vue";
import ShotSlider from "../../controls/ShotSlider.vue";
import { tr } from "../../text";
import type { Effects } from "../options";

type Range = {
  key: "haloRadius" | "haloOpacity" | "trailLength" | "spotRadius";
  label: string;
  min: number;
  max: number;
  unit: string;
};
const props = defineProps<{
  field: "color" | "leftColor" | "middleColor" | "rightColor" | "halo" | "trail" | "spotlight";
}>();
const effects = defineModel<Effects>({ required: true });
const colorKey = computed(() => {
  switch (props.field) {
    case "halo": return "haloColor";
    case "trail": return "trailColor";
    case "spotlight": return undefined;
    default: return props.field;
  }
});
const ranges = computed<Range[]>(() => {
  const radius = tr("半径", "Radius");
  switch (props.field) {
    case "halo": return [
      { key: "haloRadius", label: radius, min: 12, max: 72, unit: "px" },
      { key: "haloOpacity", label: tr("不透明度", "Opacity"), min: 10, max: 80, unit: "%" },
    ];
    case "trail": return [{ key: "trailLength", label: tr("时长", "Duration"), min: 100, max: 800, unit: "ms" }];
    case "spotlight": return [{ key: "spotRadius", label: radius, min: 60, max: 320, unit: "px" }];
    default: return [];
  }
});
function setColor(color: string) {
  const key = colorKey.value;
  if (key && color !== effects.value[key]) effects.value = { ...effects.value, [key]: color };
}
function setValue(key: Range["key"], value: number) {
  effects.value = { ...effects.value, [key]: value };
}
</script>

<template>
  <div class="editor">
    <ColorPicker v-if="colorKey" :value="effects[colorKey]" @input="setColor" />
    <div v-for="{ key, label, min, max, unit } in ranges" :key="key" class="range">
      <span>{{ label }}</span>
      <ShotSlider
        :label="label" :min="min" :max="max" :unit="unit" :model-value="effects[key]"
        @update:model-value="setValue(key, $event)"
      />
      <ValueField :label="label" :min="min" :max="max" :unit="unit" :value="effects[key]" @change="setValue(key, $event)" />
    </div>
  </div>
</template>

<style scoped>
.editor {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  min-width: 0;
  gap: 6px;
  padding: 4px 0 9px;
}
.range {
  display: grid;
  grid-template-columns: 4.5em minmax(0, 1fr) auto;
  gap: 10px;
  align-items: center;
  padding-inline: 4px;
  color: var(--shot-icon);
}
</style>
