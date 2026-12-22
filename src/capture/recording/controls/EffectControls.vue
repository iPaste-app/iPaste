<script setup lang="ts">
import { computed, ref, useId, watch } from "vue";
import { desktopPlatform } from "../../../lib/platform";
import { glyph, icon } from "../../glyphs";
import { tr } from "../../text";
import type { Effects } from "../options";
import EffectEditor from "./EffectEditor.vue";
import PointerGlyph from "./PointerGlyph.vue";
import RecordingChoices from "./RecordingChoices.vue";

const effects = defineModel<Effects>({ required: true });
const id = useId();
const shortcutList = desktopPlatform().isMacOs ? "⌘ C / V / Z / S / Tab" : "Ctrl + C / V / Z / S · Alt + Tab";
const clickIcon = icon("M10 2.1q5.75 0 5.75 5.75v4.3a5.75 5.75 0 0 1-11.5 0v-4.3Q4.25 2.1 10 2.1ZM10 5.2v3");
const halo = icon("M10 2.5a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15Z", {
  tint: "M10 2.5a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15Z", fill: "M10 7.6a2.4 2.4 0 1 0 0 4.8 2.4 2.4 0 0 0 0-4.8Z",
});
const trail = icon("M2 14.5c5 1 4.4-9.5 10-9.5M5 17c4.3-1.6 4-8 8-8M14.7 3.5a3.4 3.4 0 1 0 0 6.8 3.4 3.4 0 1 0 0-6.8Z");
const spotlight = icon("M7.5 2.5h5L17.5 14c2 4.7-17 4.7-15 0ZM2.7 14.2c2-3 12.6-3 14.6 0");
const keyboard = icon("M3.5 4.1h13q1.7 0 1.7 1.7v8.4q0 1.7-1.7 1.7h-13q-1.7 0-1.7-1.7V5.8q0-1.7 1.7-1.7ZM6.7 13h6.6M5 7.5h.1m3.2 0h.1m3.2 0h.1m3.2 0h.1M5 10.3h.1m3.2 0h.1m3.2 0h.1m3.2 0h.1");

const pointers = computed(() => [
  ["system", tr("系统", "System")], ["white", tr("白色", "White")], ["black", tr("黑色", "Black")],
  ["accent", tr("彩色", "Color")], ["dot", tr("圆点", "Dot")], ["hidden", tr("隐藏", "Hidden")],
] as const);
const scales = [1, 1.5, 2, 3].map(n => [n, `${n}×`] as const);
const clicks = computed(() => [
  ["off", tr("关闭", "Off")], ["ripple", tr("波纹", "Ripple")], ["ring", tr("圆环", "Ring")], ["fade", tr("渐隐", "Fade")],
] as const);
const buttons = computed(() => [
  ["leftColor", tr("左键", "Left")], ["middleColor", tr("中键", "Middle")], ["rightColor", tr("右键", "Right")],
] as const);
const adjustable = computed(() => {
  const e = effects.value;
  return [
    { key: "halo", icon: halo, label: tr("指针光环", "Cursor halo"), color: e.haloColor, value: `${e.haloRadius} px · ${e.haloOpacity}%` },
    { key: "trail", icon: trail, label: tr("指针拖尾", "Cursor trail"), color: e.trailColor, value: `${e.trailLength} ms` },
    { key: "spotlight", icon: spotlight, label: tr("聚光灯", "Spotlight"), color: null, value: `${e.spotRadius} px` },
  ] as const;
});

type Adjustment = typeof adjustable.value[number]["key"];
type ButtonColor = typeof buttons.value[number][0];
type Editor = Adjustment | ButtonColor | "color";
const open = ref<Editor>();
const clickColor = computed(() => buttons.value.find(([key]) => key === open.value)?.[0]);

function toggle(field: Editor) {
  open.value = open.value === field ? undefined : field;
}
function set<K extends keyof Effects>(key: K, value: Effects[K]) {
  effects.value = { ...effects.value, [key]: value };
}
function flip(key: Adjustment | "smooth" | "zoom" | "keys") {
  const enabled = !effects.value[key];
  if (key === "halo" || key === "trail" || key === "spotlight") {
    if (enabled) open.value = key;
    else if (open.value === key) open.value = undefined;
  }
  set(key, enabled);
}
// Keep a single inline editor; changing styles shouldn't resurrect a previous color picker.
watch([() => effects.value.mouse, () => effects.value.click], () => { open.value = undefined; });
</script>

<template>
  <div class="effects">
    <div class="heading">
      <span class="name"><glyph.pointer :size="17" />{{ tr('鼠标指针', 'Cursor') }}</span>
      <label v-if="effects.mouse !== 'system' && effects.mouse !== 'hidden'" class="smooth">
        {{ tr('平滑移动', 'Smooth motion') }}
        <input class="switch" role="switch" type="checkbox" :checked="effects.smooth" @change="flip('smooth')" />
      </label>
    </div>
    <RecordingChoices
      variant="pointers" :label="tr('指针样式', 'Cursor style')" :items="pointers" :model-value="effects.mouse"
      @update:model-value="set('mouse', $event)"
    >
      <template #art="{ value }">
        <glyph.screen v-if="value === 'system'" :size="21" />
        <glyph.eyeOff v-else-if="value === 'hidden'" :size="21" />
        <PointerGlyph v-else :kind="value" :color="effects.color" :size="21" />
      </template>
    </RecordingChoices>
    <template v-if="effects.mouse !== 'system' && effects.mouse !== 'hidden'">
      <div class="size-row">
        <RecordingChoices
          :icon="glyph.fit" :label="tr('大小', 'Size')" :items="scales" :model-value="effects.scale"
          @update:model-value="set('scale', $event)"
        />
        <button
          v-if="effects.mouse === 'accent' || effects.mouse === 'dot'" type="button" class="swatch"
          :aria-label="tr('指针颜色', 'Cursor color')" :data-tooltip="tr('指针颜色', 'Cursor color')"
          :aria-expanded="open === 'color'" @click="toggle('color')"
        >
          <i :style="{ backgroundColor: effects.color }" /><glyph.down :size="14" />
        </button>
      </div>
      <EffectEditor v-if="open === 'color'" v-model="effects" field="color" />
    </template>

    <div class="click-style">
      <RecordingChoices
        :icon="clickIcon" :label="tr('点击效果', 'Clicks')" :items="clicks" :model-value="effects.click"
        @update:model-value="set('click', $event)"
      />
      <template v-if="effects.click !== 'off'">
        <div class="buttons" role="group" :aria-label="tr('点击颜色', 'Click colors')">
          <button v-for="[key, label] in buttons" :key="key" type="button" class="swatch" :aria-expanded="open === key" @click="toggle(key)">
            <i :style="{ backgroundColor: effects[key] }" />{{ label }}<glyph.down :size="14" />
          </button>
        </div>
        <EffectEditor v-if="clickColor" :key="clickColor" v-model="effects" :field="clickColor" />
      </template>
    </div>

    <div v-for="item in adjustable" :key="item.key">
      <div class="line">
        <label class="name" :for="`${id}-${item.key}`"><component :is="item.icon" :size="17" />{{ item.label }}</label>
        <button
          v-if="effects[item.key]" type="button" class="swatch adjust" :aria-expanded="open === item.key"
          :aria-label="`${item.label} · ${item.value}`" @click="toggle(item.key)"
        >
          <i v-if="item.color" :style="{ backgroundColor: item.color }" />{{ item.value }}<glyph.down :size="14" />
        </button>
        <input :id="`${id}-${item.key}`" class="switch" role="switch" type="checkbox" :checked="effects[item.key]" @change="flip(item.key)" />
      </div>
      <EffectEditor v-if="effects[item.key] && open === item.key" v-model="effects" :field="item.key" />
    </div>
    <label class="line">
      <span class="name"><glyph.magnifier :size="17" />{{ tr('点击放大', 'Zoom on click') }}</span>
      <input class="switch" role="switch" type="checkbox" :checked="effects.zoom" @change="flip('zoom')" />
    </label>
    <label class="line">
      <span class="name"><component :is="keyboard" :size="17" />{{ tr('快捷键提示', 'Show shortcuts') }}</span>
      <input class="switch" role="switch" type="checkbox" :checked="effects.keys" :aria-describedby="`${id}-keys`" @change="flip('keys')" />
    </label>
    <p :id="`${id}-keys`">{{ tr('仅显示', 'Only shows') }} {{ shortcutList }}</p>
  </div>
</template>

<style scoped>
.effects { --caption-width: 76px; }
.heading, .name, .smooth, .size-row, .line, .swatch { display: flex; align-items: center; }
.heading, .line { justify-content: space-between; gap: 8px; }
.heading { min-height: 28px; margin-bottom: 9px; }
.heading .name { font-weight: 600; }
.name { gap: 7px; font-weight: 500; }
.name svg { color: var(--shot-icon); flex: none; }
.smooth { gap: 9px; color: var(--shot-icon); }
.size-row { margin-top: 10px; gap: 7px; }
.size-row > :first-child { flex: 1; }
.size-row button { height: 32px; }
.click-style { margin: 14px 0 5px; padding: 13px 0; border-block: 1px solid var(--shot-border); }
.buttons { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 7px; margin-top: 8px; }
.swatch {
  justify-content: center;
  gap: 6px;
  min-height: 28px;
  min-width: 0;
  padding: 3px 7px;
  color: var(--shot-icon);
  border-radius: 7px;
  box-shadow: inset 0 0 0 1px var(--shot-border);
  font-size: 11px;
  font-weight: 500;
  transition: color 140ms, background-color 140ms;
}
.swatch i { width: 14px; height: 14px; border-radius: 50%; flex: none; box-shadow: inset 0 0 0 1px #66708544; }
.swatch svg { flex: none; color: var(--shot-muted); }
.swatch:hover { background: var(--shot-hover); }
.swatch[aria-expanded=true] { background: var(--shot-active); color: var(--shot-key); box-shadow: none; }
.swatch[aria-expanded=true] svg { transform: rotate(180deg); color: inherit; }
.line, .line .name { min-height: 39px; }
.line .name { flex: 1; }
.adjust { box-shadow: none; }
label, .switch { cursor: pointer; }
.switch {
  flex: none;
  appearance: none;
  width: 30px;
  height: 18px;
  margin: 0;
  border-radius: 10px;
  background: var(--shot-muted);
  background: color-mix(in srgb, var(--shot-muted) 63%, var(--shot-panel));
  transition: background-color 150ms;
}
.switch::after {
  content: "";
  display: block;
  margin: 2px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 3px #0b1a3930;
  transition: transform 150ms ease-out;
}
.switch:checked { background: var(--shot-primary); }
.switch:checked::after { transform: translateX(12px); }
.switch:focus-visible { outline: 2px solid var(--shot-key); outline-offset: 2px; }
p { margin: -3px 0 0 24px; font-size: 11px; color: var(--shot-muted); }
@container recording (width < 320px) {
  .swatch { gap: 4px; padding-inline: 4px; }
  .line { gap: 5px; }
  .adjust i { display: none; }
}
@media (prefers-reduced-motion: reduce) { .switch, .switch::after, .swatch { transition: none; } }
</style>
