<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from "vue";
import ShotButton from "../ShotButton.vue";
import { project, type Point, type Rect } from "../geometry";
import { glyph } from "../glyphs";
import { tr } from "../text";
import { characterAt, extendSelection, highlight, hitWord, type Span, type TextSelection, type WordBox } from "./ocrLayout";
import { useOcrViewport } from "./useOcrViewport";

const props = defineProps<{ image: HTMLCanvasElement; boxes: WordBox[]; selection: TextSelection }>();
const emit = defineEmits<{ select: [selection: TextSelection] }>();
const { canvas, view, viewport, percent, min, max, actual, fit, zoom, pan, reveal, point, wheel, key } = useOcrViewport(() => props.image);
const hand = ref(false);
const cursor = ref<"text" | "grab" | "grabbing">();
const hover = shallowRef<WordBox>();
const canPan = computed(() => props.image.width * view.value.scale > viewport.value.width ||
  props.image.height * view.value.scale > viewport.value.height);
watch(canPan, value => { if (!value) hand.value = false; });

// Only the visible words participate in hit testing. Selection updates neither
// repaint the bitmap nor create a DOM element per detected character.
const visible = computed(() => {
  const boxes: WordBox[] = [];
  const { width, height } = viewport.value;
  for (const box of props.boxes) {
    const r = project(box, view.value);
    if (r.x + r.width > 0 && r.y + r.height > 0 && r.x < width && r.y < height) boxes.push({ ...box, ...r });
  }
  return boxes;
});
watch([view, () => props.boxes, hand], () => { hover.value = undefined; });

function handle(rect: Rect, start: boolean, anchor: number) {
  const x = start ? rect.x : rect.x + rect.width;
  const y = start ? rect.y - 4 : rect.y + rect.height + 4;
  return { x, y, anchor, end: start ? rect.y + rect.height : rect.y };
}

const marks = computed(() => {
  const { start, end } = props.selection;
  let path = "";
  const handles = [];
  if (start !== end) {
    for (const box of visible.value) {
      if (box.start >= end) break;
      const rect = highlight(box, props.selection);
      if (!rect) continue;
      path += `M${rect.x} ${rect.y}h${rect.width}v${rect.height}h${-rect.width}Z`;
      if (box.start <= start) handles.push(handle(rect, true, end));
      if (box.end >= end) handles.push(handle(rect, false, start));
    }
  }
  return { path, handles };
});

function revealSelection({ start, end, backward }: TextSelection) {
  // A native selection may end on a gap or line break with no position.
  let edge: WordBox | undefined;
  for (const box of props.boxes) {
    if (box.start >= end) break;
    if (box.end <= start) continue;
    edge = box;
    if (backward) break;
  }
  if (!edge) return;
  const index = backward ? Math.max(start, edge.start) : Math.min(end, edge.end) - 1;
  reveal(highlight(edge, { start: index, end: index + 1 }) ?? edge);
}
defineExpose({ revealSelection });

type Drag = { id: number; origin: Point; last: Point; moved: boolean; anchor?: Span };
let drag: Drag | undefined;
let scrollFrame = 0;

function grip(p: Point) {
  // Keep the enlarged target outside the text, even at very small fit scales.
  return marks.value.handles.find(h => (h.end > h.y ? p.y <= h.y + 4 : p.y >= h.y - 4) &&
    Math.hypot(h.x - p.x, h.y - p.y) <= 7);
}

function down(event: PointerEvent) {
  if (drag || event.button !== 0 || !event.isPrimary) return;
  event.preventDefault();
  const el = event.currentTarget as HTMLElement;
  const p = point(event);
  drag = { id: event.pointerId, origin: p, last: p, moved: false };
  el.setPointerCapture(event.pointerId);
  hover.value = undefined;
  if (hand.value) {
    el.focus({ preventScroll: true });
    cursor.value = "grabbing";
    return;
  }
  const knob = grip(p);
  const word = hitWord(visible.value, p);
  if (knob) {
    cursor.value = "grabbing";
    drag.anchor = { start: knob.anchor, end: knob.anchor };
  } else if (word) {
    cursor.value = "text";
    drag.anchor = characterAt(word, p);
    emit("select", { start: word.start, end: word.end });
  }
}

function selectTo(p: Point) {
  const word = hitWord(visible.value, p, Infinity);
  if (word && drag?.anchor) emit("select", extendSelection(drag.anchor, characterAt(word, p)));
}

// Continue a selection past the viewport edge without losing pointer capture.
function scrollEdge() {
  scrollFrame = 0;
  if (!drag?.anchor) return;
  const { x, y } = drag.last;
  function speed(n: number, size: number) {
    return n < 12 ? 10 : n > size - 12 ? -10 : 0;
  }
  if (pan(speed(x, viewport.value.width), speed(y, viewport.value.height))) {
    selectTo(drag.last);
    scrollFrame = requestAnimationFrame(scrollEdge);
  }
}

function move(event: PointerEvent) {
  const p = point(event);
  if (!drag) {
    cursor.value = grip(p) ? "grab" : undefined;
    hover.value = hand.value || cursor.value ? undefined : hitWord(visible.value, p);
    return;
  }
  if (event.pointerId !== drag.id) return;
  if (!drag.moved && Math.hypot(p.x - drag.origin.x, p.y - drag.origin.y) < 3) return;
  drag.moved = true;
  if (drag.anchor) {
    selectTo(p);
    if (!scrollFrame) scrollFrame = requestAnimationFrame(scrollEdge);
  } else {
    cursor.value = "grabbing";
    pan(p.x - drag.last.x, p.y - drag.last.y);
  }
  drag.last = p;
}

function end(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.id) return;
  if (event.type === "pointerup") {
    move(event);
    if (!drag.moved && !drag.anchor && !hand.value) emit("select", { start: 0, end: 0 });
  }
  drag = undefined;
  cursor.value = undefined;
  cancelAnimationFrame(scrollFrame);
  scrollFrame = 0;
}
onBeforeUnmount(() => cancelAnimationFrame(scrollFrame));
</script>

<template>
  <div class="ocr-source">
    <div class="ocr-stage" :class="{ grab: canPan, selectable: hover }" :style="{ cursor }"
      role="region" tabindex="0" :aria-label="tr('原图', 'Original image')" @keydown="key" @wheel.prevent="wheel"
      @pointerdown="down" @pointermove="move" @pointerup="end" @pointercancel="end" @lostpointercapture="end" @pointerleave="hover = undefined">
      <canvas ref="canvas" aria-hidden="true" />
      <svg aria-hidden="true" focusable="false">
        <rect v-if="hover" :x="hover.x" :y="hover.y" :width="hover.width" :height="hover.height" rx="2" class="ocr-hover" />
        <path v-if="marks.path" :d="marks.path" class="ocr-mark" />
        <g v-for="h in marks.handles" :key="h.anchor" class="ocr-grip">
          <path :d="`M${h.x} ${h.y}V${h.end}`" />
          <circle :cx="h.x" :cy="h.y" r="4" />
        </g>
      </svg>
    </div>
    <div class="ocr-zoom" @pointerdown.prevent>
      <span class="ocr-dimensions">{{ image.width }} × {{ image.height }}</span>
      <ShotButton compact :icon="glyph.hand" :label="tr('移动原图', 'Pan image')" :active="hand" :disabled="!canPan" @click="hand = !hand" />
      <span class="shot-divider" />
      <ShotButton compact :icon="glyph.minus" :label="tr('缩小', 'Zoom out')" :disabled="view.scale <= min" @click="zoom(view.scale / 1.25)" />
      <button type="button" class="shot-button compact ocr-percent" :data-tooltip="tr('原始大小', 'Actual size')"
        :aria-label="`${tr('原始大小', 'Actual size')} · ${percent}%`" @click="zoom(actual)">{{ percent }}%</button>
      <ShotButton compact :icon="glyph.plus" :label="tr('放大', 'Zoom in')" :disabled="view.scale >= max" @click="zoom(view.scale * 1.25)" />
      <ShotButton compact :icon="glyph.fit" :label="tr('适应窗口', 'Fit image')" @click="zoom(fit)" />
    </div>
  </div>
</template>
