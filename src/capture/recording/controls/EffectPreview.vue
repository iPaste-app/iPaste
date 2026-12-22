<script setup lang="ts">
import { computed, shallowReactive, watch } from "vue";
import { desktopPlatform } from "../../../lib/platform";
import type { Point } from "../../geometry";
import { glyph } from "../../glyphs";
import { tr } from "../../text";
import type { Effects } from "../options";
import PointerGlyph from "./PointerGlyph.vue";
import PreviewScene from "./PreviewScene.vue";
import { home, usePreviewMotion } from "./usePreviewMotion";

const props = defineProps<{ effects: Effects }>();
const { isMacOs } = desktopPlatform();
const { scene, point, native, inside, strokes, reduced, move, leave, focus } = usePreviewMotion(() => props.effects);
const size = computed(() => props.effects.mouse === "system" ? 21 : props.effects.scale * 22);
const pulses = shallowReactive<{ id: number; at: Point; color: string }[]>([]);
let serial = 0;

function percent(value: number) {
  return `${value * 100}%`;
}
function position(p: Point) {
  return { left: percent(p.x), top: percent(p.y) };
}
function remove(items: { id: number }[], id: number) {
  const index = items.findIndex(item => item.id === id);
  if (index !== -1) items.splice(index, 1);
}
function pulse(at: Point, color: string) {
  if (props.effects.click === "off") return;
  pulses.push({ id: ++serial, at, color });
  if (pulses.length > 12) pulses.shift();
}
function press(event?: PointerEvent) {
  const { leftColor, middleColor, rightColor } = props.effects;
  const color = [leftColor, middleColor, rightColor][event?.button ?? 0];
  if (color) pulse(focus(event), color);
}
watch([
  () => props.effects.click, () => props.effects.leftColor, () => props.effects.middleColor, () => props.effects.rightColor,
], ([, left, middle, right], [, , oldMiddle, oldRight]) => {
  pulses.length = 0;
  if (!inside.value && !reduced.matches) pulse(home, middle !== oldMiddle ? middle : right !== oldRight ? right : left);
});
</script>

<template>
  <button
    type="button" class="preview" :class="{ native, inside }"
    :aria-label="tr('鼠标动效预览，移动或点击鼠标', 'Cursor effects preview. Move or click the pointer.')"
    @pointerenter="move" @pointermove="move" @pointerleave="leave" @pointercancel="leave"
    @pointerdown.stop.prevent="press" @contextmenu.stop.prevent @auxclick.stop.prevent @dblclick.stop
    @click.stop="$event.detail === 0 && press()"
  >
    <span ref="scene" class="scene">
      <PreviewScene />
      <span
        v-if="effects.spotlight" class="spotlight"
        :style="{ background: `radial-gradient(circle ${effects.spotRadius / 10}cqw at ${percent(point.x)} ${percent(point.y)}, transparent 94%, #080f23a6)` }"
      />
      <svg v-if="effects.trail" class="trail" :stroke="effects.trailColor" stroke-linecap="round" aria-hidden="true">
        <line
          v-for="s in strokes" :key="s.id" :x1="percent(s.from.x)" :y1="percent(s.from.y)" :x2="percent(s.to.x)" :y2="percent(s.to.y)"
          :style="{ animationDuration: `${effects.trailLength}ms` }" @animationend="remove(strokes, s.id)"
        />
      </svg>
      <span
        v-if="effects.halo" class="halo"
        :style="{ ...position(point), width: `${effects.haloRadius * 2}px`, backgroundColor: effects.haloColor, opacity: effects.haloOpacity / 100 }"
      />
      <span
        v-for="p in pulses" :key="p.id" class="pulse" :class="`click-${effects.click}`" :style="{ ...position(p.at), color: p.color }"
        @animationend="remove(pulses, p.id)"
      />
      <PointerGlyph
        v-if="!native" class="pointer" :class="{ dot: effects.mouse === 'dot' }" :kind="effects.mouse"
        :size="size" :color="effects.color" :style="position(point)"
      />
    </span>
    <!-- A fixed example, never a listener for keystrokes in either host. -->
    <span v-if="effects.keys" class="keys" aria-hidden="true"><kbd>{{ isMacOs ? '⌘' : 'Ctrl' }}</kbd><kbd>C</kbd></span>
    <span v-else class="hint" aria-hidden="true"><glyph.eye :size="15" />{{ tr('移动或点击预览', 'Move or click to preview') }}</span>
  </button>
</template>

<style scoped>
.preview {
  container-type: inline-size;
  isolation: isolate;
  position: relative;
  display: block;
  width: 100%;
  min-width: 0;
  aspect-ratio: 16 / 9;
  max-height: 238px;
  padding: 0;
  overflow: hidden;
  border-radius: 11px;
  background: var(--shot-active);
  touch-action: none;
  cursor: none;
}
.native { cursor: default; }
.preview > *, .scene > * { pointer-events: none; position: absolute; }
.preview::after { content: ""; position: absolute; inset: 0; border-radius: inherit; box-shadow: inset 0 0 0 1px #0f214017; }
.scene { transform-origin: 0 0; }
.scene, .scene > svg:first-child, .spotlight, .trail { inset: 0; width: 100%; height: 100%; }
.pointer { transform: translate(-12.5%, -8.333%); }
.dot, .halo { transform: translate(-50%, -50%); }
.halo, .pulse { aspect-ratio: 1; border-radius: 50%; }
.trail line { animation: shorten linear forwards; }
@keyframes shorten {
  from { stroke-width: 6px; opacity: .88; }
  to { stroke-width: 1px; opacity: 0; }
}
.pulse { translate: -50% -50%; width: 44px; border: 3px solid; animation: pulse 440ms ease-out forwards; }
.click-ripple { width: 70px; border-width: 2px; background: color-mix(in srgb, currentColor 16%, transparent); animation-name: ripple; }
.click-ripple::after { content: ""; position: absolute; inset: 8px; border: 1px solid; border-radius: inherit; }
.click-fade { background: currentColor; border: none; animation: fade 500ms ease-out forwards; }
@keyframes pulse {
  0% { scale: .68; }
  35% { scale: 1; opacity: 1; }
  100% { scale: 1.12; opacity: 0; }
}
@keyframes ripple {
  from { scale: .14; }
  to { scale: 1.2; opacity: 0; }
}
@keyframes fade { from { opacity: .72; } to { opacity: 0; } }
.hint, .keys {
  bottom: 11px;
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 4px 8px;
  border-radius: 7px;
  color: white;
  background: #0f1c398f;
  font-size: 11px;
  font-weight: 500;
}
.hint { left: 11px; transition: opacity 150ms; }
.inside .hint { opacity: 0; }
.keys { left: 50%; transform: translateX(-50%); padding: 5px; background: #0f172ad9; }
kbd { min-width: 22px; padding: 2px 5px; font: inherit; border-radius: 4px; background: #ffffff24; box-shadow: inset 0 -1px #ffffff40; }
@container recording (width < 668px) { .preview { aspect-ratio: 2.1; max-height: 195px; } }
@media (prefers-reduced-motion: reduce) {
  .hint { transition: none; }
  .pulse { animation-name: fade; }
}
</style>
