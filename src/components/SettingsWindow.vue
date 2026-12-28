<script setup lang="ts">
import { disable as disableAutostart, enable as enableAutostart, isEnabled as isAutostartEnabledBySystem } from "@tauri-apps/plugin-autostart";
import { computed, onMounted, onScopeDispose, ref, watch } from "vue";
import {
  AlertCircle,
  AppWindow,
  Blocks,
  Box,
  Brush,
  CheckCircle2,
  ChevronRight,
  Cloud,
  ClipboardPaste,
  ClipboardPlus,
  Cpu,
  Database,
  Dock,
  Download,
  ExternalLink,
  Eye,
  Github,
  HardDrive,
  History,
  Info,
  Keyboard,
  ListOrdered,
  LoaderCircle,
  LockKeyhole,
  Move,
  Power,
  RefreshCw,
  Search,
  ScanText,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  SquareCode,
  Tags,
  X,
  Zap,
} from "lucide-vue-next";
import CloudSettingsPanel from "./CloudSettingsPanel.vue";
import SettingsSelect from "./SettingsSelect.vue";
import SettingsSwitchRow from "./SettingsSwitchRow.vue";
import ShortcutBindings from "./ShortcutBindings.vue";
import PrivacySettingsPanel from "./PrivacySettingsPanel.vue";
import StorageSettingsPanel from "./StorageSettingsPanel.vue";
import OcrSettingsPanel from "./OcrSettingsPanel.vue";
import { desktopPlatform } from "../lib/platform";
import UpdateDialog from "./UpdateDialog.vue";
import DownloadProgressBorder from "./DownloadProgressBorder.vue";
import { useUpdater } from "../composables/useUpdater";
import { useSettingsNavigation } from "../composables/useSettingsNavigation";
import { languageOptions, t } from "../i18n";
import { ipasteApi } from "../lib/ipasteApi";
import { formatShortcut } from "../lib/format";
import {
  IPASTE_GITHUB_REPOSITORY_URL,
  openGitHubRepository,
} from "../lib/starPrompt";
import { useIpasteStore } from "../stores/ipasteStore";
import type { AppInfo, Language, PanelLayout, PanelOpenBehavior } from "../types";

const logoUrl = new URL("../../assets/branding/stack/app-source.svg", import.meta.url).href;
const store = useIpasteStore();
type SettingsTab = "general" | "shortcuts" | "ocr" | "privacy" | "storage" | "dataManagement" | "permissions" | "about";
const activeTab = ref<SettingsTab>("general");
const hasOpenedOcr = ref(false);
const ocrNavigationRevision = ref(0);
const settingsLoadError = ref<string | null>(null);
const preferencesLoaded = ref(false);
const showPermissionGuide = ref(false);
const appInfo = ref<AppInfo | null>(null);
const isTauri = "__TAURI_INTERNALS__" in window;
const { isMacOs, hasOcrSettings, isWayland } = desktopPlatform();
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

const appendCopyTimeoutOptions = [
  { label: "1", value: 1 },
  { label: "3", value: 3 },
  { label: "5", value: 5 },
  { label: "10", value: 10 },
];

const panelOpenOptions = computed<Array<{ label: string; value: PanelOpenBehavior; icon: typeof History }>>(() => [
  { label: t("settings.panelOpen.history"), value: "history", icon: History },
  { label: t("settings.panelOpen.lastSelected"), value: "last_selected", icon: Tags },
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

const techStack = computed(() => [
  { name: "Vue 3", detail: t("settings.tech.vue"), icon: Blocks, tone: "emerald" },
  { name: "TypeScript", detail: t("settings.tech.ts"), icon: SquareCode, tone: "blue" },
  { name: "Tauri 2", detail: t("settings.tech.tauri"), icon: AppWindow, tone: "teal" },
  { name: "Rust", detail: t("settings.tech.rust"), icon: Cpu, tone: "slate" },
  { name: "Pinia", detail: t("settings.tech.pinia"), icon: Box, tone: "amber" },
  { name: "Tailwind CSS", detail: t("settings.tech.tailwind"), icon: Brush, tone: "sky" },
  { name: "Vite", detail: t("settings.tech.vite"), icon: Zap, tone: "violet" },
  { name: "SQLite", detail: t("settings.tech.sqlite"), icon: Database, tone: "indigo" },
]);

const appendCopyTimeoutText = computed(() => {
  const label = appendCopyTimeoutOptions.find((option) => option.value === store.appendCopyTimeoutMinutes)?.label ?? "1";
  return t("common.minutes", { value: label });
});

const fixedShortcuts = computed(() => [
  { icon: Search, keys: [formatShortcut("CommandOrControl+F")], action: t("settings.shortcuts.focusSearch") },
  { icon: Move, keys: ["↑", "↓", "←", "→"], action: t("settings.shortcuts.moveCards") },
  { icon: Eye, keys: [isMacOs ? "Cmd" : "Ctrl"], action: t("settings.shortcuts.quickPreview") },
  { icon: ClipboardPaste, keys: ["Enter"], action: t(isWayland ? "common.copy" : "settings.shortcuts.pasteSelected") },
  { icon: X, keys: ["Esc"], action: t("settings.shortcuts.closePanelOrMenu") },
  { icon: History, keys: [formatShortcut("CommandOrControl+1")], action: t("settings.shortcuts.switchHistory") },
  { icon: Tags, keys: [formatShortcut("CommandOrControl+2")], action: t("settings.shortcuts.switchFirstCategory") },
  { icon: ListOrdered, keys: [`${formatShortcut("CommandOrControl+3")} ... ${formatShortcut("CommandOrControl+9")}`], action: t("settings.shortcuts.switchMoreCategories") },
]);

watch(activeTab, (tab) => {
  if (tab === "ocr") hasOpenedOcr.value = true;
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

async function openSourceRepository() {
  await openGitHubRepository();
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

async function updatePanelOpenBehavior(behavior: PanelOpenBehavior) {
  await store.updatePanelOpenBehavior(behavior);
}

async function updatePanelLayout(layout: PanelLayout) {
  await store.updatePanelLayout(layout);
}

async function updateAppendCopyTimeout(minutes: number) {
  await store.updateAppendCopyTimeout(minutes);
}

async function updateLanguage(language: Language) {
  await store.updateLanguage(language);
}

</script>

<template>
  <main class="settings-shell">
    <section class="settings-window">
      <header class="settings-topbar">
        <nav class="settings-tabs" :aria-label="t('settings.tabsLabel')">
          <button
            v-for="tab in tabs"
            :key="tab.id"
            type="button"
            class="settings-tab"
            :class="{ 'settings-tab-active': activeTab === tab.id }"
            :aria-current="activeTab === tab.id ? 'page' : undefined"
            @click="activeTab = tab.id"
          >
            <component :is="tab.icon" :size="16" :stroke-width="1.9" aria-hidden="true" />
            <span>{{ tab.label }}</span>
          </button>
        </nav>
      </header>

      <div class="settings-content subtle-scrollbar">
        <p v-if="settingsLoadError" class="settings-message settings-message-error" role="alert">
          {{ settingsLoadError }}
          <button type="button" class="permission-link" @click="loadPreferences">{{ t("settings.retry") }}</button>
        </p>
        <OcrSettingsPanel v-if="hasOcrSettings && hasOpenedOcr" v-show="activeTab === 'ocr'" :refresh-key="ocrNavigationRevision" />
        <div v-if="activeTab === 'general'" class="settings-section">
          <div class="settings-panel settings-general-panel">
            <section class="settings-general-item settings-language-panel">
              <div class="settings-icon">
                <Sparkles class="size-5" />
              </div>

              <div class="min-w-0 flex-1">
                <h2 class="text-sm font-semibold text-slate-950">{{ t("settings.language.title") }}</h2>
                <p class="mt-1 text-sm text-slate-500">{{ t("settings.language.description") }}</p>
              </div>

              <SettingsSelect
                class="settings-language-select"
                :model-value="store.language"
                :options="languageOptions"
                :label="t('settings.language.title')"
                @update:model-value="updateLanguage"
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
              <div class="settings-icon">
                <SlidersHorizontal class="size-5" />
              </div>

              <div class="min-w-0 flex-1">
                <h2 class="text-sm font-semibold text-slate-950">{{ t("settings.openDefault.title") }}</h2>
                <p class="mt-1 text-sm text-slate-500">{{ t("settings.openDefault.description") }}</p>
              </div>

              <div class="segmented-control">
                <button
                  v-for="option in panelOpenOptions"
                  :key="option.value"
                  type="button"
                  class="segmented-option segmented-option-with-icon"
                  :class="{ 'segmented-option-active': store.panelOpenBehavior === option.value }"
                  @click="updatePanelOpenBehavior(option.value)"
                >
                  <component :is="option.icon" class="size-3.5" />
                  <span>{{ option.label }}</span>
                </button>
              </div>
            </section>

            <section class="settings-general-item settings-general-item-column">
              <div class="settings-panel-heading">
                <div class="settings-icon">
                  <AppWindow class="size-5" />
                </div>
                <div class="min-w-0 flex-1">
                  <h2 class="text-sm font-semibold text-slate-950">{{ t("settings.layout.title") }}</h2>
                  <p class="mt-1 text-sm text-slate-500">{{ t("settings.layout.description") }}</p>
                </div>
              </div>

              <div class="settings-layout-options">
                <button
                  v-for="option in panelLayoutOptions"
                  :key="option.value"
                  type="button"
                  class="layout-option-button"
                  :class="{ 'layout-option-button-active': store.panelLayout === option.value }"
                  :aria-pressed="store.panelLayout === option.value"
                  @click="updatePanelLayout(option.value)"
                >
                  <span class="layout-option-preview" :class="`layout-option-preview-${option.value}`">
                    <span class="layout-preview-categories">
                      <span />
                      <span />
                      <span />
                    </span>
                    <span class="layout-preview-list">
                      <span />
                      <span />
                      <span />
                      <span />
                    </span>
                  </span>
                  <span class="layout-option-label">{{ option.label }}</span>
                </button>
              </div>
            </section>

            <section class="settings-general-item settings-general-item-column">
              <div class="settings-panel-heading">
                <div class="settings-icon">
                  <ClipboardPlus class="size-5" />
                </div>
                <div class="min-w-0 flex-1">
                  <h2 class="text-sm font-semibold text-slate-950">{{ t("settings.appendCopy.title") }}</h2>
                  <p class="mt-1 text-sm text-slate-500">{{ t("settings.appendCopy.description", { duration: appendCopyTimeoutText }) }}</p>
                </div>
              </div>

              <div class="segmented-control settings-retention-control">
                <button
                  v-for="option in appendCopyTimeoutOptions"
                  :key="option.value"
                  type="button"
                  class="segmented-option"
                  :class="{ 'segmented-option-active': store.appendCopyTimeoutMinutes === option.value }"
                  @click="updateAppendCopyTimeout(option.value)"
                >
                  {{ option.label }}
                </button>
              </div>
            </section>
          </div>
        </div>

        <div v-else-if="activeTab === 'shortcuts'" class="settings-section">
          <div class="settings-panel settings-shortcuts-panel">
            <ShortcutBindings v-if="!isWayland" :targets="['panel', 'appCenter', 'authenticator', 'capture']" :disabled="!preferencesLoaded" />

            <section class="settings-shortcuts-item settings-shortcuts-item-column">
              <div class="settings-panel-heading">
                <div class="settings-icon">
                  <Keyboard class="size-5" />
                </div>
                <div class="min-w-0 flex-1">
                  <h2 class="text-sm font-semibold text-slate-950">{{ t("settings.shortcuts.panel.title") }}</h2>
                  <p class="mt-1 text-sm text-slate-500">{{ t("settings.shortcuts.panel.description") }}</p>
                </div>
              </div>

              <div class="settings-shortcut-list">
                <div v-for="shortcut in fixedShortcuts" :key="shortcut.action" class="settings-shortcut-row">
                  <div class="shortcut-kbd-group">
                    <kbd v-for="key in shortcut.keys" :key="key" class="shortcut-kbd">{{ key }}</kbd>
                  </div>
                  <span class="flex min-w-0 items-center gap-2">
                    <component :is="shortcut.icon" class="size-4 shrink-0 text-slate-500" aria-hidden="true" />
                    {{ shortcut.action }}
                  </span>
                </div>
              </div>
            </section>
          </div>
        </div>

        <PrivacySettingsPanel v-else-if="activeTab === 'privacy'" />
        <StorageSettingsPanel v-else-if="activeTab === 'storage'" :preferences-loaded="preferencesLoaded" @open-ocr="activeTab = 'ocr'" />
        <CloudSettingsPanel v-else-if="activeTab === 'dataManagement' && preferencesLoaded" />
        <div v-else-if="activeTab === 'permissions'" class="settings-section">
          <section class="settings-panel items-start">
            <div class="settings-icon">
              <Keyboard class="size-5" />
            </div>

            <div class="min-w-0 flex-1">
              <h2 class="text-sm font-semibold text-slate-950">{{ t("settings.permissions.accessibility.title") }}</h2>
              <p class="mt-1 text-sm leading-6 text-slate-500">
                {{ t("settings.permissions.accessibility.description") }}
              </p>
            </div>

            <button
              type="button"
              class="switch-control"
              :class="{ 'switch-control-active': showPermissionGuide }"
              :aria-label="t('settings.permissions.showGuide')"
              @click="openAccessibilityGuide"
            >
              <span />
            </button>
          </section>

          <section v-if="showPermissionGuide" class="permission-guide">
            <h3 class="text-sm font-semibold text-slate-950">{{ t("settings.permissions.howTo") }}</h3>
            <p class="mt-2 text-sm leading-6 text-slate-600">
              {{ t("settings.permissions.guide") }}
            </p>
            <button type="button" class="permission-link" @click="openAccessibilityGuide">
              <span>{{ t("settings.permissions.open") }}</span>
              <ChevronRight class="size-4" />
            </button>
          </section>
        </div>

        <div v-else-if="activeTab === 'about'" class="settings-section">
          <section class="settings-panel settings-about-panel">
            <header class="about-identity">
              <img class="about-identity-icon" :src="logoUrl" alt="" />
              <div class="about-identity-copy">
                <div class="about-identity-heading">
                  <h2>iPaste</h2>
                  <span class="about-version-badge">v{{ appInfo?.version ?? "0.1.0" }}</span>
                </div>
                <p>{{ t("settings.about.description") }}</p>
              </div>
            </header>

            <section class="about-update-panel" :class="{ 'about-update-panel-error': updater.updateStatus.value === 'error' }">
              <div class="about-update-copy">
                <div class="about-update-icon" :class="{ 'about-update-icon-error': updater.updateStatus.value === 'error' }">
                  <AlertCircle v-if="updater.updateStatus.value === 'error'" class="size-4" />
                  <Download v-else-if="updater.updateStatus.value === 'available' || updater.updateStatus.value === 'downloading'" class="size-4" />
                  <CheckCircle2 v-else-if="updater.updateStatus.value === 'noUpdate' || updater.updateStatus.value === 'ready'" class="size-4" />
                  <RefreshCw v-else class="size-4" />
                </div>
                <div class="min-w-0">
                  <h3 class="about-update-title">{{ t("settings.about.softwareUpdate") }}</h3>
                  <p>{{ updater.updateSummaryText.value }}</p>
                </div>
              </div>

              <button
                type="button"
                class="settings-action-button settings-action-button-primary about-update-button"
                :class="{ 'about-update-button-downloading': updater.updateStatus.value === 'downloading' }"
                :disabled="updater.updateStatus.value === 'checking'"
                @click="updater.openUpdateDialog"
              >
                <ChevronRight
                  v-if="updater.hasAvailableUpdate.value"
                  class="size-4"
                />
                <RefreshCw
                  v-else
                  class="size-4"
                  :class="{ 'update-spin': updater.updateStatus.value === 'checking' }"
                />
                <span>{{ updater.updateButtonText.value }}</span>
                <DownloadProgressBorder
                  v-if="updater.updateStatus.value === 'downloading'"
                  :progress="updater.updateProgressPercent.value"
                  :label="updater.updateButtonText.value"
                />
              </button>
            </section>

            <section class="about-project-repository">
              <Github class="about-project-icon size-5" aria-hidden="true" />
              <div class="about-repository-copy">
                <h3 class="about-repository-title">{{ t("settings.about.repositoryTitle") }}</h3>
                <button type="button" class="about-repository-link" @click="openSourceRepository">
                  <span>{{ IPASTE_GITHUB_REPOSITORY_URL.replace("https://", "") }}</span>
                  <ExternalLink class="size-3.5" />
                </button>
                <p>{{ t("settings.about.starDescription") }}</p>
              </div>
              <button
                type="button"
                class="settings-action-button settings-action-button-primary about-star-button"
                @click="openSourceRepository"
              >
                <span>{{ t("settings.about.starAction") }}</span>
              </button>
            </section>

            <section class="about-tech-section">
              <h3 class="about-section-title">{{ t("settings.about.techStack") }}</h3>
              <div class="tech-stack-grid">
                <div v-for="item in techStack" :key="item.name" class="tech-stack-item">
                  <div class="tech-stack-icon" :class="`tech-stack-icon-${item.tone}`">
                    <component :is="item.icon" class="size-4" />
                  </div>
                  <div class="min-w-0">
                    <strong>{{ item.name }}</strong>
                    <span>{{ item.detail }}</span>
                  </div>
                </div>
              </div>
            </section>
          </section>
        </div>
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
