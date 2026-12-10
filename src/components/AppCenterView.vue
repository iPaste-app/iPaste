<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { docApi } from "../documents/api";
import { builtinApps, type AppDefinition, type BuiltinAppId } from "../lib/appCenter";
import { t } from "../i18n";
import MfaManagerApp from "./MfaManagerApp.vue";

const activeAppId = ref<BuiltinAppId | null>(null);
const mfaManager = ref<InstanceType<typeof MfaManagerApp> | null>(null);
const activeApp = computed(() => builtinApps.find((app) => app.id === activeAppId.value) ?? null);

const openError = ref("");
const openingLibrary = ref(false);
onMounted(() => {
  if ("__TAURI_INTERNALS__" in window) void docApi.prepareLibrary().catch(() => {});
});
async function openApp(app: AppDefinition) {
  openError.value = "";
  if (app.id === "documents") {
    if (openingLibrary.value) return;
    openingLibrary.value = true;
    try {
      await docApi.openLibrary();
    } catch (error) {
      openError.value = String(error);
    } finally {
      openingLibrary.value = false;
    }
    return;
  }
  activeAppId.value = app.id;
}

function selectApp(id: BuiltinAppId | null) {
  activeAppId.value = id;
}

defineExpose({
  selectApp,
  handleNativePanelKey: (key: string) => mfaManager.value?.handleNativePanelKey(key) ?? false,
  focusAppSearch: () => mfaManager.value?.focusAccountFilter(),
});
</script>

<template>
  <section class="app-center-view">
    <template v-if="!activeApp">
      <header class="app-center-header">
        <div class="app-center-title-copy">
          <h1>{{ t("appCenter.title") }}</h1>
          <p>{{ t("appCenter.description") }}</p>
        </div>
      </header>

      <div class="app-center-grid">
        <button
          v-for="app in builtinApps"
          :key="app.id"
          type="button"
          class="app-card"
          :disabled="app.id === 'documents' && openingLibrary"
          :aria-busy="app.id === 'documents' && openingLibrary"
          :aria-labelledby="`app-title-${app.id}`"
          :aria-describedby="`app-description-${app.id} app-tags-${app.id}`"
          @click="openApp(app)"
        >
          <span class="app-card-icon" aria-hidden="true">
            <img :src="app.iconSrc" class="size-6" alt="" draggable="false" />
          </span>
          <span :id="`app-title-${app.id}`" class="app-card-title">{{ t(app.nameKey) }}</span>
          <span class="app-card-body">
            <span :id="`app-description-${app.id}`" class="app-card-description">{{ t(app.descriptionKey) }}</span>
            <span :id="`app-tags-${app.id}`" class="app-card-tags">
              <span v-for="tagKey in app.tagKeys" :key="tagKey" class="app-card-tag">{{ t(tagKey) }}</span>
            </span>
          </span>
        </button>
      </div>
      <p v-if="openError" role="alert">{{openError}}</p>
    </template>

    <template v-else>
      <MfaManagerApp v-if="activeApp.id === 'mfa-manager'" ref="mfaManager" @back="selectApp(null)" />
    </template>
  </section>
</template>
