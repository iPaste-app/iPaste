<script setup lang="ts">
import { computed, ref, useId } from "vue";
import "../capture.css";
import { glyph, icon } from "../glyphs";
import { tr } from "../text";
import { applyPreset, type Effects, type Preset, type Quality, type RecordingMode, type RecordingSettings } from "./options";
import EffectControls from "./controls/EffectControls.vue";
import EffectPreview from "./controls/EffectPreview.vue";
import RecordingChoices from "./controls/RecordingChoices.vue";

const props = defineProps<{ mode: RecordingMode }>();
const settings = defineModel<RecordingSettings>({ required: true });
const outputId = useId();
const expanded = ref(false);
const encoding = computed(() => settings.value[props.mode]);
const tutorial = icon("M1.7 7.3 10 3.2l8.3 4.1L10 11.4ZM4.7 9v4.6q5.3 4.1 10.6 0V9M18.3 7.3v6");
const edge = icon("M2.2 4v12M17.8 4v12M4.7 10h10.6M7.5 7.2 4.7 10l2.8 2.8M12.5 7.2l2.8 2.8-2.8 2.8");
const presets = computed(() => [
  ["original", tr("原始", "Original"), glyph.screen], ["demo", tr("演示", "Demo"), glyph.pointer],
  ["tutorial", tr("教程", "Tutorial"), tutorial], ["custom", tr("自定义", "Custom"), glyph.size],
] as const);
const rates = computed(() => (props.mode === "gif" ? [5, 8, 10, 15, 20] : [15, 24, 30, 60])
  .map(value => [value, String(value)] as const));
const edges = computed(() => (props.mode === "gif" ? [0, 1080, 720, 480] : [0, 3840, 2560, 1920, 1280])
  .map(value => [value, value ? String(value) : tr("原始", "Original")] as const));
const qualities = computed(() => {
  const items: [Quality, string][] = [["low", tr("低", "Low")], ["standard", tr("标准", "Standard")], ["high", tr("高", "High")]];
  if (props.mode === "video") items.push(["ultra", tr("极高", "Ultra")]);
  return items;
});
const countdowns = computed(() => [[0, tr("关闭", "Off")], [3, "3 s"], [5, "5 s"], [10, "10 s"]] as const);
const summary = computed(() => {
  const { fps, edge, quality } = encoding.value;
  return [`${fps} fps`, edge ? `${edge} px` : tr("原始", "Original"), qualities.value.find(([id]) => id === quality)?.[1],
    settings.value.countdown ? `${settings.value.countdown} s` : null].filter(Boolean).join(" · ");
});

function selectPreset(preset: Preset) {
  settings.value = applyPreset(settings.value, preset);
}
function setEncoding(patch: Partial<RecordingSettings[RecordingMode]>) {
  settings.value = { ...settings.value, [props.mode]: { ...encoding.value, ...patch } };
}
function setEffects(effects: Effects) {
  settings.value = { ...settings.value, preset: "custom", effects };
}
</script>

<template>
  <div class="recording-controls shot-palette" :lang="tr('zh', 'en')">
    <div class="layout">
      <div class="source">
        <RecordingChoices
          variant="presets" :label="tr('动效预设', 'Effect preset')" :items="presets"
          :model-value="settings.preset" @update:model-value="selectPreset"
        />
        <EffectPreview :effects="settings.effects" />
        <div class="output" :class="{ expanded }">
          <button type="button" class="disclosure" :aria-expanded="expanded" :aria-controls="outputId" @click="expanded = !expanded">
            <glyph.options :size="17" />{{ tr('录制参数', 'Output') }}
            <span>{{ summary }}</span><component :is="expanded ? glyph.up : glyph.down" :size="16" />
          </button>
          <div :id="outputId" class="parameters">
            <RecordingChoices
              :icon="glyph.gif" :label="tr('帧率', 'Frame rate')" unit="fps" :items="rates"
              :model-value="encoding.fps" @update:model-value="setEncoding({ fps: $event })"
            />
            <RecordingChoices
              :icon="edge" :label="tr('长边', 'Long edge')" unit="px" :items="edges"
              :model-value="encoding.edge" @update:model-value="setEncoding({ edge: $event })"
            />
            <RecordingChoices
              :icon="glyph.style" :label="tr('画质', 'Quality')" :items="qualities"
              :model-value="encoding.quality" @update:model-value="setEncoding({ quality: $event })"
            />
            <RecordingChoices
              :icon="glyph.timer" :label="tr('倒计时', 'Countdown')" :items="countdowns"
              :model-value="settings.countdown" @update:model-value="settings = { ...settings, countdown: $event }"
            />
          </div>
        </div>
      </div>
      <EffectControls class="inspector" :model-value="settings.effects" @update:model-value="setEffects" />
    </div>
  </div>
</template>

<style scoped>
.recording-controls {
  container: recording / inline-size;
  width: 100%;
  min-width: 0;
  color: var(--shot-text);
  background: var(--shot-panel);
  font-size: 12px;
  line-height: 1.45;
  font-variant-numeric: tabular-nums;
  user-select: none;
  cursor: default;
}
.recording-controls :deep(button:focus-visible) { outline: 2px solid var(--shot-key); outline-offset: -2px; }
.layout { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.09fr); gap: 18px; }
.source, .parameters { display: grid; grid-template-columns: minmax(0, 1fr); gap: 13px; }
.source { align-self: start; position: sticky; top: 0; }
.parameters { padding-top: 3px; --caption-width: 80px; }
.recording-controls[lang=en] .parameters { --caption-width: 106px; }
.inspector { min-width: 0; padding-inline-start: 18px; border-inline-start: 1px solid var(--shot-border); }
.disclosure { display: none; }
@container recording (width < 668px) {
  .layout { grid-template-columns: minmax(0, 1fr); gap: 12px; }
  .source { position: static; gap: 10px; }
  .inspector { padding-inline-start: 0; border: 0; }
  .output { border-bottom: 1px solid var(--shot-border); }
  .disclosure {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    min-height: 34px;
    margin-bottom: 6px;
    border-radius: 6px;
    font-weight: 550;
  }
  .disclosure span { margin-inline-start: auto; color: var(--shot-muted); font-size: 11px; font-weight: 450; overflow-wrap: anywhere; }
  .disclosure svg { color: var(--shot-icon); flex: none; }
  .disclosure:hover, .disclosure:hover svg { color: var(--shot-key); }
  .parameters { padding-bottom: 13px; gap: 9px; }
  .output:not(.expanded) .parameters { display: none; }
}
</style>
