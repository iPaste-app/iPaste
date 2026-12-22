<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import { glyph } from "../../capture/glyphs";
import RecordingControls from "../../capture/recording/RecordingControls.vue";
import {
  defaultRecordingSettings, loadRecordingSettings, recordingStorage, saveRecordingSettings,
  type RecordingMode, type RecordingSettings,
} from "../../capture/recording/options";
import { tr } from "../../capture/text";

const modes = ["gif", "video"] as const;
const mode = ref<RecordingMode>("gif");
const current = shallowRef(loadRecordingSettings());
// Only edits from this view go through the setter. A recording started in
// another window may update the same preferences while this view stays open.
const settings = computed<RecordingSettings>({
  get: () => current.value,
  set(next) {
    current.value = next;
    saveRecordingSettings(next);
  },
});

function restoreDefaults() {
  settings.value = defaultRecordingSettings();
}

function syncSettings(event: StorageEvent) {
  if (event.key !== recordingStorage && event.key !== null) return;
  if (event.storageArea && event.storageArea !== localStorage) return;
  current.value = loadRecordingSettings();
}

onMounted(() => window.addEventListener("storage", syncSettings));
onBeforeUnmount(() => window.removeEventListener("storage", syncSettings));
defineExpose({ restoreDefaults });
</script>

<template>
  <div class="recording-preferences">
    <div class="recording-modes" role="group" :aria-label="tr('录制类型', 'Recording mode')">
      <button v-for="item in modes" :key="item" type="button" :aria-pressed="mode === item" @click="mode = item">
        <component :is="glyph[item]" :size="17" />{{ item === 'gif' ? 'GIF' : tr('视频', 'Video') }}
      </button>
    </div>
    <div class="recording-scroll">
      <RecordingControls v-model="settings" :mode="mode" />
    </div>
  </div>
</template>

<style scoped>
.recording-preferences {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
  color-scheme: light dark;
}
.recording-modes {
  display: flex;
  flex: none;
  margin-inline: var(--inset);
  border-bottom: 1px solid var(--shot-border);
}
button {
  position: relative;
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-width: 0;
  min-height: 38px;
  color: var(--shot-icon);
  font-weight: 600;
}
button:focus-visible { outline-offset: -2px; }
button:hover, button[aria-pressed="true"] { color: var(--shot-key); }
button[aria-pressed="true"]::after {
  content: "";
  position: absolute;
  bottom: -1px;
  width: min(70%, 72px);
  height: 2px;
  border-radius: 2px;
  background: currentColor;
}
.recording-scroll {
  flex: 1;
  min-width: 0;
  min-height: 0;
  padding: 12px var(--inset) 18px;
  overflow: hidden auto;
  overscroll-behavior: contain;
  touch-action: pan-y;
  --scroll-thumb: color-mix(in srgb, var(--shot-muted) 45%, transparent);
  --scroll-thumb-hover: var(--shot-muted);
  overflow-wrap: anywhere;
}
</style>
