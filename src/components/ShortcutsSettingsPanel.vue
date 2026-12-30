<script setup lang="ts">
import { computed, watch } from "vue";
import { Check, Keyboard, LoaderCircle, Pencil, RotateCcw, X } from "lucide-vue-next";
import { useShortcutRecorder } from "../composables/useShortcutRecorder";
import { t } from "../i18n";
import { formatShortcut } from "../lib/format";
import { desktopPlatform } from "../lib/platform";
import { shortcutDefaults, shortcutsEqual, type ShortcutTarget } from "../lib/shortcuts";

const props = defineProps<{ disabled: boolean }>();
const { isMacOs, isWayland } = desktopPlatform();
const {
  recording, stroke, saving, feedback, valueFor, canSave, startRecording, hasDraft, discardDraft, restoreDefault, save,
} = useShortcutRecorder({ livePreview: true });
const commands = computed(() => [
  { id: "panel", title: t("settings.shortcuts.global.title") },
  { id: "appCenter", title: t("settings.shortcuts.appCenter.title") },
  { id: "authenticator", title: t("settings.shortcuts.authenticator.title") },
  { id: "capture", title: t("settings.shortcuts.capture.title") },
] as const);
const editing = computed(() => recording.value ?? commands.value.find(({ id }) => hasDraft(id))?.id);
const mod = isMacOs ? "Cmd" : "Ctrl";
const fixedShortcuts = computed(() => [
  { action: t("settings.shortcuts.focusSearch"), keys: [mod, "F"] },
  { action: t("settings.shortcuts.switchHistory"), keys: [mod, "1"] },
  { action: t("settings.shortcuts.moveCards"), keys: ["↑", "↓", "←", "→"], separate: true },
  { action: t("settings.shortcuts.switchFirstCategory"), keys: [mod, "2"] },
  { action: t("settings.shortcuts.quickPreview"), keys: [mod] },
  { action: t("settings.shortcuts.switchMoreCategories"), keys: [mod, "3–9"] },
  { action: t(isWayland ? "common.copy" : "settings.shortcuts.pasteSelected"), keys: ["Enter"] },
  { action: t("settings.shortcuts.closePanelOrMenu"), keys: ["Esc"] },
]);

let recorderButton: HTMLButtonElement | null = null;

// Escape is handled by the window while recording and by the row once a draft exists.
watch(editing, (id) => {
  if (id) return;
  recorderButton?.blur();
  recorderButton = null;
});

function focusRecorder(event?: MouseEvent) {
  const row = (event?.currentTarget as HTMLElement | undefined)?.closest("section");
  recorderButton = row?.querySelector<HTMLButtonElement>(".shortcut-capture-button") ?? null;
  recorderButton?.focus();
}

function begin(id: ShortcutTarget, event?: MouseEvent) {
  if (props.disabled || saving.value || recording.value) return;
  if (editing.value) discardDraft(editing.value);
  focusRecorder(event);
  return startRecording(id);
}

function toggleEditor(id: ShortcutTarget, event: MouseEvent) {
  if (event?.detail > 1) return;
  if (editing.value === id) return discardDraft(id);
  return begin(id, event);
}

function displayKeys(id: ShortcutTarget) {
  if (recording.value === id) return stroke.value?.keys.map(key => formatShortcut(key)) ?? [];
  return formatShortcut(valueFor(id)).split(/\s*\+\s*/).filter(Boolean);
}

// The native shortcuts resume after a chord. A new stroke in the focused field
// starts another take without requiring the user to click the field again.
function handleDraftKey(id: ShortcutTarget, event: KeyboardEvent) {
  if (!hasDraft(id) || saving.value) return;
  const plain = !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey;
  if (plain && (event.key === "Escape" || event.key === "Tab")) return;
  event.preventDefault();
  if (event.repeat || event.isComposing) return;
  if (plain && event.key === "Enter") {
    if (canSave(id)) return save(id);
    return;
  }
  discardDraft(id);
  return startRecording(id, event);
}
</script>

<template>
  <div class="settings-panel settings-shortcuts-panel">
    <template v-if="!isWayland">
      <h2 class="settings-group-heading">{{ t("settings.shortcuts.global.heading") }}</h2>
      <div class="binding-list">
        <section
          v-for="{ id, title } in commands" :key="id" class="settings-shortcuts-item"
          :class="{ 'is-editing': editing === id }"
          @dblclick="editing !== id && begin(id, $event)" @keydown.esc.stop="discardDraft(id)"
        >
          <div class="command">
            <span :id="`shortcut-title-${id}`" :title="title">{{ title }}</span>
            <span v-if="feedback?.target === id && !feedback.error" role="status" class="text-emerald-600">
              <Check :size="15" aria-hidden="true" /><span class="sr-only">{{ feedback.text }}</span>
            </span>
          </div>
          <div class="binding-controls">
            <button
              type="button" class="shortcut-capture-button"
              :class="{ custom: !shortcutsEqual(valueFor(id), shortcutDefaults[id], isMacOs) }"
              :aria-labelledby="`shortcut-title-${id} shortcut-value-${id}`" :aria-pressed="recording === id"
              :aria-invalid="feedback?.target === id && feedback.error"
              :disabled="disabled || !!saving || (!!recording && recording !== id)"
              @click="begin(id, $event)" @keydown="handleDraftKey(id, $event)"
            >
              <span :id="`shortcut-value-${id}`" class="keycaps" aria-live="polite" aria-atomic="true">
                <template v-if="disabled">…</template>
                <template v-else-if="recording === id && !stroke?.keys.length">
                  <Keyboard :size="17" aria-hidden="true" />{{ t("settings.shortcuts.recording") }}
                </template>
                <template v-else-if="recording !== id && !valueFor(id)">{{ t("settings.shortcuts.unset") }}</template>
                <template v-else>
                  <template v-for="(key, i) in displayKeys(id)" :key="i">
                    <span v-if="i">+</span><kbd>{{ key }}</kbd>
                  </template>
                  <i v-if="recording === id && stroke?.kind === 'modifiers'" class="caret" aria-hidden="true" />
                </template>
              </span>
            </button>
            <div class="binding-actions" role="group" :aria-labelledby="`shortcut-title-${id}`" @dblclick.stop>
              <button
                v-show="editing === id" type="button" :disabled="disabled || !!saving"
                :aria-label="t('settings.shortcuts.restoreDefault')" :title="t('settings.shortcuts.restoreDefault')"
                @click="restoreDefault(id); focusRecorder($event)"
              ><RotateCcw aria-hidden="true" /></button>
              <button
                v-show="editing === id" type="button" class="save" :disabled="disabled || !!recording || !canSave(id)"
                :aria-label="t(saving === id ? 'common.saving' : 'common.save')" :title="t('common.save')" @click="save(id)"
              >
                <LoaderCircle v-if="saving === id" class="update-spin" aria-hidden="true" />
                <Check v-else aria-hidden="true" />
              </button>
              <button
                type="button" :disabled="disabled || !!saving || (!!recording && recording !== id)"
                :aria-expanded="editing === id" :aria-label="t(editing === id ? 'common.cancel' : 'common.edit')"
                :title="t(editing === id ? 'common.cancel' : 'common.edit')"
                @click="toggleEditor(id, $event)"
              >
                <X v-if="editing === id" aria-hidden="true" />
                <Pencil v-else aria-hidden="true" />
              </button>
            </div>
          </div>
          <p v-if="feedback?.target === id && feedback.error" class="settings-message-error" role="alert">{{ feedback.text }}</p>
        </section>
      </div>
    </template>

    <h2 class="settings-group-heading">{{ t("settings.shortcuts.panel.title") }}</h2>
    <div class="settings-shortcut-list">
      <div v-for="shortcut in fixedShortcuts" :key="shortcut.action" class="settings-shortcut-row">
        <span>{{ shortcut.action }}</span>
        <span class="keycaps">
          <template v-for="(key, i) in shortcut.keys" :key="key">
            <span v-if="i && !shortcut.separate">+</span><kbd>{{ key }}</kbd>
          </template>
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.settings-shortcuts-panel {
  --command-width: 148px;
  --key-height: 26px;
  --row-height: 56px;
  --reference-height: 38px;
  --row-gap: 8px;
}
.settings-group-heading { margin-block: 16px 10px; }
.binding-list { display: grid; gap: var(--row-gap); }
.settings-shortcuts-item {
  display: grid;
  grid-template-columns: var(--command-width) minmax(0, 1fr);
  grid-template-rows: minmax(var(--row-height), auto);
  align-items: center;
  column-gap: 12px;
  margin-inline: -10px;
  padding-inline: 10px;
  border-radius: 8px;
  background: #f7f9fc;
  font-size: 13px;
  user-select: none;
  transition: background-color 160ms, box-shadow 160ms;
}
.settings-shortcuts-item:hover { background: #eff4fa; }
.settings-shortcuts-item.is-editing {
  background: #edf4ff;
  box-shadow: inset 0 0 0 1px #d7e7ff;
}
.command { display: flex; align-items: center; gap: 6px; padding-block: 6px; color: #27364b; font-weight: 500; }
.command > :first-child { min-width: 0; }
.binding-controls, .binding-actions, .keycaps, kbd, button {
  display: flex;
  align-items: center;
  justify-content: center;
}
.binding-controls { min-width: 0; justify-content: flex-end; gap: 12px; }
.binding-actions { flex: none; gap: 6px; }
button {
  min-width: 0;
  height: var(--key-height);
  border-radius: 6px;
  transition: color 160ms, background-color 160ms, box-shadow 160ms, border-color 160ms;
}
button:disabled { cursor: not-allowed; }
.binding-actions button {
  width: var(--key-height);
  border: 1px solid #dce4ee;
  background: #ffffffd9;
  color: #536681;
  box-shadow: 0 1px 2px #192c4809;
}
.binding-actions svg { width: 14px; height: 14px; }
.binding-actions button:enabled:is(:hover, :focus-visible) { color: #1755bf; background: #e1edff; border-color: #bbd4fa; }
.binding-actions button:disabled { color: #90a3bc; background: #e1ebf9; border-color: transparent; box-shadow: none; }
.binding-actions .save:enabled { color: white; border-color: #286ce3; background: #3478ee; box-shadow: 0 2px 4px #2462c524; }
.binding-actions .save:enabled:hover { color: white; border-color: #1a55c3; background: #2364d9; }

.keycaps { gap: 4px; color: #8492a6; font-size: 12px; white-space: nowrap; }
kbd {
  flex: none;
  height: var(--key-height);
  min-width: var(--key-height);
  padding: 0 5px;
  border: 1px solid #dfe6ef;
  border-radius: 6px;
  background: #eaf0f7;
  color: #34455d;
  font: 600 11.5px/1 "Segoe UI", system-ui, sans-serif;
}
.shortcut-capture-button .keycaps {
  min-width: 0;
  max-width: 100%;
  justify-content: safe center;
  overflow-x: auto;
  scrollbar-width: none;
}
.custom kbd, .shortcut-capture-button:enabled:hover kbd, .is-editing kbd {
  background: #dbeaff;
  border-color: #c9dfff;
  color: #2158ac;
}
.is-editing .shortcut-capture-button {
  width: 224px;
  height: 36px;
  padding-inline: 8px;
  border-radius: 7px;
  background: white;
  box-shadow: inset 0 0 0 1px #abc8ee, 0 1px 2px #2d5f9a0a;
}
.is-editing .shortcut-capture-button:focus {
  outline: none;
  box-shadow: inset 0 0 0 1.5px #6499ef, 0 0 0 3px #4283ed1a;
}
.is-editing .shortcut-capture-button[aria-invalid="true"] { box-shadow: inset 0 0 0 1.5px #e39993, 0 0 0 3px #c0362910; }
.is-editing .keycaps { color: #5675a2; }
.caret { flex: none; width: 2px; height: 16px; border-radius: 1px; background: #4280e3; }
.keycaps:has(kbd:nth-of-type(4)) { gap: 3px; }
.keycaps:has(kbd:nth-of-type(4)) kbd { min-width: 23px; padding-inline: 4px; font-size: 11px; }
.settings-message-error { grid-column: 1 / -1; margin-bottom: 8px; padding: 5px 8px; border-radius: 5px; font-size: 12px; }

.settings-shortcut-list { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); column-gap: 34px; }
.settings-shortcut-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 116px;
  align-items: center;
  gap: 6px;
  min-height: var(--reference-height);
  color: #465368;
  font-size: 12.5px;
}
@media (max-height: 505px) {
  .settings-shortcuts-panel { --row-height: 50px; --row-gap: 6px; --reference-height: 33px; }
  .settings-group-heading { margin-block: 10px 8px; }
}
@media (max-width: 716px) {
  .settings-shortcuts-panel { --command-width: 126px; }
  .binding-controls { gap: 8px; }
  .settings-shortcut-list { column-gap: 18px; }
}
@media (max-width: 630px) {
  .settings-shortcuts-panel { --command-width: 104px; }
  .settings-shortcut-list { grid-template-columns: 1fr; }
  .binding-actions { gap: 4px; }
}
</style>
