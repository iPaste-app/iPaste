<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { docApi } from "../documents/api";
import { builtinApps, type AppDefinition, type BuiltinAppId } from "../lib/appCenter";
import { t } from "../i18n";
import MfaManagerApp from "./MfaManagerApp.vue";

const props = withDefaults(defineProps<{ search?: string }>(), { search: "" });
const emit = defineEmits<{ clearSearch: [] }>();
const activeAppId = ref<BuiltinAppId | null>(null);
const mfaManager = ref<InstanceType<typeof MfaManagerApp> | null>(null);
const activeApp = computed(() => builtinApps.find((app) => app.id === activeAppId.value) ?? null);
const visibleApps = computed(() => builtinApps.filter((app) =>
  `${t(app.nameKey)} ${t(app.descriptionKey)}`.toLocaleLowerCase().includes(props.search.trim().toLocaleLowerCase()),
));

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
  emit("clearSearch");
  activeAppId.value = app.id;
}

function closeApp() {
  emit("clearSearch");
  activeAppId.value = null;
}

defineExpose({
  handleNativePanelKey: (key: string) => mfaManager.value?.handleNativePanelKey(key) ?? false,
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
          v-for="app in visibleApps"
          :key="app.id"
          type="button"
          class="app-card"
          :disabled="app.id === 'documents' && openingLibrary"
          :aria-busy="app.id === 'documents' && openingLibrary"
          @click="openApp(app)"
        >
          <span class="app-card-icon" aria-hidden="true">
            <img :src="app.iconSrc" class="size-6" alt="" draggable="false" />
          </span>
          <span class="app-card-body">
            <span class="app-card-title">{{ t(app.nameKey) }}</span>
            <span class="app-card-description">{{ t(app.descriptionKey) }}</span>
          </span>
        </button>
      </div>
      <p v-if="openError" role="alert">{{openError}}</p>
      <div v-if="!visibleApps.length" class="mfa-empty" role="status">{{ t('apps.mfa.noMatches') }}</div>
    </template>

    <template v-else>
      <MfaManagerApp v-if="activeApp.id === 'mfa-manager'" ref="mfaManager" :search="search" @back="closeApp" />
    </template>
  </section>
</template>
