<script setup lang="ts">
import { onMounted, ref } from "vue";
import { docApi } from "../documents/api";
import { builtinApps, type BuiltinAppId } from "../lib/appCenter";
import { t } from "../i18n";
import MfaManagerApp from "./MfaManagerApp.vue";
import CaptureSettings from "./capture-settings/CaptureSettings.vue";

const activeAppId = ref<"mfa-manager" | "capture" | null>(null);
const mfaManager = ref<InstanceType<typeof MfaManagerApp> | null>(null);
const captureSettings = ref<InstanceType<typeof CaptureSettings> | null>(null);
const openingDocuments = ref(false);
const openError = ref("");

onMounted(() => {
  if ("__TAURI_INTERNALS__" in window) void docApi.prepareLibrary().catch(() => {});
});

async function selectApp(id: BuiltinAppId | null) {
  openError.value = "";
  if (id !== "documents") {
    activeAppId.value = id;
    return;
  }
  if (openingDocuments.value) return;
  openingDocuments.value = true;
  try {
    await docApi.openLibrary();
  } catch (error) {
    openError.value = String(error);
  } finally {
    openingDocuments.value = false;
  }
}

defineExpose({
  selectApp,
  handleNativePanelKey: (key: string) =>
    (captureSettings.value ?? mfaManager.value)?.handleNativePanelKey(key) ?? false,
  focusAppSearch: () => mfaManager.value?.focusAccountFilter(),
});
</script>

<template>
  <section class="app-center-view">
    <template v-if="!activeAppId">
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
          :disabled="app.id === 'documents' && openingDocuments"
          :aria-busy="app.id === 'documents' && openingDocuments"
          :aria-labelledby="`app-title-${app.id}`"
          :aria-describedby="`app-description-${app.id} app-tags-${app.id}`"
          @click="selectApp(app.id)"
        >
          <img :src="app.iconSrc" class="app-card-icon" alt="" draggable="false" />
          <span :id="`app-title-${app.id}`" class="app-card-title">{{ t(app.nameKey) }}</span>
          <span class="app-card-body">
            <span :id="`app-description-${app.id}`" class="app-card-description">{{ t(app.descriptionKey) }}</span>
            <span :id="`app-tags-${app.id}`" class="app-card-tags">
              <span v-for="tagKey in app.tagKeys" :key="tagKey" class="app-card-tag">{{ t(tagKey) }}</span>
            </span>
          </span>
        </button>
      </div>
      <p v-if="openError" class="mx-4 my-2 text-sm text-red-700" role="alert">{{ openError }}</p>
    </template>

    <CaptureSettings v-else-if="activeAppId === 'capture'" ref="captureSettings" @back="selectApp(null)" />
    <MfaManagerApp v-else ref="mfaManager" @back="selectApp(null)" />
  </section>
</template>
