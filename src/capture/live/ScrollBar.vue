<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { dismissTooltipWithin } from "../../lib/tooltips";
import type { Rect } from "../geometry";
import { glyph } from "../glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import type { Control, Status } from "./useLiveCapture";
import ScrollPreview from "./ScrollPreview.vue";

const props = defineProps<{
  area: Rect; status?: Status; preview: string; message: string;
  busy: boolean; copied: boolean; error: string; canRetry: boolean; discarding: boolean;
}>();
const emit = defineEmits<{ control: [action: Control]; keep: []; move: [event: PointerEvent] }>();
// Moving the editor under a stationary cursor fires both enter events. That
// is not a hover intention and would cover adjacent actions on this tiny bar.
const entered = ref(false);
function initialHover(event: MouseEvent) {
  if (!entered.value) dismissTooltipWithin(event.currentTarget as HTMLElement);
}
const extra = ref(false);
const dismissed = ref(false);
const failed = computed(() => props.error && !dismissed.value);
const retry = computed<Control>(() => {
  if (props.canRetry) return "retry";
  if (props.error === "copy" || props.error === "save") return props.error;
  return "resume";
});
watch(() => props.error, () => { dismissed.value = false; });
function toggleExtra() {
  if (!props.discarding && props.status && !props.busy && !failed.value) extra.value = !extra.value;
}
function move(event: PointerEvent) {
  if (!(event.target as Element).closest("button")) emit("move", event);
}
</script>

<template>
  <section class="scroll-stage" :aria-label="tr('长截图', 'Scrolling capture')" @contextmenu.prevent="toggleExtra">
    <!-- On Windows both the overview and hint are native pass-through layers,
         so not even a transparent WebView covers the page being scrolled. -->
    <ScrollPreview v-if="preview && !copied" :src="preview" :width="area.width" :height="status?.height || area.height"
      :viewport-top="status?.missed ? undefined : status?.viewportTop" :viewport-height="area.height" :message="message" @pointerdown="move" />
    <div v-if="copied" class="receipt" role="status">
      <glyph.check :size="17" />{{ tr("已添加到剪贴板", "Copied to clipboard") }}
    </div>
    <div v-else-if="discarding" class="strip shot-shell discard" role="alertdialog" :aria-label="tr('放弃长截图？', 'Discard capture?')">
      <span>{{ tr("放弃长截图？", "Discard?") }}</span>
      <button type="button" :disabled="busy" @click="emit('keep')">{{ tr("保留", "Keep") }}</button>
      <button type="button" class="cancel" :disabled="busy" @click="emit('control', 'cancel')">{{ tr("放弃", "Discard") }}</button>
    </div>
    <div v-else class="strip shot-shell shot-strip" role="toolbar" :aria-label="tr('长截图操作', 'Scrolling capture actions')"
      @pointerdown="move" @pointerover="initialHover" @mouseover="initialHover"
      @pointermove="entered = true" @pointerleave="entered = true">
      <template v-if="failed">
        <span class="failure" role="alert" data-tooltip-overflow>{{ message }}</span>
        <ShotButton v-if="status || canRetry" :icon="glyph.retake" :disabled="busy" :label="tr('重试', 'Retry')" @click="emit('control', retry)" />
        <ShotButton v-if="status" :icon="glyph.goBack" :disabled="busy" :label="tr('返回', 'Back')" @click="dismissed = true" />
        <ShotButton v-else class="shot-cancel" :icon="glyph.close" :disabled="busy" :label="tr('取消', 'Cancel')" @click="emit('control', 'cancel')" />
      </template>
      <template v-else-if="extra">
        <glyph.grip class="grip" :size="16" />
        <ShotButton :icon="glyph.goBack" :disabled="busy" :label="tr('返回', 'Back')" @click="extra = false" />
        <ShotButton :icon="glyph.undo" :disabled="busy || !status?.canUndo" :label="tr('撤回上次拼接', 'Undo last stitch')" @click="emit('control', 'undo')" />
        <ShotButton :icon="status?.paused ? glyph.play : glyph.pause" :disabled="busy || status?.limited"
          :label="status?.paused ? tr('继续', 'Resume') : tr('暂停', 'Pause')" @click="emit('control', status?.paused ? 'resume' : 'pause')" />
        <span class="shot-divider" />
        <ShotButton primary :icon="glyph.check" :disabled="busy" :label="tr('复制并完成', 'Copy and finish')" @click="emit('control', 'copy')" />
      </template>
      <template v-else>
        <ShotButton v-if="status?.paused && !status.limited" :icon="glyph.play" :disabled="busy" :label="tr('继续', 'Resume')" @click="emit('control', 'resume')" />
        <glyph.grip v-else class="grip" :size="16" />
        <ShotButton :icon="glyph.pen" :disabled="busy || !status" :label="tr('完成并编辑', 'Finish and edit')" @click="emit('control', 'stop')" />
        <ShotButton :icon="glyph.save" :disabled="busy || !status" :label="tr('另存为', 'Save as')" @click="emit('control', 'save')" />
        <span class="shot-divider" />
        <ShotButton class="shot-cancel" :icon="glyph.close" :disabled="busy" :label="tr('取消', 'Cancel')" @click="emit('control', 'cancel')" />
        <ShotButton primary :icon="glyph.check" :disabled="busy || !status" :label="tr('复制并完成', 'Copy and finish')" @click="emit('control', 'copy')" />
      </template>
    </div>
  </section>
</template>

<style scoped>
.scroll-stage { height: 100%; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; gap: 8px; }
.strip, .receipt {
  display: flex;
  align-items: center;
  justify-content: space-evenly;
  width: min(100%, 212px);
  height: min(100%, 48px);
  flex: none;
  box-shadow: 0 1px 4px #0a142530, 0 0 0 1px #15233f0c;
  cursor: grab;
}
.strip.shot-strip { justify-content: space-between; }
.grip { color: var(--shot-muted); opacity: .65; }
.strip.discard { cursor: default; font-size: 12px; font-weight: 500; }
.discard button { padding: 7px 9px; border-radius: 6px; background: var(--shot-hover); }
.discard button:not(.cancel):hover { color: var(--shot-key); background: var(--shot-active); }
.discard .cancel { color: #e34951; }
.discard .cancel:not(:disabled):hover { background: #e3495114; }
.failure { flex: 1; min-width: 0; padding-left: 9px; color: var(--shot-text); line-height: 1.25; font-size: 12px; }
.receipt { width: fit-content; padding: 0 15px; gap: 7px; height: 38px; border-radius: 9px; background: #152035ee; color: white; font-size: 13px; cursor: default; }
.receipt svg { color: #5ce6a7; }
@media (prefers-color-scheme: dark) {
  .discard .cancel { color: #ff777e; }
}
@media (width > 300px) { .scroll-stage { flex-direction: row; } }
</style>
