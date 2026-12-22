<script setup lang="ts">
import { computed } from "vue";
import type { Rect } from "../geometry";
import { glyph } from "../glyphs";
import { controlGlyph } from "../controls/glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import { useDialogFocus } from "../useDialogFocus";
import { saveRecordingSettings, type RecordingMode, type RecordingPlan } from "./options";
import { useRecordingPlan } from "./useRecordingPlan";
import RecordingControls from "./RecordingControls.vue";

const props = defineProps<{ mode: RecordingMode; area: Rect }>();
const emit = defineEmits<{ close: []; start: [plan: RecordingPlan, countdown: number] }>();
const { panel, onKey } = useDialogFocus(() => emit("close"));
const { settings, plan, size, ready, check, useAvi, recheck } = useRecordingPlan(props.mode, props.area);
const title = props.mode === "gif" ? tr("录制 GIF", "Record GIF") : tr("屏幕录制", "Record video");
const format = computed(() => plan.value.format === "mp4" ? "MP4 · H.264" : plan.value.format.toUpperCase());
function start() {
  if (!ready.value) return;
  saveRecordingSettings(settings.value);
  emit("start", plan.value, settings.value.countdown);
}
</script>

<template>
  <div class="stage" @pointerdown.left.self="emit('close')" @wheel.stop @dblclick.stop
    @keydown.stop="($event.key !== 'Escape' || !$event.repeat) && onKey($event)" @keyup.stop>
    <section ref="panel" class="shot-shell recording-setup" tabindex="-1" role="dialog" aria-modal="true" :aria-label="title">
      <header>
        <component :is="glyph[mode]" :size="21" />
        <h2>{{ title }}</h2>
        <span>{{ area.width }} × {{ area.height }}</span>
        <ShotButton :icon="glyph.close" :label="tr('关闭', 'Close')" @click="emit('close')" />
      </header>
      <div class="scroll"><RecordingControls v-model="settings" :mode="mode" /></div>
      <div v-if="check === 'unavailable' || check === 'slow'" class="fallback" role="status">
        <controlGlyph.alert :size="16" />
        <span>{{ useAvi ? tr('本次使用 AVI，文件会更大。', 'AVI makes larger files. This choice applies once.')
          : check === 'slow' ? tr('MP4 检查耗时较长，可继续等待或改用 AVI。', 'MP4 check is taking longer. Keep waiting or use AVI.')
          : tr('当前参数下 MP4 编码不可用，可降低尺寸或帧率后重试。', 'MP4 unavailable. Try a smaller size or lower frame rate.') }}</span>
        <button v-if="!useAvi" type="button" :aria-label="tr('改用 AVI', 'Use AVI')" @click="useAvi = true">{{ tr('改用 AVI', 'Use AVI') }}</button>
        <button v-if="check !== 'slow' || useAvi" type="button" @click="recheck">{{ tr('重试 MP4', 'Retry MP4') }}</button>
      </div>
      <footer>
        <div class="details" role="status">
          <template v-if="check === 'checking'"><controlGlyph.busy class="pending" :size="15" />{{ tr('正在检查 MP4 编码…', 'Checking MP4 support…') }}</template>
          <template v-else-if="check === 'oversize'">{{ tr('画面过大，请调低长边尺寸', 'Reduce the output size') }}</template>
          <template v-else-if="check === 'area'">{{ tr('显示器已变化，请重新框选', 'Display changed. Select the region again.') }}</template>
          <template v-else-if="ready">
            <b>{{ format }}</b><span>{{ size.width }} × {{ size.height }}</span><span>{{ plan.fps }} fps</span>
            <span v-if="mode === 'video'">{{ tr('无声', 'No audio') }}</span>
          </template>
        </div>
        <div class="buttons">
          <button class="shot-button" type="button" @click="emit('close')">{{ tr('取消', 'Cancel') }}</button>
          <button class="shot-button primary start-recording" type="button" :aria-label="tr('开始录制', 'Start recording')" :disabled="!ready" @click="start">
            <i aria-hidden="true" />{{ tr('开始录制', 'Start recording') }}
          </button>
        </div>
      </footer>
    </section>
  </div>
</template>

<style scoped>
.stage { position: absolute; inset: 0; display: grid; place-items: center; padding: 14px; grid-template: minmax(0, 1fr) / minmax(0, 1fr); }
.recording-setup {
  display: flex; flex-direction: column; container: setup / inline-size;
  width: min(828px, 100%); max-height: 100%; min-height: 0; border-radius: 17px;
  box-shadow: 0 0 0 1px #0b1b321a, 0 8px 24px #0b172a26, 0 26px 76px #08142742;
  overflow: hidden; outline: none; font-variant-numeric: tabular-nums;
}
header, footer, .details, .buttons, .fallback { display: flex; align-items: center; gap: 10px; flex: none; }
header { padding: 13px 14px 13px 22px; border-bottom: 1px solid var(--shot-border); }
header > svg { color: var(--shot-key); }
h2 { font-size: 15px; font-weight: 650; }
header > span { color: var(--shot-muted); }
header .shot-button { margin-inline-start: auto; }
.scroll { min-height: 0; overflow: hidden auto; padding: 19px 22px 21px; overscroll-behavior: contain; touch-action: pan-y; scrollbar-width: thin; scrollbar-color: color-mix(in srgb, var(--shot-muted) 38%, transparent) transparent; }
.scroll::-webkit-scrollbar { width: 7px; }
.scroll::-webkit-scrollbar-thumb { border-radius: 8px; background: color-mix(in srgb, var(--shot-muted) 35%, transparent); }
footer { justify-content: space-between; border-top: 1px solid var(--shot-border); padding: 13px 21px; flex-wrap: wrap; }
.details { flex: 1 1 auto; color: var(--shot-muted); gap: 6px 12px; flex-wrap: wrap; }
.details b { color: var(--shot-icon); font-weight: 610; }
.details span { white-space: nowrap; }
.buttons { margin-inline-start: auto; gap: 7px; }
.buttons .shot-button { padding-inline: 15px; font-size: 13px; height: 34px; border-radius: 8px; }
.buttons .primary { font-weight: 600; gap: 8px; box-shadow: inset 0 1px 0 #ffffff24, 0 2px 4px #1649a224; }
.buttons i { display: block; width: 9px; height: 9px; border-radius: 50%; background: currentColor; }
.fallback { padding: 10px 21px; flex-wrap: wrap; background: var(--shot-hover); color: var(--shot-text); }
.fallback svg { color: #e29b23; }
.fallback span { flex: 1 1 180px; }
.fallback button { padding: 4px 6px; border-radius: 6px; color: var(--shot-key); font-weight: 600; }
.fallback button:hover { background: var(--shot-active); }
.pending { animation: rotate .9s linear infinite; }
@keyframes rotate { to { transform: rotate(360deg); } }
@container setup (width < 510px) {
  .scroll { padding: 13px; }
  header, footer, .fallback { padding: 10px 13px; }
  .details { font-size: 11px; gap: 5px 8px; }
  .details:empty { display: none; }
}
</style>
