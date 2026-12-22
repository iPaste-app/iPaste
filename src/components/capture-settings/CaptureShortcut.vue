<script setup lang="ts">
import { computed } from "vue";
import { Keyboard, RotateCcw } from "lucide-vue-next";
import { useShortcutRecorder } from "../../composables/useShortcutRecorder";
import { t } from "../../i18n";
import { formatShortcut } from "../../lib/format";

const { recording, saving, feedback, valueFor, canSave, startRecording, cancelRecording, restoreDefault, save } =
  useShortcutRecorder({ inMainPanel: true });
const keys = computed(() => formatShortcut(valueFor("capture")).split(" + ").filter(Boolean));

defineExpose({ recording, cancelRecording });
</script>

<template>
  <section class="shortcut">
    <div class="shortcut-row">
      <h3 id="capture-shortcut">{{ t("apps.capture.shortcut") }}</h3>
      <div class="shortcut-controls">
        <button
          type="button" class="record" :disabled="!!saving" :aria-pressed="!!recording"
          aria-labelledby="capture-shortcut capture-value" @click="recording ? cancelRecording() : startRecording('capture')"
        >
          <Keyboard :size="16" aria-hidden="true" />
          <span id="capture-value">
            <template v-if="recording">{{ t("settings.shortcuts.recording") }}</template>
            <template v-else-if="!keys.length">{{ t("settings.shortcuts.unset") }}</template>
            <template v-for="(key, index) in keys" v-else :key="index">
              <span v-if="index" class="plus">+</span><kbd>{{ key }}</kbd>
            </template>
          </span>
        </button>
        <button
          type="button" class="restore" :disabled="!!saving" :aria-label="t('settings.shortcuts.restoreDefault')"
          :data-tooltip="t('settings.shortcuts.restoreDefault')" @click="restoreDefault('capture')"
        >
          <RotateCcw :size="15" aria-hidden="true" />
        </button>
        <button type="button" class="save" :disabled="!!recording || !canSave('capture')" @click="save('capture')">
          {{ t(saving ? "common.saving" : "common.save") }}
        </button>
      </div>
    </div>
    <p v-if="feedback" :role="feedback.error ? 'alert' : 'status'">{{ feedback.text }}</p>
  </section>
</template>

<style scoped>
.shortcut { padding-block: 12px; border-bottom: 1px solid #e8edf4; }
.shortcut-row, .shortcut-controls, .record, #capture-value { display: flex; align-items: center; gap: 6px; }
.shortcut-row { flex-wrap: wrap; justify-content: space-between; }
h3 { font-weight: 600; }
.shortcut-controls { flex: 1 1 236px; max-width: 340px; min-width: 0; }
button { min-height: 32px; border-radius: 6px; transition: background-color 160ms, border-color 160ms; }
button:disabled { cursor: default; }
.record {
  min-width: 0;
  flex: 1;
  border: 1px solid #dbe3ee;
  padding: 5px 8px;
  font-size: 12px;
  text-align: left;
}
.record svg { color: #64748b; flex: none; }
.record:hover, .record[aria-pressed="true"] { border-color: #60a5fa; background: #eff6ff; color: #1d4ed8; }
#capture-value { min-width: 0; flex-wrap: wrap; gap: 3px; overflow-wrap: anywhere; }
kbd { font: inherit; font-weight: 600; line-height: 18px; }
.plus { color: #94a3b8; }
.restore { display: grid; width: 30px; place-items: center; color: #64748b; }
.restore:hover { color: #2563eb; background: #eff6ff; }
.save { max-width: 42%; padding: 4px 10px; color: #1d4ed8; background: #eaf2ff; font-weight: 600; overflow-wrap: anywhere; }
.save:enabled:hover { background: #dbeafe; }
.save:disabled { color: #8492a6; background: #f1f5f9; }
p { margin-top: 6px; font-size: 12px; color: #047857; overflow-wrap: anywhere; }
p[role="alert"] { color: #b91c1c; }
</style>
