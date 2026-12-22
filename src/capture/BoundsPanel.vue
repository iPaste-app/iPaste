<script setup lang="ts">
import { computed, nextTick } from "vue";
import { glyph } from "./glyphs";
import { constrain, placeInside, type Point, type Rect, type Size } from "./geometry";
import ShotButton from "./ShotButton.vue";
import { tr } from "./text";

const props = defineProps<{ box: Rect; rect: Rect; monitor: Rect; size: Size; origin?: Point }>();
const emit = defineEmits<{ update: [box: Rect]; close: [] }>();
const fields = [ ["x", "X"], ["y", "Y"], ["width", tr("宽", "W")], ["height", tr("高", "H")] ] as const;
// Match the loupe's signed desktop coordinates. Images use a local (0, 0) origin.
function origin(key: keyof Rect) {
  return (key === "x" || key === "y") ? props.origin?.[key] ?? 0 : 0;
}
function update(key: keyof Rect, n: number) {
  if (!Number.isFinite(n)) return;
  emit("update", constrain({ ...props.rect, [key]: n }, props.size));
}
function change(event: Event, key: keyof Rect) {
  const input = event.target as HTMLInputElement;
  update(key, input.valueAsNumber - origin(key));
  void nextTick(() => { input.value = String(props.rect[key] + origin(key)); });
}
const position = computed(() => {
  const { x, y } = placeInside({ x: props.box.x, y: props.box.y - 146 }, { width: 280, height: 126 }, props.monitor);
  return { left: `${x}px`, top: `${y}px` };
});
</script>

<template>
  <div class="dismiss" @pointerdown="emit('close')" />
  <div class="shot-shell panel" :style="position">
    <div v-for="[key, label] of fields" :key="key" class="stepper">
      <span>{{ label }}</span>
      <ShotButton compact :icon="glyph.minus" :label="`${label} −1 px`" @click="update(key, rect[key] - 1)" />
      <input type="number" :aria-label="label" :value="rect[key] + origin(key)" @change="change($event, key)" />
      <ShotButton compact :icon="glyph.plus" :label="`${label} +1 px`" @click="update(key, rect[key] + 1)" />
    </div>
    <ShotButton compact primary :icon="glyph.check" :label="tr('完成', 'Done')" @click="emit('close')" />
  </div>
</template>

<style scoped>
.dismiss { position: fixed; inset: 0; z-index: 11; }
.panel { position: fixed; z-index: 12; display: grid; grid-template-columns: 1fr 1fr; gap: 8px; padding: 11px; width: 280px; }
.stepper { display: flex; align-items: center; gap: 1px; }
.stepper span { font-variant-numeric: tabular-nums; width: 18px; flex: none; text-align: center; color: var(--shot-muted); }
.stepper input { text-align: center; appearance: textfield; }
.stepper input::-webkit-inner-spin-button { appearance: none; }
.panel > .primary { grid-column: 2; justify-self: end; }
</style>
