<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  ArrowUpRight, Check, Database, FolderOpen, History, ImageOff, Images,
  LoaderCircle, RefreshCw, Trash2, WandSparkles,
} from "lucide-vue-next";
import { useStorageManagement } from "../composables/useStorageManagement";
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
    bytes: usage.value?.cache, tone: "cache",
  },
  {
    target: "orphanImages", icon: ImageOff, label: t("storage.orphanImages"), action: t("storage.clean"),
    bytes: usage.value?.orphanImages, tone: "images",
  },
  {
    target: "database", icon: Database, label: t("storage.databaseFree"), action: t("storage.optimize"),
    bytes: usage.value?.databaseFree, tone: "database",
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
      <h2 id="retention-title" class="flex items-center gap-2">
        <History :size="18" class="text-slate-500" />{{ t("storage.retention") }}
      </h2>
      <div class="segmented-control settings-retention-control" role="group" aria-labelledby="retention-title">
        <button
          v-for="days in retentionDays" :key="days" type="button" class="segmented-option"
          :class="{ 'segmented-option-active': preferencesLoaded && store.retentionDays === days }"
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
          <span class="text-slate-600">{{ t("storage.used") }}</span>
          <strong class="total">{{ usage ? formatFileSize(total) : '—' }}</strong>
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
          <span class="text-slate-500">{{ formatFileSize(part.bytes) }}</span>
        </li>
      </ul>
    </section>

    <div class="cleanup-grid">
      <section v-for="card in cards" :key="card.target" class="settings-panel cleanup-card" :class="card.tone">
        <h2>
          <span class="card-icon"><component :is="card.icon" :size="17" aria-hidden="true" /></span>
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
  --section-gap: 0.875rem;
  gap: var(--section-gap);
  color: #334155;
  font-size: 0.875rem;
  font-variant-numeric: tabular-nums;
}
.settings-panel {
  min-width: 0;
  border-radius: 8px;
  box-shadow: 0 2px 5px rgb(15 23 42 / 3%);
}
.line, .legend, .legend li, .legend button, .clear-history, .folder, .cleanup-card h2 {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.line, .legend {
  flex-wrap: wrap;
  justify-content: space-between;
}
h2 { font-weight: 600; color: #1e293b; }
strong { font-weight: 650; color: #0f172a; letter-spacing: -0.025em; }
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
  grid-template-columns: 1fr minmax(0, 22rem);
  align-items: center;
  gap: 0.375rem 1rem;
  padding: 0.875rem 1.125rem 0.5rem;
}
.retention .segmented-control { border-radius: 8px; }
.retention .segmented-option { border-radius: 5px; padding-inline: 0.125rem; }
.clear-history {
  grid-column: 1 / -1;
  justify-self: end;
  color: #b91c1c;
}
.clear-history:enabled:hover { background: #fef2f2; }
.clear-history:disabled, .folder:disabled { opacity: 0.5; }
.folder { color: #475569; }
.folder:enabled:hover { background: var(--theme-accent-soft); color: var(--theme-accent-hover); }

.overview, .cleanup-card { flex-direction: column; align-items: stretch; }
.overview { padding: 1rem 1.125rem; gap: 0.875rem; }
.total { font-size: 1.5rem; line-height: 1.35; }
.images { --tone: var(--theme-accent); }
.database { --tone: #0d9488; }
.cache { --tone: #8b5cf6; }
.ocr { --tone: #e9a23b; }
.meter { display: flex; height: 0.75rem; overflow: hidden; border-radius: 4px; background: #f1f5f9; }
.meter span, .legend i { background: var(--tone); }
.legend { min-height: 1.125rem; font-size: 0.78125rem; }
.legend li { gap: 0.375rem; }
.legend i { width: 0.5rem; height: 0.5rem; border-radius: 2px; }
.legend button { gap: 0.125rem; }
.legend button:hover { color: var(--theme-accent-hover); }

.cleanup-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--section-gap);
}
.cleanup-card { justify-content: space-between; }
.cleanup-card h2 { font-size: 0.8125rem; overflow-wrap: anywhere; }
.card-icon {
  display: grid;
  place-items: center;
  flex: none;
  width: 1.875rem;
  height: 1.875rem;
  border-radius: 7px;
  color: var(--tone);
  background: color-mix(in srgb, var(--tone) 10%, white);
}
.cleanup-card strong { font-size: 1.25rem; line-height: 1.5; }
.settings-action-button { border-radius: 7px; font-size: 0.8125rem; }
.cleanup-card button { padding-inline: 0.875rem; min-height: 1.875rem; }
footer { font-size: 0.8125rem; }
dialog { width: min(24rem, 90%); margin: auto; padding: 1.25rem; border-radius: 8px; box-shadow: 0 12px 48px #0f172a29; }
dialog::backdrop { background: #0f172a40; }
dialog h2 { font-size: 1rem; font-weight: 650; }
dialog p { margin: 0.75rem 0 1.25rem; line-height: 1.65; color: #475569; }

@media (max-height: 490px), (max-width: 700px) {
  .storage { --section-gap: 0.625rem; }
  .settings-panel { padding: 0.6875rem 0.875rem; gap: 0.625rem; }
  .retention { row-gap: 0.25rem; padding-bottom: 0.375rem; }
  .cleanup-card button { padding-inline: 0.625rem; }
}
@media (max-width: 600px) {
  .retention { grid-template-columns: minmax(0, 1fr); }
  .legend { justify-content: flex-start; gap: 0.5rem 1rem; }
  .cleanup-grid { grid-template-columns: 1fr; }
  .cleanup-card { flex-direction: row; align-items: center; flex-wrap: wrap; }
  .cleanup-card .line { gap: 1rem; margin-inline-start: auto; }
}
</style>
