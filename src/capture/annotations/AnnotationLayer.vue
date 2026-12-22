<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, shallowRef, watch } from "vue";
import { tr } from "../text";
import { paintControls } from "./controls";
import { textareaStyle } from "./labels";
import { createPainter } from "./render";
import type { AnnotationChange, AnnotationTool, LayerProps } from "./types";
import { useEditor } from "./useEditor";
import { usePointer } from "./usePointer";

const props = defineProps<LayerProps>();
const emit = defineEmits<{
  tool: [tool: AnnotationTool];
  change: [state: AnnotationChange];
}>();
const canvas = shallowRef<HTMLCanvasElement>();
const input = shallowRef<HTMLTextAreaElement>();
const editor = useEditor(props, () => emit("tool", "select"));
const { history, editing } = editor;
const pointer = usePointer(props, editor, invalidate);
const { cursor, brush } = pointer;
let paint = createPainter();
let frameId = 0;
let blank = true;
let accent = "#2685ed";

// Keep screen-space handles sharp when zoomed, without allocating a giant
// backing store for tall captures. This limit never applies to the export.
const previewSize = computed(() => {
  const { width, height } = props.bounds;
  const ratio = Math.min(props.scale * (globalThis.devicePixelRatio || 1), Math.sqrt(16_777_216 / (width * height)),
    32767 / Math.max(width, height));
  return { width: Math.max(1, Math.round(width * ratio)), height: Math.max(1, Math.round(height * ratio)) };
});

function invalidate() {
  if (!frameId && canvas.value) frameId = requestAnimationFrame(redraw);
}
function blurText(event: FocusEvent) {
  // Tabbing through style presets should not commit a note in progress.
  if (event.relatedTarget instanceof Element && event.relatedTarget.closest("[data-annotation-style]")) return;
  editor.finishText();
}
function redraw() {
  frameId = 0;
  // Moving an unmarked crop only changes its border and the backdrop mask.
  const empty = props.tool === "none" && !history.scene.value.items.length;
  if (empty && blank) return;
  const ctx = canvas.value?.getContext("2d");
  const { width, height } = props.bounds;
  if (!ctx || props.scale <= 0 || width <= 0 || height <= 0) return;
  ctx.setTransform(ctx.canvas.width / width, 0, 0, ctx.canvas.height / height, 0, 0);
  const view = pointer.preview();
  paint(ctx, props.source, props.bounds, view.scene.items, editing.value?.id);
  blank = empty;
  if (props.tool !== "none" && !editing.value && !view.drawing) {
    paintControls(ctx, view, props.bounds, pointer.controlScale.value, accent);
  }
}

watch(() => props.source, () => { paint = createPainter(); });
watch([history.scene, pointer.controlScale, () => editing.value?.id, () => props.source, () => props.tool, () => props.scale,
  () => props.bounds.x, () => props.bounds.y, () => props.bounds.width, () => props.bounds.height,
], invalidate, { flush: "post" });
watch(history.change, (state, prev) => {
  if (state.undo !== prev?.undo || state.redo !== prev?.redo || state.hasSelection !== prev?.hasSelection) emit("change", state);
}, { immediate: true });
watch(() => editing.value?.id, async (id) => {
  if (id == null) return;
  await nextTick();
  input.value?.focus({ preventScroll: true });
  input.value?.select();
});

onMounted(() => {
  accent = getComputedStyle(canvas.value!).getPropertyValue("--shot-line").trim() || accent;
  invalidate();
});
onBeforeUnmount(() => {
  pointer.cancel();
  cancelAnimationFrame(frameId);
  if (canvas.value) canvas.value.width = 0;
});

// Freeze an in-flight stroke before moving focus to the discard dialog.
function prepareExit() {
  pointer.commit();
  pointer.leave();
  editor.finishText();
  return history.scene.value.items.length > 0;
}

defineExpose({ ...editor.api, prepareExit });
</script>

<template>
  <div class="annotation-layer" :class="{ pass: tool === 'none' }" @pointerdown.stop @dblclick.stop>
    <canvas
      ref="canvas"
      :width="previewSize.width"
      :height="previewSize.height"
      :style="{ cursor }"
      :aria-label="tr('截图标注', 'Screenshot annotations')"
      @pointerdown="pointer.down"
      @pointerenter="pointer.hover"
      @pointermove="pointer.move"
      @pointerleave="pointer.leave"
      @pointerup="pointer.up"
      @pointercancel="pointer.cancel"
      @lostpointercapture="pointer.cancel"
      @dblclick="pointer.doubleClick"
    />
    <i v-if="brush" class="brush-tip" :class="{ fine: brush.fine, center: brush.center }" :style="brush.style" aria-hidden="true" />
    <textarea
      v-if="editing && tool !== 'none'"
      ref="input"
      :value="editing.text"
      :style="textareaStyle(editing, bounds, scale)"
      :aria-label="tr('编辑标注文字', 'Edit annotation text')"
      wrap="off"
      spellcheck="false"
      @input="editor.inputText(($event.target as HTMLTextAreaElement).value)"
      @blur="blurText"
    />
  </div>
</template>

<style scoped>
.annotation-layer {
  position: absolute;
  inset: 0;
  overflow: hidden;
  user-select: none;
  touch-action: none;
  /* Match the exported canvas when a local hand only ships its regular face. */
  font-synthesis: weight style;
}
.annotation-layer.pass {
  pointer-events: none;
}
canvas {
  display: block;
  width: 100%;
  height: 100%;
}
.brush-tip {
  position: absolute;
  top: 0;
  left: 0;
  pointer-events: none;
  box-shadow: 0 0 0 1px #142032c9, 0 0 0 2px #ffffffde;
  will-change: transform;
}
.brush-tip::after {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  border-radius: 50%;
}
.brush-tip.center::after {
  content: "";
  width: 2px;
  height: 2px;
  background: #101827c4;
  box-shadow: 0 0 0 1px #fffd;
}
.brush-tip.fine::after {
  content: "";
  width: 14px;
  height: 14px;
  border: 1px dashed #172033a8;
  filter: drop-shadow(0 0 1px #fff);
}
textarea {
  position: absolute;
  transform-origin: top left;
  margin: 0;
  padding: 0;
  overflow: hidden;
  border: 0;
  resize: none;
  outline: 1px dashed var(--theme-accent);
  background: transparent;
  caret-color: currentColor;
  user-select: text;
  cursor: text;
}
</style>
