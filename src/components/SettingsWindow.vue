<script setup lang="ts">
import { disable as disableAutostart, enable as enableAutostart, isEnabled as isAutostartEnabledBySystem } from "@tauri-apps/plugin-autostart";
import { computed, onMounted, onScopeDispose, ref, watch } from "vue";
import {
  Check,
  ChevronRight,
  Cloud,
  ClipboardClock,
  Dock,
  HardDrive,
  Info,
  Keyboard,
  Languages,
  LayoutPanelTop,
  LoaderCircle,
  LockKeyhole,
  Power,
  ScanText,
  ShieldCheck,
  SlidersHorizontal,
  SquareMousePointer,
} from "lucide-vue-next";
import AboutSettingsPanel from "./AboutSettingsPanel.vue";
import CloudSettingsPanel from "./CloudSettingsPanel.vue";
import SettingsSelect from "./SettingsSelect.vue";
import SettingsSwitchRow from "./SettingsSwitchRow.vue";
import ShortcutsSettingsPanel from "./ShortcutsSettingsPanel.vue";
import PrivacySettingsPanel from "./PrivacySettingsPanel.vue";
import StorageSettingsPanel from "./StorageSettingsPanel.vue";
import OcrSettingsPanel from "./OcrSettingsPanel.vue";
import UpdateDialog from "./UpdateDialog.vue";
import { useUpdater } from "../composables/useUpdater";
import { useSettingsNavigation } from "../composables/useSettingsNavigation";
import { languageOptions, t } from "../i18n";
import { vSettingsTrack } from "../directives/settingsTrack";
import { ipasteApi } from "../lib/ipasteApi";
import { desktopPlatform } from "../lib/platform";
import { useIpasteStore } from "../stores/ipasteStore";
import type { AppInfo, PanelLayout, PanelOpenBehavior } from "../types";

const store = useIpasteStore();
type SettingsTab = "general" | "shortcuts" | "ocr" | "privacy" | "storage" | "dataManagement" | "permissions" | "about";
const activeTab = ref<SettingsTab>("general");
const content = ref<HTMLElement | null>(null);
const hasOpenedOcr = ref(false);
const ocrNavigationRevision = ref(0);
const settingsLoadError = ref<string | null>(null);
const preferencesLoaded = ref(false);
const showPermissionGuide = ref(false);
const appInfo = ref<AppInfo | null>(null);
const isTauri = "__TAURI_INTERNALS__" in window;
const { isMacOs, hasOcrSettings } = desktopPlatform();
const initialTab = new URLSearchParams(window.location.search).get("tab");
if (initialTab === "shortcuts") {
  activeTab.value = "shortcuts";
} else if (hasOcrSettings && initialTab === "ocr") {
  activeTab.value = "ocr";
  hasOpenedOcr.value = true;
}
const autostartEnabled = ref<boolean | null>(null);
const isLoadingAutostart = ref(true);
const isUpdatingAutostart = ref(false);
const autostartError = ref<string | null>(null);
const isUpdatingDockIcon = ref(false);
const dockIconError = ref<string | null>(null);
const updater = useUpdater();

useSettingsNavigation((target) => {
  if (target !== "ocr") {
    activeTab.value = "shortcuts";
    return;
  }
  if (!hasOcrSettings) return;
  activeTab.value = "ocr";
  hasOpenedOcr.value = true;
  ocrNavigationRevision.value++;
}, (error) => { settingsLoadError.value = t("settings.loadError", { error: String(error) }); });

const appendCopyTimeoutOptions = [1, 3, 5, 10];
const panelOpenOptions = computed<Array<{ label: string; value: PanelOpenBehavior }>>(() => [
  { label: t("settings.panelOpen.history"), value: "history" },
  { label: t("settings.panelOpen.lastSelected"), value: "last_selected" },
]);

const panelLayoutOptions = computed<Array<{ label: string; value: PanelLayout }>>(() => [
  { label: t("settings.layout.top"), value: "top" },
  { label: t("settings.layout.side"), value: "side" },
]);

const tabs = computed(() => {
  const items: Array<{ id: SettingsTab; label: string; icon: typeof SlidersHorizontal }> = [
    { id: "general", label: t("settings.tabs.general"), icon: SlidersHorizontal },
    { id: "shortcuts", label: t("settings.tabs.shortcuts"), icon: Keyboard },
    { id: "privacy", label: t("settings.tabs.privacy"), icon: LockKeyhole },
    { id: "storage", label: t("settings.tabs.storage"), icon: HardDrive },
    { id: "dataManagement", label: t("settings.tabs.dataManagement"), icon: Cloud },
    { id: "about", label: t("settings.tabs.about"), icon: Info },
  ];

  if (hasOcrSettings) {
    items.splice(2, 0, { id: "ocr", label: t("settings.tabs.ocr"), icon: ScanText });
  }

  if (isMacOs) {
    items.splice(items.length - 1, 0, { id: "permissions", label: t("settings.tabs.permissions"), icon: ShieldCheck });
  }

  return items;
});

function navigateTabs(event: KeyboardEvent) {
  if (event.altKey || event.metaKey || event.ctrlKey || event.isComposing) return;
  const items = tabs.value;
  const index = items.findIndex(tab => tab.id === activeTab.value);
  let next: number;
  switch (event.key) {
    case "Home": next = 0; break;
    case "End": next = items.length - 1; break;
    case "ArrowUp": next = (index - 1 + items.length) % items.length; break;
    case "ArrowDown": next = (index + 1) % items.length; break;
    default: return;
  }
  event.preventDefault();
  activeTab.value = items[next].id;
  (event.currentTarget as HTMLElement).querySelectorAll("button")[next]?.focus();
}

watch(activeTab, (tab) => {
  if (tab === "ocr") hasOpenedOcr.value = true;
  if (content.value) content.value.scrollTop = 0;
});

// Keep status up to date even while another settings tab is active.
const cloudSubscription = store.listenForCloudStatus().catch(() => {
  console.warn("[iPaste] Could not listen for cloud status");
});
onScopeDispose(() => { void cloudSubscription.then(stop => stop?.()); });

onMounted(() => {
  void loadPreferences();
  void loadAutostartStatus();
  void ipasteApi.appInfo().then((info) => { appInfo.value = info; }).catch(() => {});
});

async function loadPreferences() {
  settingsLoadError.value = null;
  try {
    await store.loadSettings();
    preferencesLoaded.value = true;
  } catch (error) {
    settingsLoadError.value = t("settings.loadError", { error: String(error) });
  }
}

async function openAccessibilityGuide() {
  showPermissionGuide.value = true;
  await ipasteApi.openAccessibilitySettings();
}

async function loadAutostartStatus() {
  isLoadingAutostart.value = true;
  autostartError.value = null;
  try {
    autostartEnabled.value = isTauri ? await isAutostartEnabledBySystem() : false;
  } catch (unknownError) {
    autostartError.value = t("settings.autostart.readError", { error: String(unknownError) });
  } finally {
    isLoadingAutostart.value = false;
  }
}

async function toggleAutostart() {
  if (autostartEnabled.value === null || isLoadingAutostart.value || isUpdatingAutostart.value) return;

  const nextEnabled = !autostartEnabled.value;
  isUpdatingAutostart.value = true;
  autostartError.value = null;
  try {
    if (isTauri) {
      if (nextEnabled) {
        await enableAutostart();
      } else {
        await disableAutostart();
      }
      autostartEnabled.value = await isAutostartEnabledBySystem();
    } else {
      autostartEnabled.value = nextEnabled;
    }
  } catch (unknownError) {
    autostartError.value = t("settings.autostart.updateError", { error: String(unknownError) });
  } finally {
    isUpdatingAutostart.value = false;
  }
}

async function toggleDockIcon() {
  if (!preferencesLoaded.value || isUpdatingDockIcon.value) return;
  isUpdatingDockIcon.value = true;
  dockIconError.value = null;
  try {
    await store.updateDockIcon(!store.showDockIcon);
  } catch (error) {
    dockIconError.value = t("settings.dock.updateError", { error: String(error) });
  } finally {
    isUpdatingDockIcon.value = false;
  }
}
</script>

<template>
  <main class="settings-shell">
    <section class="settings-window">
      <nav class="settings-sidebar" :aria-label="t('settings.tabsLabel')">
        <div
          v-settings-track class="settings-tabs settings-track" role="tablist" aria-orientation="vertical"
          :aria-label="t('settings.tabsLabel')" @keydown="navigateTabs"
        >
          <button
            v-for="tab in tabs" :id="`settings-tab-${tab.id}`" :key="tab.id"
            type="button" role="tab" class="settings-tab" aria-controls="settings-content"
            :class="{ 'settings-tab-active': activeTab === tab.id }"
            :aria-current="activeTab === tab.id ? 'page' : undefined"
            :aria-selected="activeTab === tab.id" :tabindex="activeTab === tab.id ? 0 : -1"
            @click="activeTab = tab.id"
          >
            <component :is="tab.icon" :size="17" :stroke-width="1.8" aria-hidden="true" />
            <span>{{ tab.label }}</span>
          </button>
        </div>
      </nav>

      <div
        id="settings-content" ref="content" class="settings-content subtle-scrollbar"
        role="tabpanel" :aria-labelledby="`settings-tab-${activeTab}`" tabindex="0"
      >
        <p v-if="settingsLoadError" class="settings-message settings-message-error" role="alert">
          {{ settingsLoadError }}
          <button type="button" class="permission-link" @click="loadPreferences">{{ t("settings.retry") }}</button>
        </p>
        <OcrSettingsPanel v-if="hasOcrSettings && hasOpenedOcr" v-show="activeTab === 'ocr'" :refresh-key="ocrNavigationRevision" />
        <div v-if="activeTab === 'general'" class="settings-panel settings-general-panel" :class="{ 'with-dock': isMacOs }">
          <section class="settings-general-item settings-language-panel">
            <Languages class="preference-icon" aria-hidden="true" />
            <h2>{{ t("settings.language.title") }}</h2>
            <SettingsSelect
              class="preference-control"
              :model-value="store.language"
              :options="languageOptions"
              :label="t('settings.language.title')"
              @update:model-value="store.updateLanguage"
            />
          </section>

          <SettingsSwitchRow
            :icon="Power"
            :title="t('settings.autostart.title')"
            :description="t('settings.autostart.description')"
            :enabled="autostartEnabled"
            :busy="isLoadingAutostart || isUpdatingAutostart"
            :error="autostartError"
            @toggle="toggleAutostart"
          >
            <template #pending>
              <div class="autostart-pending" role="status">
                <LoaderCircle v-if="isLoadingAutostart" class="size-4 update-spin" aria-hidden="true" />
                <span v-if="isLoadingAutostart" class="sr-only">{{ t("settings.autostart.checking") }}</span>
                <button v-else type="button" class="permission-link" @click="loadAutostartStatus">{{ t("settings.retry") }}</button>
              </div>
            </template>
          </SettingsSwitchRow>

          <SettingsSwitchRow
            v-if="isMacOs"
            :icon="Dock"
            :title="t('settings.dock.title')"
            :description="t('settings.dock.description')"
            :enabled="preferencesLoaded ? store.showDockIcon : null"
            :busy="isUpdatingDockIcon"
            :error="dockIconError"
            @toggle="toggleDockIcon"
          />

          <section class="settings-general-item">
            <SquareMousePointer class="preference-icon" aria-hidden="true" />
            <h2 id="open-default-title">{{ t("settings.openDefault.title") }}</h2>
            <div v-settings-track class="preference-control segmented-control settings-track" role="group" aria-labelledby="open-default-title">
              <button
                v-for="option in panelOpenOptions" :key="option.value" type="button" class="segmented-option"
                :aria-pressed="store.panelOpenBehavior === option.value"
                @click="store.updatePanelOpenBehavior(option.value)"
              >{{ option.label }}</button>
            </div>
          </section>

          <section class="settings-general-item settings-layout-row">
            <LayoutPanelTop class="preference-icon" aria-hidden="true" />
            <h2 id="layout-title">{{ t("settings.layout.title") }}</h2>
            <div
              v-settings-track="'[aria-pressed=true] .layout-option-preview'"
              class="preference-control settings-layout-options settings-track" role="group" aria-labelledby="layout-title"
            >
              <button
                v-for="option in panelLayoutOptions" :key="option.value" type="button" class="layout-option-button"
                :aria-pressed="store.panelLayout === option.value" @click="store.updatePanelLayout(option.value)"
              >
                <span class="layout-option-preview" :class="`layout-option-preview-${option.value}`" aria-hidden="true">
                  <span class="layout-preview-categories"><i v-for="n in 3" :key="n" /></span>
                  <span class="layout-preview-list"><i v-for="n in 4" :key="n" /></span>
                </span>
                <span class="layout-option-label">{{ option.label }}<Check :size="13" :stroke-width="2.5" aria-hidden="true" /></span>
              </button>
            </div>
          </section>

          <section class="settings-general-item">
            <ClipboardClock class="preference-icon" aria-hidden="true" />
            <h2 id="append-timeout-title">{{ t("settings.appendCopy.title") }}</h2>
            <div v-settings-track class="preference-control segmented-control settings-track" role="group" aria-labelledby="append-timeout-title">
              <button
                v-for="minutes in appendCopyTimeoutOptions" :key="minutes" type="button" class="segmented-option"
                :aria-pressed="store.appendCopyTimeoutMinutes === minutes" @click="store.updateAppendCopyTimeout(minutes)"
              >{{ t("common.minutes", { value: minutes }) }}</button>
            </div>
          </section>
        </div>

        <ShortcutsSettingsPanel v-else-if="activeTab === 'shortcuts'" :disabled="!preferencesLoaded" />
        <PrivacySettingsPanel v-else-if="activeTab === 'privacy'" />
        <StorageSettingsPanel v-else-if="activeTab === 'storage'" :preferences-loaded="preferencesLoaded" @open-ocr="activeTab = 'ocr'" />
        <CloudSettingsPanel v-else-if="activeTab === 'dataManagement' && preferencesLoaded" />
        <div v-else-if="activeTab === 'permissions'" class="settings-section">
          <section class="settings-panel flex items-start gap-4 pt-5">
            <div class="min-w-0 flex-1">
              <h2 class="settings-group-heading">{{ t("settings.permissions.accessibility.title") }}</h2>
              <p class="mt-1 text-sm leading-6 text-slate-500">
                {{ t("settings.permissions.accessibility.description") }}
              </p>
            </div>

            <button
              type="button"
              class="switch-control"
              :class="{ 'switch-control-active': showPermissionGuide }"
              :aria-label="t('settings.permissions.showGuide')" :aria-expanded="showPermissionGuide"
              @click="openAccessibilityGuide"
            >
              <span />
            </button>
          </section>

          <section v-if="showPermissionGuide" class="permission-guide">
            <h3 class="settings-group-heading">{{ t("settings.permissions.howTo") }}</h3>
            <p class="mt-2 text-sm leading-6 text-slate-600">
              {{ t("settings.permissions.guide") }}
            </p>
            <button type="button" class="permission-link" @click="openAccessibilityGuide">
              <span>{{ t("settings.permissions.open") }}</span>
              <ChevronRight class="size-4" />
            </button>
          </section>
        </div>

        <AboutSettingsPanel v-else-if="activeTab === 'about'" :version="appInfo?.version" :updater="updater" />
      </div>
    </section>

    <UpdateDialog
      :open="updater.updateDialogOpen.value"
      :status="updater.updateStatus.value"
      :update="updater.availableUpdate.value"
      :current-version="appInfo?.version"
      :error="updater.updateError.value"
      :error-phase="updater.updateErrorPhase.value"
      :downloaded-bytes="updater.updateDownloadedBytes.value"
      :total-bytes="updater.updateTotalBytes.value"
      @dismiss="updater.dismissUpdateDialog"
      @install="updater.installAvailableUpdate"
      @retry="updater.retryUpdate"
      @relaunch="updater.relaunchForUpdate"
    />
  </main>
</template>
