<script setup lang="ts">
import { computed, ref } from "vue";
import { glyph } from "../glyphs";
import { tr } from "../text";
import ColorPresets from "../annotations/ColorPresets.vue";
import ColorSpectrum from "./ColorSpectrum.vue";
import { contrast } from "../annotations/labels";

// Inline color editor for the studio and recording settings, not the annotation HUD.
const props = defineProps<{ value: string; paints?: readonly (readonly [string, string])[] }>();
const emit = defineEmits<{ input: [color: string] }>();
const expanded = ref(false);
const toggle = ref<HTMLButtonElement>();
const customLabel = computed(() => tr("自定义颜色", "Custom color"));
const solid = computed(() => props.value.startsWith("#") ? props.value.slice(0, 7).toLowerCase() : "#ffffff");
function close(event: KeyboardEvent) {
  if (!expanded.value) return;
  event.preventDefault();
  event.stopPropagation();
  expanded.value = false;
  toggle.value?.focus({ preventScroll: true });
}
</script>

<template>
  <div class="color-picker" @keydown.esc="close">
    <ColorPresets v-slot="{ custom }" :value="value" :paints="paints" @choose="emit('input', $event)">
      <button
        ref="toggle" type="button" :data-tooltip="expanded ? undefined : customLabel" :aria-label="customLabel"
        :aria-expanded="expanded" :aria-pressed="custom" @click="expanded = !expanded"
      >
        <span class="rainbow">
          <span :style="{ background: custom ? solid : undefined }">
            <glyph.check v-if="custom" :size="10" :color="contrast(solid)" :stroke-width="3" />
            <component :is="expanded ? glyph.minus : glyph.plus" v-else :size="10" :stroke-width="2.4" />
          </span>
        </span>
      </button>
    </ColorPresets>
    <ColorSpectrum v-if="expanded" :color="solid" @input="emit('input', $event)" />
  </div>
</template>

<style scoped>
.color-picker {
  container-type: inline-size;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  min-width: 0;
  gap: 8px;
}
.palette { justify-content: space-evenly; min-height: 30px; }
.color-picker :deep(button) { flex: 1 1 20px; min-width: 0; max-width: 34px; }
.color-picker :deep(.chip) { border-radius: 5px; width: 20px; height: 20px; }
button, .rainbow, .rainbow > span { display: grid; place-items: center; }
button { height: 28px; border-radius: 6px; }
button[aria-expanded=true], button:hover { background: var(--shot-active); }
button[aria-pressed=true] .rainbow { box-shadow: 0 0 0 1.5px var(--shot-panel), 0 0 0 3px var(--shot-key); }
.rainbow {
  width: 19px;
  height: 19px;
  border-radius: 50%;
  background: conic-gradient(#fe525d, #ffb73d, #f4df47, #40ce84, #40c9ec, #446eff, #b169ee, #fe525d);
}
.rainbow > span {
  width: 13px;
  height: 13px;
  border-radius: inherit;
  background: var(--shot-panel);
  color: var(--shot-text);
}
</style>
