<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { onBeforeUnmount, onMounted, shallowReactive } from "vue";
import { isInkTool, startStroke, type InkTool } from "./ink/paths";

interface Mark { id: number; paths: string[]; done: boolean }
interface Gesture {
  pointer: number;
  surface: HTMLElement;
  stroke: ReturnType<typeof startStroke>;
  mark: Mark;
}

const isWindows = (window.__IPASTE_DESKTOP__?.os ?? navigator.platform).toLowerCase().startsWith("win");
const initial = new URLSearchParams(location.search).get("tool");
let tool: InkTool = isInkTool(initial) ? initial : "pen";
const marks = shallowReactive<Mark[]>([]);
let gesture: Gesture | undefined;
let serial = 0;
let frame = 0;
let disposed = false;
let unlisten: (() => void) | undefined;

function remove(mark: Mark) {
  const index = marks.indexOf(mark);
  if (index !== -1) marks.splice(index, 1);
}

function release() {
  cancelAnimationFrame(frame);
  frame = 0;
  if (!gesture) return;
  const { surface, pointer } = gesture;
  gesture = undefined;
  if (surface.hasPointerCapture(pointer)) surface.releasePointerCapture(pointer);
}

function clear() {
  release();
  marks.length = 0;
}

function cancel() {
  if (gesture) remove(gesture.mark);
  release();
}

function down(event: PointerEvent) {
  if (event.button === 2) return clear();
  if (event.button !== 0 || !event.isPrimary || gesture) return;
  const surface = event.currentTarget as HTMLElement;
  try { surface.setPointerCapture(event.pointerId); }
  catch { return; } // The pointer may already be gone during a window switch.
  // A tool change during a drag applies to the next stroke only.
  const stroke = startStroke(tool, event);
  const mark = shallowReactive<Mark>({ id: ++serial, paths: stroke.paths(), done: false });
  if (marks.length >= 48) marks.shift();
  marks.push(mark);
  gesture = { surface, pointer: event.pointerId, stroke, mark };
}

function paint() {
  frame = 0;
  if (gesture) gesture.mark.paths = gesture.stroke.paths();
}

function move(event: PointerEvent) {
  if (!gesture || gesture.pointer !== event.pointerId) return;
  // A second mouse button during capture generates a move, not another down.
  if (event.buttons & 2) return clear();
  if (event.pointerType === "mouse" && !(event.buttons & 1)) return cancel();
  gesture.stroke.extend(event);
  if (!frame) frame = requestAnimationFrame(paint);
}

function up(event: PointerEvent) {
  if (!gesture || gesture.pointer !== event.pointerId) return;
  const { stroke, mark } = gesture;
  stroke.extend(event);
  mark.paths = stroke.paths();
  if (mark.paths.length) mark.done = true;
  else remove(mark);
  release();
}

function interrupted(event: PointerEvent) {
  if (gesture?.pointer === event.pointerId) cancel();
}

function contextMenu(event: MouseEvent) {
  event.preventDefault();
  event.stopPropagation();
  if (event.button === 2) clear();
}

onMounted(async () => {
  // The WebView may target the document rather than the surface after capture.
  window.addEventListener("contextmenu", contextMenu, true);
  window.addEventListener("blur", cancel);
  try {
    unlisten = await getCurrentWebviewWindow().listen<string>("capture-ink-tool", ({ payload }) => {
      if (isInkTool(payload)) tool = payload;
    });
    if (disposed) {
      unlisten();
      return;
    }
    await invoke("live_ink_ready");
  } catch { /* The owner may destroy the window during setup. */ }
});

onBeforeUnmount(() => {
  disposed = true;
  unlisten?.();
  window.removeEventListener("contextmenu", contextMenu, true);
  window.removeEventListener("blur", cancel);
  clear();
});
</script>

<template>
  <div
    class="ink-surface" :class="{ windows: isWindows }"
    @pointerdown.stop.prevent="down" @pointermove.stop.prevent="move"
    @pointerup.stop.prevent="up" @pointercancel.stop="interrupted" @lostpointercapture="interrupted"
    @mousedown.stop.prevent @click.stop.prevent @dblclick.stop.prevent @auxclick.stop.prevent
    @dragstart.stop.prevent @selectstart.prevent @wheel.stop.prevent
  >
    <svg aria-hidden="true" fill="none" stroke-linecap="round" stroke-linejoin="round">
      <g
        v-for="mark in marks" :key="mark.id" v-memo="[mark.paths, mark.done]"
        :class="{ fading: mark.done }" @animationend.self="remove(mark)"
      >
        <!-- Paint every outline first, so joined pen segments have no white seams. -->
        <g v-for="layer in ['rim', 'line']" :key="layer" :class="layer">
          <path v-for="(path, index) in mark.paths" :key="index" :d="path" />
        </g>
      </g>
    </svg>
  </div>
</template>

<style scoped>
.ink-surface {
  position: fixed;
  inset: 0;
  overflow: hidden;
  background: transparent;
  pointer-events: auto;
  cursor: crosshair;
  touch-action: none;
  overscroll-behavior: none;
  user-select: none;
  -webkit-user-select: none;
  -webkit-touch-callout: none;
  -webkit-tap-highlight-color: transparent;
}
/* Keep unpainted pixels hit-testable on Windows. */
.ink-surface.windows { background: #00000001; }
svg {
  --weight: clamp(3.75px, .32vmin, 6px);
  display: block;
  width: 100%;
  height: 100%;
  pointer-events: none;
}
.rim { stroke: #fffffff2; stroke-width: calc(var(--weight) + 2.6px); }
.line { stroke: #f03d43; stroke-width: var(--weight); }
.fading { animation: ink-out 640ms ease-in-out 3400ms forwards; }
@keyframes ink-out { from { opacity: 1; } to { opacity: 0; } }
</style>
