<script setup lang="ts">
import { tr } from "../text";
import { inkWeight, typefaces, type Typeface } from "./typefaces";

defineProps<{ value: Typeface }>();
const emit = defineEmits<{ choose: [family: Typeface] }>();
const choices = [
  ["system", "系统字体", "System", "系统"], ["serif", "衬线体", "Serif", "衬线"], ["mono", "等宽体", "Monospace", "等宽"],
  ["sketch", "手绘体", "Sketch", "手绘"], ["script", "速写体", "Script", "速写"], ["ink", "墨笔体", "Ink", "墨笔"],
] as const;
</script>

<template>
  <div class="faces" role="group" :aria-label="tr('字体', 'Font')">
    <button v-for="[key, zh, en, sample] in choices" :key="key" type="button"
      :aria-pressed="value === key" :aria-label="tr(zh, en)" :data-tooltip="tr(zh, en)" @click="emit('choose', key)">
      <span :style="{ fontFamily: typefaces[key], WebkitTextStrokeWidth: `${inkWeight(key, 16)}px` }">Aa</span>
      <small :style="{ fontFamily: typefaces[key], WebkitTextStrokeWidth: `${inkWeight(key, 11)}px` }">{{ tr(sample, en === 'Monospace' ? 'Mono' : en) }}</small>
    </button>
  </div>
</template>

<style scoped>
/* Font licenses are shipped in licenses/capture-fonts.txt. */
@font-face { font-family: Excalifont; src: url('./fonts/Excalifont.woff2') format('woff2'); font-display: swap; }
@font-face { font-family: 'iPaste InkNote'; src: url('./fonts/InkNote.woff2') format('woff2'); font-display: swap; }
@font-face { font-family: 'iPaste SketchPen'; src: url('./fonts/SketchPen.woff2') format('woff2'); font-display: swap; }
.faces {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  gap: 2px;
  min-width: 0;
  padding: 2px;
  background: var(--shot-hover);
  border-radius: 8px;
}
button {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  min-width: 0;
  height: 30px;
  border-radius: 6px;
  font-size: 16px;
  line-height: 20px;
  color: var(--shot-icon);
}
small { font-size: 11px; white-space: nowrap; }
button:hover { background: var(--shot-panel); color: var(--shot-text); }
button[aria-pressed=true] {
  color: var(--shot-key);
  background: var(--shot-panel);
  box-shadow: var(--preset-selection);
}
@container (width < 395px) {
  small { display: none; }
}
</style>
