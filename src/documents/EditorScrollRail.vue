<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";

const props = defineProps<{ viewport: HTMLElement }>();
const track = ref<HTMLElement>();
const height = ref(0), extent = ref(0), offset = ref(0);
const thumb = computed(() => {
  const proportional = height.value ** 2 / Math.max(1, height.value + extent.value);
  return Math.min(height.value, Math.max(24, proportional));
});
const travel = computed(() => height.value - thumb.value);
const top = computed(() => extent.value ? offset.value / extent.value * travel.value : 0);
let grab = 0;
let observer: ResizeObserver;
const syncOffset = () => { offset.value = props.viewport.scrollTop; };
function measure() {
  height.value = props.viewport.clientHeight;
  extent.value = Math.max(0, props.viewport.scrollHeight - height.value);
  syncOffset();
}
onMounted(() => {
  observer = new ResizeObserver(measure);
  observer.observe(props.viewport);
  // EditorContent's wrapper grows with typing, image loads and reflow.
  if (props.viewport.firstElementChild) observer.observe(props.viewport.firstElementChild);
  props.viewport.addEventListener("scroll", syncOffset, { passive: true });
  measure();
});
onUnmounted(() => {
  observer.disconnect();
  props.viewport.removeEventListener("scroll", syncOffset);
});
function y(e: PointerEvent) { return e.clientY - track.value!.getBoundingClientRect().top; }
function move(e: PointerEvent) {
  if (!track.value?.hasPointerCapture(e.pointerId) || !travel.value) return;
  props.viewport.scrollTop = (y(e) - grab) / travel.value * extent.value;
}
function start(e: PointerEvent) {
  if (!e.isPrimary || e.button !== 0) return;
  const distance = y(e) - top.value;
  grab = distance >= 0 && distance <= thumb.value ? distance : thumb.value / 2;
  track.value!.setPointerCapture(e.pointerId);
  move(e);
}
function wheel(e: WheelEvent) {
  if (e.ctrlKey) return;
  e.preventDefault();
  const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? height.value : 1;
  props.viewport.scrollTop += e.deltaY * unit;
}
</script>

<template>
  <!-- Pointer affordance only; the editor retains native keyboard and touch scrolling. -->
  <div v-show="extent > 0" ref="track" class="editor-scroll-rail" aria-hidden="true"
    @pointerdown.prevent="start" @pointermove="move" @wheel="wheel">
    <span :style="{ height: thumb + 'px', transform: 'translateY(' + top + 'px)' }" />
  </div>
</template>

<style scoped>
.editor-scroll-rail {
  position: absolute;
  inset: 0 0 0 auto;
  width: 12px;
  touch-action: none;
  user-select: none;
}
.editor-scroll-rail span {
  display: block;
  margin: 0 auto;
  width: 5px;
  border-radius: 99px;
  background: var(--scroll-thumb);
}
:where(.note-canvas:hover) .editor-scroll-rail span { background: var(--scroll-thumb-hover); }
.editor-scroll-rail:is(:hover, :active) span { background: var(--scroll-thumb-drag); }
@media (forced-colors: active) {
  .editor-scroll-rail span { background: ButtonText; }
}
</style>
