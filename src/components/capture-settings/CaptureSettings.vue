<script setup lang="ts">
import { computed, defineAsyncComponent, nextTick, onBeforeUnmount, ref } from "vue";
import { ChevronLeft, ChevronRight } from "lucide-vue-next";
import { glyph } from "../../capture/glyphs";
import { tr } from "../../capture/text";
import { t } from "../../i18n";
import { ipasteApi } from "../../lib/ipasteApi";
import { desktopPlatform } from "../../lib/platform";
import { useIpasteStore } from "../../stores/ipasteStore";
import CaptureShortcut from "./CaptureShortcut.vue";
import ToolbarEditor from "./ToolbarEditor.vue";

const RecordingPreferences = defineAsyncComponent(async () => (await import("./RecordingPreferences.vue")).default);
const emit = defineEmits<{ back: [] }>();
const store = useIpasteStore();
const { isWayland } = desktopPlatform();
const shortcut = ref<InstanceType<typeof CaptureShortcut>>();
const toolbar = ref<InstanceType<typeof ToolbarEditor>>();
const scrollArea = ref<HTMLElement>();
const preferences = ref<InstanceType<typeof RecordingPreferences>>();
const backButton = ref<HTMLButtonElement>();
const recordingEntry = ref<HTMLButtonElement>();
const recordingOpen = ref(false);
const recordingTitle = computed(() => tr("录制设置", "Recording settings"));
const resetTitle = computed(() => tr("恢复默认", "Restore defaults"));
const backTitle = computed(() => recordingOpen.value
  ? tr("返回截图设置", "Back to Screenshot settings")
  : t("appCenter.back"));
const starting = ref(false);
const startFailed = ref(false);
let disposed = false;

onBeforeUnmount(() => { disposed = true; });

async function startCapture() {
  if (starting.value || shortcut.value?.recording) return;
  starting.value = true;
  startFailed.value = false;
  store.error = null;
  try {
    await ipasteApi.startCapture();
  } catch {
    // Starting a capture can hide the main panel before the command settles.
    if (disposed) store.error = t("apps.capture.startFailed");
    else startFailed.value = true;
  } finally {
    starting.value = false;
  }
}

function showRecording(open: boolean) {
  if (open) {
    shortcut.value?.cancelRecording();
    toolbar.value?.cancelDrag();
  }
  recordingOpen.value = open;
  void nextTick(() => (open ? backButton : recordingEntry).value?.focus({ preventScroll: true }));
}

function back() {
  if (recordingOpen.value) showRecording(false);
  else emit("back");
}

// macOS can forward panel keys without dispatching a DOM keyboard event.
function handleNativePanelKey(key: string) {
  if (key === "Escape" && !shortcut.value?.cancelRecording() && !toolbar.value?.cancelDrag()) back();
  return true;
}

// The panel's capture-phase handler skips inputs. Let inline editors consume
// Escape first, and don't navigate twice for keys already handled by the panel.
function recordingEscape(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || event.repeat) return;
  event.preventDefault();
  showRecording(false);
}

defineExpose({ handleNativePanelKey });
</script>

<template>
  <section class="capture-settings" :class="{ 'shot-palette': recordingOpen }" aria-labelledby="capture-title">
    <header>
      <button
        ref="backButton" type="button" class="app-center-back-button"
        :aria-label="backTitle" :data-tooltip="backTitle" @click="back"
      >
        <ChevronLeft :size="16" aria-hidden="true" />
      </button>
      <h2 id="capture-title">{{ recordingOpen ? recordingTitle : t("apps.capture.name") }}</h2>
      <button
        v-if="recordingOpen" type="button" class="recording-reset" :disabled="!preferences"
        :aria-label="resetTitle" :data-tooltip="resetTitle" @click="preferences?.restoreDefaults()"
      >
        <glyph.reset :size="15" /><span>{{ resetTitle }}</span>
      </button>
      <button
        v-else type="button" class="start-capture" :disabled="starting || !!shortcut?.recording"
        :aria-busy="starting" @click="startCapture"
      >
        <glyph.region :size="16" />
        <span>{{ t("settings.shortcuts.capture.title") }}</span>
      </button>
    </header>
    <p v-if="startFailed && !recordingOpen" role="alert">{{ t("apps.capture.startFailed") }}</p>
    <RecordingPreferences v-if="recordingOpen" ref="preferences" @keydown.esc="recordingEscape" />
    <!-- Keep the toolbar, its scroll position and any shortcut draft intact. -->
    <div ref="scrollArea" class="settings-body" :hidden="recordingOpen">
      <CaptureShortcut v-if="!isWayland" ref="shortcut" />
      <button ref="recordingEntry" type="button" class="recording-entry" :disabled="starting" @click="showRecording(true)">
        <span class="recording-icon"><glyph.video :size="17" /></span>
        {{ recordingTitle }}
        <ChevronRight :size="16" aria-hidden="true" />
      </button>
      <ToolbarEditor ref="toolbar" :scroll-area="scrollArea" @pointerdown="shortcut?.cancelRecording()" />
    </div>
  </section>
</template>

<style scoped>
.capture-settings {
  --inset: clamp(10px, 3vw, 16px);
  container: capture-settings / inline-size;
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  background: var(--shot-panel, #fff);
  color: var(--shot-text, #202c40);
  font-size: 13px;
  line-height: 1.4;
}
header {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
  padding: 9px var(--inset);
  border-bottom: 1px solid var(--shot-border, #e2e8f0);
}
h2 { flex: 1; min-width: 0; font-size: 15px; font-weight: 700; overflow-wrap: anywhere; }
.start-capture {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 32px;
  max-width: 56%;
  padding: 5px 12px;
  border-radius: 7px;
  background: #2563eb;
  color: #fff;
  font-weight: 600;
  transition: background-color 160ms;
}
.start-capture svg { flex: none; }
.start-capture span { overflow-wrap: anywhere; }
.start-capture:hover { background: #1d4ed8; }
button:disabled { opacity: .55; cursor: default; }
.settings-body { min-width: 0; min-height: 0; overflow: hidden auto; padding: 0 var(--inset) 12px; }
.recording-entry {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 9px;
  padding-block: 10px;
  border-bottom: 1px solid #e8edf4;
  font-weight: 600;
  text-align: start;
  overflow-wrap: anywhere;
}
.recording-icon {
  display: grid;
  flex: none;
  place-items: center;
  width: 26px;
  height: 26px;
  border-radius: 7px;
  background: #eff6ff;
  color: #2563eb;
}
.recording-entry > svg { margin-inline-start: auto; color: #64748b; }
.recording-entry:enabled:hover, .recording-entry:enabled:hover > svg { color: #1d4ed8; }
.recording-entry:focus-visible { outline-offset: -2px; }
.shot-palette .app-center-back-button { background: var(--shot-panel); border-color: var(--shot-border); color: var(--shot-icon); }
.recording-reset {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 30px;
  padding-inline: 7px;
  border-radius: 6px;
  color: var(--shot-icon);
  font-size: 12px;
  font-weight: 500;
}
.shot-palette .app-center-back-button:hover, .recording-reset:enabled:hover { color: var(--shot-key); background: var(--shot-active); }
@container capture-settings (width < 350px) {
  .recording-reset { width: 32px; }
  .recording-reset span { display: none; }
}
[role="alert"] { margin: 8px var(--inset) 0; color: #b91c1c; }
</style>
