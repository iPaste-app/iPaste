<script setup lang="ts">
import { computed, reactive, watch } from "vue";
import ShotSlider from "./ShotSlider.vue";
import { tr } from "../text";

const props = defineProps<{ color: string }>();
const emit = defineEmits<{ input: [color: string] }>();
const hsv = reactive({ h: 0, s: 0, v: 1 });
const spectrum = "linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00)";
const clamp = (value: number) => Math.max(0, Math.min(value, 1));
const hex = computed(() => {
  const { h, s, v } = hsv;
  function channel(offset: number) {
    const k = (offset + h / 60) % 6;
    const intensity = v * (1 - s * clamp(Math.min(k, 4 - k)));
    return Math.round(255 * intensity).toString(16).padStart(2, "0");
  }
  return `#${channel(5)}${channel(3)}${channel(1)}`;
});

// Don't round-trip our own drags through 8-bit RGB: hue would jump at grey/black.
watch(() => props.color, (color) => {
  if (color === hex.value) return;
  const [r, g, b] = [1, 3, 5].map(i => parseInt(color.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b);
  const delta = max - Math.min(r, g, b);
  if (delta) {
    const hue = max === r ? (g - b) / delta : max === g ? 2 + (b - r) / delta : 4 + (r - g) / delta;
    hsv.h = (hue * 60 + 360) % 360;
  }
  hsv.s = max ? delta / max : 0;
  hsv.v = max;
}, { immediate: true });

let pointer: number | undefined;
function preview() {
  if (hex.value !== props.color) emit("input", hex.value);
}
function start(event: PointerEvent) {
  if (event.button !== 0 || pointer !== undefined) return;
  const plane = event.currentTarget as HTMLElement;
  plane.focus({ preventScroll: true });
  plane.setPointerCapture(event.pointerId);
  pointer = event.pointerId;
  move(event);
}
function move(event: PointerEvent) {
  if (pointer !== event.pointerId) return;
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  hsv.s = clamp((event.clientX - rect.left) / rect.width);
  hsv.v = 1 - clamp((event.clientY - rect.top) / rect.height);
  preview();
}
function end(event: PointerEvent) {
  if (pointer === event.pointerId) pointer = undefined;
}
function nudge(event: KeyboardEvent) {
  const step = event.shiftKey ? 0.1 : 0.01;
  switch (event.key) {
    case "ArrowLeft": hsv.s = clamp(hsv.s - step); break;
    case "ArrowRight": hsv.s = clamp(hsv.s + step); break;
    case "ArrowUp": hsv.v = clamp(hsv.v + step); break;
    case "ArrowDown": hsv.v = clamp(hsv.v - step); break;
    default: return;
  }
  event.preventDefault();
  event.stopPropagation();
  preview();
}
function commitHex(input: HTMLInputElement) {
  const digits = input.value.trim().replace(/^#/, "").toLowerCase();
  const color = `#${digits.length === 3 ? digits.replace(/./g, "$&$&") : digits}`;
  if (/^#[\da-f]{6}$/.test(color) && color !== props.color) emit("input", color);
  input.value = props.color.slice(1).toUpperCase();
}
</script>

<template>
  <div class="spectrum">
    <div
      class="plane" role="slider" tabindex="0" :style="{ backgroundColor: `hsl(${hsv.h} 100% 50%)` }"
      :aria-label="tr('饱和度与明度', 'Saturation and brightness')" :aria-valuenow="Math.round(hsv.s * 100)"
      :aria-valuetext="`${Math.round(hsv.s * 100)}%, ${Math.round(hsv.v * 100)}%`"
      @pointerdown="start" @pointermove="move" @pointerup="end" @pointercancel="end" @lostpointercapture="end"
      @keydown="nudge" @blur="pointer = undefined"
    >
      <span class="cursor" :style="{ left: `${hsv.s * 100}%`, top: `${(1 - hsv.v) * 100}%`, background: hex }" />
    </div>
    <div class="channels">
      <label class="hex">
        <span class="sample" :style="{ backgroundColor: color }" />
        #<input
          :value="color.slice(1).toUpperCase()" :aria-label="tr('十六进制颜色', 'Hex color')" size="7" maxlength="7"
          autocomplete="off" spellcheck="false" @focus="($event.target as HTMLInputElement).select()"
          @change="commitHex($event.target as HTMLInputElement)"
          @keydown.enter.stop.prevent="($event.target as HTMLInputElement).blur()"
          @keydown.esc="($event.target as HTMLInputElement).value = color.slice(1).toUpperCase()"
        />
      </label>
      <ShotSlider
        :label="tr('色相', 'Hue')" unit="°" :min="0" :max="360" :model-value="Math.round(hsv.h)" :track="spectrum"
        @update:model-value="hsv.h = $event; preview()"
      />
    </div>
  </div>
</template>

<style scoped>
.spectrum {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 104px;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 8px;
  border-radius: 8px;
  background: var(--shot-hover);
}
.plane {
  position: relative;
  height: 80px;
  border-radius: 5px;
  background-image: linear-gradient(transparent, #000), linear-gradient(to right, #fff, transparent);
  box-shadow: inset 0 0 0 1px #10192814;
  cursor: crosshair;
  touch-action: none;
}
.cursor {
  position: absolute;
  transform: translate(-50%, -50%);
  width: 12px;
  height: 12px;
  border: 2px solid #fff;
  box-shadow: 0 0 0 1px #0004, 0 1px 4px #0006;
  border-radius: 50%;
  pointer-events: none;
}
/* An implicit auto track would let the text input widen this column. */
.channels {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  min-width: 0;
  gap: 9px;
}
.hex {
  display: flex;
  min-width: 0;
  align-items: center;
  padding: 5px 7px;
  border-radius: 6px;
  background: var(--shot-panel);
  color: var(--shot-muted);
  font: 12px/18px ui-monospace, Consolas, monospace;
  box-shadow: 0 0 0 1px var(--shot-border);
}
.sample { flex: none; width: 16px; height: 16px; margin-right: 7px; border-radius: 4px; box-shadow: inset 0 0 0 1px #80808040; }
.hex input { min-width: 0; flex: 1 1 0px; color: var(--shot-text); user-select: text; text-transform: uppercase; }
.plane:focus-visible, .hex:focus-within { outline: 2px solid var(--shot-key); outline-offset: 2px; }
@container (width < 208px) {
  .spectrum { grid-template-columns: minmax(0, 1fr); }
}
</style>
