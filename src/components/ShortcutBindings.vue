<script setup lang="ts">
import { computed } from "vue";
import { AlertCircle, AppWindow, CheckCircle2, Grid2X2, Keyboard, NotebookPen, RotateCcw, Save } from "lucide-vue-next";
import { useShortcutRecorder } from "../composables/useShortcutRecorder";
import { d } from "../documents/labels";
import { t } from "../i18n";
import { formatShortcut } from "../lib/format";
import type { ShortcutTarget } from "../lib/shortcuts";

const props = defineProps<{ targets: readonly ShortcutTarget[]; disabled?: boolean }>();
const { recording, saving, feedback, valueFor, canSave, startRecording, restoreDefault, save } = useShortcutRecorder();
const actions = computed(() => ({
  panel: { icon: AppWindow, title: t("settings.shortcuts.global.title"), description: t("settings.shortcuts.global.description") },
  appCenter: { icon: Grid2X2, title: t("settings.shortcuts.appCenter.title"), description: t("settings.shortcuts.appCenter.description") },
  document: { icon: NotebookPen, title: d("shortcut"), description: "" },
}));

function keyLabel(target: ShortcutTarget) {
  if (props.disabled) return "…";
  if (recording.value === target) return t("settings.shortcuts.recording");
  const value = valueFor(target);
  return value ? formatShortcut(value) : t("settings.shortcuts.unset");
}
</script>

<template>
  <section v-for="id in targets" :key="id" class="settings-shortcuts-item settings-shortcuts-item-column">
    <div class="settings-panel-heading">
      <div class="settings-icon" aria-hidden="true">
        <component :is="actions[id].icon" class="size-5" />
      </div>
      <div class="min-w-0 flex-1">
        <h2 :id="`shortcut-title-${id}`" class="text-sm font-semibold text-slate-950">{{ actions[id].title }}</h2>
        <p v-if="actions[id].description" class="mt-1 text-sm text-slate-500">{{ actions[id].description }}</p>
      </div>
      <slot name="heading-action" />
    </div>

    <div class="settings-shortcut-recorder">
      <button
        type="button"
        class="shortcut-capture-button"
        :class="{ 'shortcut-capture-button-recording': recording === id }"
        :aria-labelledby="`shortcut-title-${id} shortcut-value-${id}`"
        :aria-pressed="recording === id"
        :disabled="disabled || !!saving || (!!recording && recording !== id)"
        @click="startRecording(id)"
      >
        <Keyboard class="size-4 shrink-0" aria-hidden="true" />
        <span :id="`shortcut-value-${id}`">{{ keyLabel(id) }}</span>
      </button>
      <button type="button" class="settings-action-button" :disabled="disabled || !!saving" @click="restoreDefault(id)">
        <RotateCcw class="size-4" aria-hidden="true" />
        <span>{{ t("settings.shortcuts.restoreDefault") }}</span>
      </button>
      <button type="button" class="settings-action-button settings-action-button-primary" :disabled="disabled || !canSave(id)" @click="save(id)">
        <Save class="size-4" aria-hidden="true" />
        <span>{{ saving === id ? t("common.saving") : t("common.save") }}</span>
      </button>
    </div>
    <p v-if="feedback?.target === id" class="settings-message" :class="{ 'settings-message-error': feedback.error }" :role="feedback.error ? 'alert' : 'status'">
      <component :is="feedback.error ? AlertCircle : CheckCircle2" class="size-4" aria-hidden="true" />
      <span>{{ feedback.text }}</span>
    </p>
  </section>
</template>
