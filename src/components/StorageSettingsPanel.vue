<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  ArrowUpRight, Check, Database, FolderOpen, ImageOff, Images,
  LoaderCircle, RefreshCw, Trash2, WandSparkles,
} from "lucide-vue-next";
import { useStorageManagement } from "../composables/useStorageManagement";
import { vSettingsTrack } from "../directives/settingsTrack";
import { t } from "../i18n";
import { formatFileSize } from "../lib/format";
import { useIpasteStore } from "../stores/ipasteStore";

defineProps<{ preferencesLoaded: boolean }>();
defineEmits<{ openOcr: [] }>();
const isTauri = "__TAURI_INTERNALS__" in window;
const store = useIpasteStore();
const {
  usage, breakdown, total, reclaimable, operation, busy, error, notice, confirmation,
  refresh, openDirectory, clean, requestChange, confirm,
} = useStorageManagement();
const retentionDays = [7, 14, 30, 90] as const;
const cards = computed(() => [
  {
    target: "cache", icon: Images, label: t("storage.cache"), action: t("storage.clean"),
    bytes: usage.value?.cache,
  },
  {
    target: "orphanImages", icon: ImageOff, label: t("storage.orphanImages"), action: t("storage.clean"),
    bytes: usage.value?.orphanImages,
  },
  {
    target: "database", icon: Database, label: t("storage.databaseFree"), action: t("storage.optimize"),
    bytes: usage.value?.databaseFree,
  },
] as const);
const dialog = ref<HTMLDialogElement>();
watch(confirmation, value => {
  if (value) dialog.value?.showModal();
  else dialog.value?.close();
}, { flush: "post" });
</script>

<template>
  <div class="settings-section storage" :aria-busy="busy">
    <p v-if="error" class="settings-message settings-message-error" role="alert">{{ t(error) }}</p>

    <section class="settings-panel retention" aria-labelledby="retention-title">
      <h2 id="retention-title" class="settings-group-heading">{{ t("storage.retention") }}</h2>
      <div v-settings-track class="segmented-control settings-track" role="group" aria-labelledby="retention-title">
        <button
          v-for="days in retentionDays" :key="days" type="button" class="segmented-option"
          :aria-pressed="preferencesLoaded && store.retentionDays === days"
          :disabled="!preferencesLoaded || !usage || busy" @click="requestChange(days)"
        >
          {{ t(`settings.retention.${days}`) }}
        </button>
      </div>
      <button
        type="button" class="clear-history" :disabled="busy || !usage?.history.count"
        @click="requestChange()"
      >
        <Trash2 :size="15" />{{ t("storage.clearHistory") }}
      </button>
    </section>

    <section class="settings-panel overview">
      <div class="line">
        <div class="flex items-center gap-2">
          <h2 class="settings-group-heading">
            {{ t("storage.used") }} <span class="total">{{ usage ? formatFileSize(total) : '—' }}</span>
          </h2>
          <button
            type="button" class="icon-button" :aria-label="t('storage.refresh')"
            :title="t('storage.refresh')" :disabled="busy" @click="refresh"
          >
            <RefreshCw :size="15" :class="{ 'motion-safe:animate-spin': operation === 'refresh' }" />
          </button>
        </div>
        <button v-if="isTauri" type="button" class="folder" :disabled="busy" @click="openDirectory">
          <FolderOpen :size="16" />{{ t("storage.open") }}
        </button>
      </div>
      <div class="meter" aria-hidden="true">
        <span v-for="part in breakdown" :key="part.key" :class="part.key" :style="{ flexGrow: part.bytes }" />
      </div>
      <ul class="legend">
        <li v-for="part in breakdown" :key="part.key">
          <i :class="part.key" />
          <button v-if="part.key === 'ocr'" type="button" @click="$emit('openOcr')">
            {{ part.label }}<ArrowUpRight :size="13" />
          </button>
          <span v-else>{{ part.label }}</span>
          <span class="ml-auto">{{ formatFileSize(part.bytes) }}</span>
        </li>
      </ul>
    </section>

    <div class="cleanup-grid">
      <section v-for="card in cards" :key="card.target" class="settings-panel cleanup-card">
        <h2>
          <component :is="card.icon" class="shrink-0 text-slate-500" :size="16" aria-hidden="true" />
          {{ card.label }}
        </h2>
        <div class="line">
          <strong>{{ formatFileSize(card.bytes) || '—' }}</strong>
          <button
            type="button" class="settings-action-button" :disabled="busy || !card.bytes"
            :aria-label="`${card.label} · ${card.action}`" @click="clean(card.target)"
          >
            <LoaderCircle v-if="operation === card.target" class="motion-safe:animate-spin" :size="14" />
            {{ card.action }}
          </button>
        </div>
      </section>
    </div>

    <footer class="line">
      <span role="status" class="inline-flex items-center gap-1 text-emerald-700">
        <template v-if="notice && !error"><Check :size="15" />{{ t("storage.done") }}</template>
      </span>
      <div class="flex flex-wrap items-center justify-end gap-3">
        <span v-if="usage" class="text-slate-600">{{ t("storage.reclaimable", { size: formatFileSize(reclaimable) }) }}</span>
        <button
          type="button" class="settings-action-button settings-action-button-primary"
          :disabled="busy || !reclaimable" @click="clean('safeAll')"
        >
          <LoaderCircle v-if="operation === 'safeAll'" class="motion-safe:animate-spin" :size="16" />
          <WandSparkles v-else :size="16" />{{ t("storage.cleanAll") }}
        </button>
      </div>
    </footer>

    <dialog ref="dialog" aria-labelledby="storage-confirm-title" aria-describedby="storage-confirm-text" @close="confirmation = undefined">
      <template v-if="confirmation">
        <h2 id="storage-confirm-title">{{ 'days' in confirmation ? t('storage.retention') : t('storage.clearHistory') }}</h2>
        <p id="storage-confirm-text">{{ t("storage.confirm", { count: confirmation.count }) }}</p>
        <div class="settings-action-row justify-end">
          <button type="button" autofocus class="settings-action-button" @click="confirmation = undefined">{{ t("common.cancel") }}</button>
          <button type="button" class="settings-action-button settings-action-button-danger" @click="confirm">{{ t("common.confirmDelete") }}</button>
        </div>
      </template>
    </dialog>
  </div>
</template>

<style scoped>
.storage {
  --section-gap: 14px;
  gap: var(--section-gap);
  padding-top: 20px;
  color: #334155;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.line, .legend li, .legend button, .clear-history, .folder, .cleanup-card h2 {
  display: flex;
  align-items: center;
  gap: 8px;
}
.line { flex-wrap: wrap; justify-content: space-between; }
button:disabled { cursor: not-allowed; }
.clear-history, .folder {
  gap: 0.375rem;
  min-height: 2rem;
  padding-inline: 0.5rem;
  margin-inline-end: -0.5rem;
  border-radius: 6px;
  font-size: 0.8125rem;
  font-weight: 550;
  transition: color 160ms ease, background-color 160ms ease;
}
.retention {
  display: grid;
  grid-template-columns: minmax(0, 1fr) min(340px, 68%);
  align-items: center;
  gap: 4px 12px;
}
.retention .segmented-control { gap: 4px; }
.retention .segmented-option { min-height: 32px; padding-inline: 2px; font-variant-numeric: tabular-nums; }
.clear-history {
  grid-column: 1 / -1;
  justify-self: end;
  color: #b91c1c;
}
.clear-history:enabled:hover { background: #fef2f2; }
.clear-history:disabled, .folder:disabled { opacity: 0.5; }
.folder { color: #475569; }
.folder:enabled:hover { background: var(--theme-accent-soft); color: var(--theme-accent-hover); }

.images { --tone: #3b82f6; }
.database { --tone: #14b8a6; }
.cache { --tone: #fbbf24; }
.ocr { --tone: #8b5cf6; }
.meter {
  display: flex;
  gap: 2px;
  height: 10px;
  margin: 10px 0 8px;
  overflow: hidden;
  border-radius: 3px;
  background: #f1f5f9;
}
.meter span, .legend i { background: var(--tone); }
.legend li { min-height: 40px; }
.legend li + li { border-top: 1px solid var(--settings-line); }
.legend i { width: 8px; height: 8px; border-radius: 2px; }
.legend button { gap: 3px; }
.legend button:hover { color: var(--theme-accent-hover); }

.cleanup-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--section-gap);
  padding-block: 14px;
  border-block: 1px solid var(--settings-line);
}
.cleanup-card { display: flex; flex-direction: column; gap: 8px; justify-content: space-between; }
.cleanup-card + .cleanup-card { border-inline-start: 1px solid var(--settings-line); padding-inline-start: var(--section-gap); }
.cleanup-card h2 { font-weight: 550; }
.cleanup-card strong { font-weight: 500; color: var(--settings-muted); }
.cleanup-card button { padding-inline: 10px; min-height: 28px; }
dialog { width: min(24rem, 90%); margin: auto; padding: 1.25rem; border-radius: 8px; box-shadow: 0 12px 48px #0f172a29; }
dialog::backdrop { background: #0f172a40; }
dialog h2 { font-size: 1rem; font-weight: 650; }
dialog p { margin: 0.75rem 0 1.25rem; line-height: 1.65; color: #475569; }

@media (max-height: 490px), (max-width: 700px) {
  .storage { --section-gap: 10px; padding-top: 16px; }
  .legend li { min-height: 34px; }
  .cleanup-grid { padding-block: 10px; }
}
@media (max-width: 600px) {
  .retention, .cleanup-grid { grid-template-columns: minmax(0, 1fr); }
  .cleanup-card { flex-direction: row; align-items: center; flex-wrap: wrap; }
  .cleanup-card + .cleanup-card { border: 0; padding: 0; }
}
</style>
