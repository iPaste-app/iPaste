<script setup lang="ts">
import { computed } from "vue";
import { AlertCircle, ChevronRight, ExternalLink, RefreshCw, Star } from "lucide-vue-next";
import { license, version as bundledVersion } from "../../package.json";
import type { useUpdater } from "../composables/useUpdater";
import { t } from "../i18n";
import { IPASTE_GITHUB_REPOSITORY_URL, openGitHubRepository } from "../lib/starPrompt";
import DownloadProgressBorder from "./DownloadProgressBorder.vue";

defineProps<{ version?: string; updater: ReturnType<typeof useUpdater> }>();
const logoUrl = new URL("../../assets/branding/stack/app-source.svg", import.meta.url).href;
const techStack = computed(() => [
  { name: "Vue 3", detail: t("settings.tech.vue") },
  { name: "TypeScript", detail: t("settings.tech.ts") },
  { name: "Tailwind CSS", detail: t("settings.tech.tailwind") },
  { name: "Tauri 2", detail: t("settings.tech.tauri") },
  { name: "Rust", detail: t("settings.tech.rust") },
  { name: "Pinia", detail: t("settings.tech.pinia") },
  { name: "Vite", detail: t("settings.tech.vite") },
  { name: "SQLite", detail: t("settings.tech.sqlite") },
]);
</script>

<template>
  <section class="settings-panel settings-about-panel">
    <header class="flex flex-col items-center gap-2 py-8">
      <img class="size-16" :src="logoUrl" alt="" />
      <h2 class="text-lg font-bold tracking-tight">iPaste</h2>
      <span class="text-xs text-slate-500">v{{ version ?? bundledVersion }}</span>
      <p class="sr-only">{{ t("settings.about.description") }}</p>
    </header>

    <section class="about-row">
      <div class="min-w-0">
        <h3>{{ t("settings.about.softwareUpdate") }}</h3>
        <p class="update-summary" :class="{ error: updater.updateStatus.value === 'error' }" role="status">
          <AlertCircle v-if="updater.updateStatus.value === 'error'" :size="14" class="shrink-0" aria-hidden="true" />
          {{ updater.updateSummaryText.value }}
        </p>
      </div>
      <button
        type="button" class="settings-action-button settings-action-button-primary relative shrink-0"
        :class="{ downloading: updater.updateStatus.value === 'downloading' }"
        :disabled="updater.updateStatus.value === 'checking'" @click="updater.openUpdateDialog"
      >
        <ChevronRight v-if="updater.hasAvailableUpdate.value" :size="15" aria-hidden="true" />
        <RefreshCw v-else :size="15" :class="{ 'update-spin': updater.updateStatus.value === 'checking' }" aria-hidden="true" />
        <span>{{ updater.updateButtonText.value }}</span>
        <DownloadProgressBorder
          v-if="updater.updateStatus.value === 'downloading'"
          :progress="updater.updateProgressPercent.value" :label="updater.updateButtonText.value"
        />
      </button>
    </section>

    <section class="about-row">
      <h3>{{ t("settings.about.repositoryTitle") }}</h3>
      <div class="flex shrink-0 items-center gap-4">
        <button type="button" class="repository-link" :title="IPASTE_GITHUB_REPOSITORY_URL" @click="openGitHubRepository()">
          GitHub <ExternalLink :size="14" aria-hidden="true" />
        </button>
        <button type="button" class="settings-action-button" :title="t('settings.about.starDescription')" @click="openGitHubRepository()">
          <Star :size="15" aria-hidden="true" />{{ t("settings.about.starAction") }}
        </button>
      </div>
    </section>
    <section class="about-row">
      <h3>{{ t("settings.about.techStack") }}</h3>
      <ul class="tech-stack">
        <li v-for="item in techStack" :key="item.name" :title="item.detail">{{ item.name }}</li>
      </ul>
    </section>
    <div class="about-row">
      <h3>{{ t("settings.about.license") }}</h3>
      <span class="text-slate-500">{{ license }}</span>
    </div>
  </section>
</template>

<style scoped>
.about-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-block: 14px;
  font-size: 13px;
}
.about-row + .about-row { border-top: 1px solid var(--settings-line); }
.update-summary { display: flex; align-items: center; gap: 5px; margin-top: 3px; font-size: 12px; color: var(--settings-muted); }
.update-summary.error { color: #b91c1c; }
.downloading, .downloading:hover { border-color: transparent; background: var(--theme-accent-soft); color: var(--theme-accent-hover); }
.repository-link { display: flex; align-items: center; gap: 6px; color: #2563eb; }
.repository-link:hover { text-decoration: underline; }
.tech-stack { display: flex; justify-content: flex-end; flex-wrap: wrap; max-width: 65%; color: var(--settings-muted); }
.tech-stack li { white-space: nowrap; }
.tech-stack li + li::before { content: "·"; margin-inline: 6px; }
@media (max-height: 490px) {
  header { padding-block: 22px; }
  .about-row { padding-block: 12px; }
}
</style>
