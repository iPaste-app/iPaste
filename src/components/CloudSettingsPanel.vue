<script setup lang="ts">
import { computed, ref } from "vue";
import {
  AlertCircle, CheckCircle2, Cloud, ExternalLink, LoaderCircle, Pencil,
  Plug, RefreshCw, Save, Unplug,
} from "lucide-vue-next";
import { useCloudSettings } from "../composables/useCloudSettings";
import { currentLocale, t } from "../i18n";
import { IPASTE_GITHUB_REPOSITORY_URL, openExternalUrl } from "../lib/starPrompt";

const {
  cloud, editing, showForm, confirmation, confirmationPrompt, apiAddress, apiKey, tested, consent,
  operation, canReuseKey, canTest, needsMerge, canSave, status, retry, error, lastSuccess,
  reset, test, save, toggle, confirm, sync,
} = useCloudSettings();
const syncing = computed(() => status.value === "syncing");
const guideUrl = computed(() => {
  const file = currentLocale.value.startsWith("zh") ? "README.zh-CN.md" : "README.md";
  return `${IPASTE_GITHUB_REPOSITORY_URL}/blob/main/docs/sync/${file}`;
});
const showGuideUrl = ref(false);
async function openGuide() {
  try { await openExternalUrl(guideUrl.value); }
  catch { showGuideUrl.value = true; }
}
</script>

<template>
  <section class="settings-panel settings-column-panel cloud" :aria-busy="!!operation">
    <div class="cloud-header">
      <div class="min-w-0 flex-1">
        <h2 class="settings-group-heading">{{ t('settings.cloud.toggle') }}</h2>
        <p id="cloud-scope" class="scope">{{ t('settings.cloud.scope') }}</p>
      </div>
      <button
        type="button" role="switch" class="switch-control"
        :class="{ 'switch-control-active': cloud.enabled }"
        :aria-label="t('settings.cloud.toggle')" aria-describedby="cloud-scope"
        :aria-checked="cloud.enabled" :disabled="!!operation || !!confirmation" @click="toggle"
      >
        <span aria-hidden="true" />
      </button>
    </div>

    <div v-if="confirmation" class="details" @keydown.esc.stop="confirmation = null">
      <p role="alert">{{ t(confirmationPrompt) }}</p>
      <div class="settings-action-row">
        <button type="button" class="settings-action-button" :disabled="!!operation" @click="confirmation = null">
          {{ t('common.cancel') }}
        </button>
        <button type="button" class="settings-action-button settings-action-button-danger" :disabled="!!operation" @click="confirm">
          {{ t(confirmation === 'disable' ? 'settings.cloud.disable' : 'settings.cloud.disconnect') }}
        </button>
      </div>
    </div>

    <template v-else-if="showForm">
      <div class="fields">
        <label class="settings-field">
          <span>{{ t('settings.cloud.apiAddress') }}</span>
          <input
            v-model="apiAddress" type="url" placeholder="https://sync.example.com"
            spellcheck="false" autocomplete="off" :disabled="!!operation"
          />
        </label>
        <label class="settings-field">
          <span>{{ t('settings.cloud.apiKey') }}</span>
          <input
            v-model="apiKey" type="password" autocomplete="new-password" spellcheck="false" :disabled="!!operation"
            :placeholder="t(canReuseKey ? 'settings.cloud.newKeyPlaceholder' : 'settings.cloud.apiKeyPlaceholder')"
            :aria-describedby="canReuseKey ? 'cloud-reuse' : undefined"
          />
          <small v-if="canReuseKey" id="cloud-reuse">{{ t('settings.cloud.reuse') }}</small>
        </label>
      </div>

      <div v-if="tested" class="details" aria-live="polite">
        <strong class="connected"><CheckCircle2 :size="16" />{{ t('settings.cloud.tested') }}</strong>
        <template v-if="needsMerge">
          <dl>
            <dt>{{ t('settings.cloud.workspace') }}</dt><dd>{{ tested.workspaceId }}</dd>
            <dt>{{ t('settings.cloud.localCount') }}</dt><dd>{{ tested.localCount }}</dd>
          </dl>
          <label class="consent">
            <input v-model="consent" type="checkbox" :disabled="!!operation" />
            <span>{{ t(cloud.hasApiKey ? 'settings.cloud.switch' : 'settings.cloud.merge') }}</span>
          </label>
        </template>
      </div>
      <div class="settings-action-row">
        <button
          type="button" class="settings-action-button" :class="{ 'settings-action-button-primary': !tested }"
          :disabled="!!operation || !canTest" @click="test"
        >
          <LoaderCircle v-if="operation === 'test'" :size="15" class="motion-safe:animate-spin" />
          <Plug v-else :size="15" />{{ t(operation === 'test' ? 'settings.cloud.testing' : 'settings.cloud.test') }}
        </button>
        <button
          v-if="tested" type="button" class="settings-action-button settings-action-button-primary"
          :disabled="!!operation || !canSave" @click="save"
        >
          <Save :size="15" />{{ t(operation === 'save' ? 'common.saving' : needsMerge ? 'settings.cloud.connect' : 'common.save') }}
        </button>
        <button v-if="editing || tested" type="button" class="settings-action-button" :disabled="!!operation" @click="reset">
          {{ t('common.cancel') }}
        </button>
      </div>
    </template>

    <template v-else-if="cloud.hasApiKey">
      <div class="details">
        <strong v-if="cloud.enabled" role="status" :class="retry ? 'warning' : 'connected'">
          <LoaderCircle v-if="syncing" :size="16" class="motion-safe:animate-spin" />
          <AlertCircle v-else-if="retry" :size="16" />
          <Cloud v-else :size="16" />
          {{ status === 'syncing' ? t('sync.syncing') : t(`settings.cloud.status.${status}`) }}
        </strong>
        <dl>
          <dt>{{ t('settings.cloud.apiAddress') }}</dt><dd>{{ cloud.apiAddress }}</dd>
          <template v-if="cloud.enabled">
            <dt>{{ t('settings.cloud.lastSuccess') }}</dt><dd>{{ lastSuccess ?? t('settings.cloud.never') }}</dd>
            <dt>{{ t('settings.cloud.pending') }}</dt><dd>{{ cloud.pendingCount }}</dd>
          </template>
        </dl>
      </div>
      <div class="settings-action-row">
        <template v-if="cloud.enabled">
          <button type="button" class="settings-action-button settings-action-button-primary" :disabled="!!operation || syncing" @click="sync">
            <RefreshCw :size="15" />{{ t(retry ? 'settings.retry' : 'settings.cloud.syncNow') }}
          </button>
          <button type="button" class="settings-action-button" :disabled="!!operation || syncing" @click="editing = true">
            <Pencil :size="15" />{{ t('common.edit') }}
          </button>
        </template>
        <button v-else type="button" class="settings-action-button settings-action-button-danger" :disabled="!!operation" @click="confirmation = 'disconnect'">
          <Unplug :size="15" />{{ t('settings.cloud.disconnect') }}
        </button>
      </div>
    </template>

    <p v-if="error" class="settings-message settings-message-error" role="alert">
      <AlertCircle :size="16" />{{ t(error) }}
    </p>
    <button type="button" class="guide" @click="openGuide">
      {{ t('settings.cloud.guide') }}<ExternalLink :size="14" />
    </button>
    <p v-if="showGuideUrl" class="select-text">{{ guideUrl }}</p>
  </section>
</template>

<style scoped>
.cloud { gap: 0.875rem; padding-top: 8px; color: #334155; font-size: 0.8125rem; overflow-wrap: anywhere; }
.cloud :is(input, .settings-action-button, .settings-message) { border-radius: 8px; }
.cloud :deep(svg) { flex: none; }
.cloud-header, strong, .guide, .consent { display: flex; align-items: center; gap: 0.5rem; }
.cloud-header { gap: 12px; min-height: 64px; padding-block: 10px; }
strong { font-size: 0.875rem; font-weight: 650; }
.guide, .connected { color: var(--theme-accent-text); }
.guide { align-self: flex-start; min-height: 1.75rem; font-weight: 550; }
.guide:hover { text-decoration: underline; }
.warning { color: #b45309; }
.scope { margin-top: 3px; line-height: 18px; font-size: 12.5px; color: var(--settings-muted); }
.fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 16rem), 1fr)); gap: 0.875rem; }
small, dt { color: #64748b; font-size: 0.75rem; }
.details { display: grid; gap: 0.75rem; border-block: 1px solid #e2e8f0; padding-block: 0.875rem; }
dl { display: grid; grid-template-columns: fit-content(45%) 1fr; gap: 0.5rem 1.25rem; align-items: baseline; }
dd { min-width: 0; font-variant-numeric: tabular-nums; user-select: text; }
.consent { align-items: flex-start; line-height: 1.5; cursor: pointer; }
.consent input { flex: none; margin-top: 0.1875rem; accent-color: var(--theme-accent); }
.settings-action-button { font-size: 0.8125rem; padding-block: 0.375rem; }
</style>
