<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { dismissTooltipWithin } from "../../lib/tooltips";
import { controlGlyph } from "../controls/glyphs";
import { glyph } from "../glyphs";
import { context, newCanvas } from "../frame";
import { copyPng } from "../outputs/actions";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import ScrollBar from "./ScrollBar.vue";
import { duration, useLiveCapture, type LiveOptions } from "./useLiveCapture";
import "../capture.css";

const props = defineProps<LiveOptions>();
const emit = defineEmits<{ image: [canvas: HTMLCanvasElement]; close: [] }>();

async function decode(bytes: ArrayBuffer) {
  const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
  try {
    const canvas = newCanvas(bitmap);
    context(canvas).drawImage(bitmap, 0, 0);
    return canvas;
  } finally {
    bitmap.close();
  }
}

const scroll = props.mode === "scroll";
const hints = {
  scroll: tr("向上或向下滚动页面", "Scroll up or down"),
  paused: tr("已暂停", "Paused"),
  missed: tr("请滚回已截内容再继续", "Scroll back to resume"),
  limit: tr("已达长度上限", "Length limit reached"),
};
let feedback: ReturnType<typeof setTimeout>;
const { status, preview, busy, copied, error, canRetry, control, remaining, ink, switching, inkFailed, toggleInk } = useLiveCapture(props, decode, (canvas) => {
  if (canvas) emit("image", canvas);
  else if (copied.value) feedback = setTimeout(() => emit("close"), 720);
  else emit("close");
}, copyPng, scroll ? hints : undefined);
const toggle = computed(() => status.value?.paused ? tr("继续", "Resume") : tr("暂停", "Pause"));
const cancel = computed(() => status.value?.finished ? tr("放弃录制", "Discard recording") : tr("取消", "Cancel"));
const warn = computed(() => error.value || inkFailed.value || status.value?.limited);
const format = props.recording?.format.toUpperCase() ?? (props.mode === "gif" ? "GIF" : "MP4");
const frameRate = computed(() => {
  const state = status.value;
  const target = props.recording?.fps;
  if (!state || state.fps == null || !target || format !== "MP4" || error.value) return;
  const low = !state.paused && state.elapsed >= 2500 && state.fps < target * .85;
  const value = `${state.fps.toFixed(1)} fps`;
  const ms = state.frameMs;
  const timings = ms && tr(
    `采集 ${ms.capture.toFixed(1)} · 合成 ${ms.compose.toFixed(1)} · 编码 ${ms.encode.toFixed(1)} ms`,
    `Grab ${ms.capture.toFixed(1)} · Mix ${ms.compose.toFixed(1)} · Encode ${ms.encode.toFixed(1)} ms`,
  );
  const tip = state.finished ? tr(`平均 ${value}`, `Average: ${value}`)
    : [tr(`实际 ${value} · 目标 ${target} fps`, `${value} · Target: ${target} fps`), timings].filter(Boolean).join("\n");
  return { low, value, tip };
});
const inks = [
  ["pen", glyph.pen, tr("临时画笔", "Pen")], ["arrow", glyph.arrow, tr("临时箭头", "Arrow")],
  ["rectangle", glyph.rect, tr("临时矩形", "Rectangle")],
] as const;
const message = computed(() => {
  const state = status.value;
  if (error.value === "overlap") return tr("将控制条拖出选区", "Move controls outside the region");
  if (error.value === "area") return tr("请重新选择有效区域", "Select a valid area");
  if (error.value === "save") return tr("未能保存，请重试", "Save failed. Retry");
  if (error.value === "extension") return tr(`请使用 .${format.toLowerCase()} 后缀`, `Use the .${format.toLowerCase()} extension`);
  if (error.value === "copy") return tr("复制失败，请重试", "Copy failed. Retry");
  if (error.value === "encoder") return tr("编码失败，请调整录制参数", "Encoder failed. Adjust recording settings");
  if (error.value === "input") return tr("鼠标效果不可用", "Pointer effects unavailable");
  if (error.value === "interrupted") return tr("录制中断，已暂停", "Recording interrupted and paused");
  if (error.value) return tr("采集失败", "Capture failed");
  if (remaining.value) return tr(`${remaining.value} 秒后开始`, `Starting in ${remaining.value}s`);
  if (!state) return tr("正在准备…", "Preparing…");
  if (state.limited) return scroll ? hints.limit : tr("已达文件上限", "File limit reached");
  if (state.finished) return tr("录制已结束", "Stopped");
  if (state.paused) return hints.paused;
  if (inkFailed.value) return tr("标注不可用，录制继续", "Drawing unavailable. Still recording");
  if (ink.value !== "off") return tr("再次点击退出标注", "Click again to stop drawing");
  if (!scroll) return tr("录制中", "Recording");
  return state.missed ? hints.missed : hints.scroll;
});
function hideTips() { dismissTooltipWithin(document.body); }
function move(event: PointerEvent) {
  if (!busy.value && event.button === 0) void getCurrentWindow().startDragging().catch(() => undefined);
}
const discarding = ref(false);
let resumeOnKeep = false;
let unlisten: (() => void) | undefined;
let disposed = false;
async function keepScroll() {
  if (busy.value) return;
  discarding.value = false;
  if (resumeOnKeep && !status.value?.limited && !error.value) await control("resume");
}
async function escapeScroll() {
  if (disposed || busy.value || copied.value) return;
  if (discarding.value) return keepScroll();
  hideTips();
  resumeOnKeep = !status.value?.paused && !error.value;
  // Wait for any in-flight wheel frames before deciding if there is work to lose.
  if (resumeOnKeep) await control("pause");
  if (disposed) return;
  if ((status.value?.height ?? 0) <= props.area.height) return control("cancel");
  discarding.value = true;
}
function keydown(event: KeyboardEvent) {
  if (event.key !== "Escape" || event.isComposing || event.defaultPrevented || event.repeat ||
      event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  void escapeScroll();
}
onMounted(async () => {
  if (!scroll) return;
  window.addEventListener("keydown", keydown);
  unlisten = await getCurrentWindow().listen("capture-scroll-escape", () => void escapeScroll());
  if (disposed) unlisten();
});
onBeforeUnmount(() => {
  disposed = true;
  window.removeEventListener("keydown", keydown);
  unlisten?.();
  clearTimeout(feedback);
  hideTips();
});
</script>

<template>
  <div class="shot-root live-root" @contextmenu.prevent @pointerdown.capture="hideTips">
    <ScrollBar v-if="scroll" :area="area" :status="status" :preview="preview" :message="message" :error="error"
      :busy="busy" :copied="copied" :can-retry="canRetry" :discarding="discarding" @keep="keepScroll" @control="control" @move="move" />
    <section v-else class="live-bar shot-shell" :class="{ warn: !!warn }" :aria-label="tr('屏幕录制', 'Screen recording')">
      <div class="readout" @pointerdown="move">
        <glyph.grip class="grip" :size="15" />
        <strong>{{ duration(status?.elapsed ?? 0) }} <small>{{ format }}</small></strong>
      </div>
      <div class="state" data-tooltip-overflow="span" @pointerdown="move">
        <controlGlyph.alert v-if="warn" :size="14" />
        <i v-else :class="{ idle: !status || status.paused, counting: remaining }" />
        <span role="status">{{ message }}</span>
        <small v-if="frameRate" class="fps" :class="{ low: frameRate.low }" :data-tooltip="frameRate.tip" :aria-label="frameRate.tip">{{ frameRate.value }}</small>
      </div>
      <div class="actions">
        <ShotButton v-if="canRetry" primary :icon="glyph.retake" :label="tr('重试', 'Retry')" :disabled="busy" @click="control('retry')" />
        <template v-else-if="remaining"><span class="count">{{ remaining }}</span><span class="shot-divider" /></template>
        <template v-else-if="error !== 'encoder' && (status || !error)">
          <template v-if="status && !status.finished">
            <ShotButton v-for="[tool, icon, label] in inks" :key="tool" :icon="icon" :label="label" :active="ink === tool"
              :disabled="switching || busy || status.paused || status.limited" @click="toggleInk(tool)" />
            <span class="shot-divider" />
          </template>
          <ShotButton v-if="!status?.finished" :icon="status?.paused ? glyph.play : glyph.pause" :label="toggle" :disabled="busy || !status || status.limited" @click="control(status?.paused ? 'resume' : 'pause')" />
          <ShotButton v-if="status?.finished" primary :icon="glyph.save" :label="tr('另存为', 'Save as')" :disabled="busy" @click="control('save')" />
          <ShotButton v-else class="stop" :icon="glyph.stop" :label="tr('结束录制', 'Stop recording')" :disabled="busy || !status" @click="control('stop')" />
          <span class="shot-divider" />
        </template>
        <ShotButton class="shot-cancel" :icon="glyph.close" :label="cancel" :disabled="busy" @click="control('cancel')" />
      </div>
    </section>
  </div>
</template>

<style scoped>
.live-root { padding: 3px; }
.live-bar {
  display: grid;
  height: 100%;
  grid-template: 'title actions' 1fr 'state actions' 1fr / minmax(0, 1fr) auto;
  padding: 6px 9px;
  gap: 0 6px;
  border: 1px solid var(--shot-border);
  box-shadow: 0 1px 4px #0a14252b;
  font-variant-numeric: tabular-nums;
}
.readout, .state, .actions { display: flex; align-items: center; min-width: 0; }
.readout, .state { cursor: grab; gap: 6px; }
.readout:active, .state:active { cursor: grabbing; }
.readout { grid-area: title; }
.grip { color: var(--shot-muted); }
strong { font-weight: 640; font-size: 14px; white-space: nowrap; }
small { color: var(--shot-muted); margin-left: 2px; font-size: 11px; font-weight: 500; }
.state { grid-area: state; color: var(--shot-muted); padding-left: 22px; font-size: 11px; }
.state i { flex: none; width: 6px; height: 6px; border-radius: 50%; background: #f44757; }
.state i.idle { background: var(--shot-muted); }
.state i.counting { background: var(--shot-key); }
.count { min-width: 32px; height: 32px; display: grid; place-items: center; border-radius: 50%; color: var(--shot-key); background: var(--shot-active); font-size: 17px; font-weight: 700; }
.state span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.fps { flex: none; margin-left: 0; white-space: nowrap; }
.fps.low { color: #ac5c09; font-weight: 620; }
:global(body:has(.live-bar) .global-tooltip-text) { white-space: pre-line; font-variant-numeric: tabular-nums; }
.warn .state { color: #b5680c; }
.actions { grid-area: actions; gap: 3px; justify-content: space-between; }
.actions :deep(.shot-button) { width: 32px; padding: 0; }
.actions .stop { color: #ed344a; background: #f54e5d14; }
.actions .stop:not(:disabled):hover, .actions .shot-cancel:not(:disabled):hover { color: #dc293a; background: #ff536120; }
.actions .stop :deep(svg) { width: 16px; }
@media (prefers-color-scheme: dark) { .warn .state, .fps.low { color: #ffc273; } }
</style>
