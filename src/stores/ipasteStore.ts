import { listen } from "@tauri-apps/api/event";
import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { cleanLanguage, setLanguage } from "../i18n";
import { clearThumbnailCache } from "../composables/useImageThumbnail";
import { disconnectedCloudSettings } from "../lib/cloudApi";
import { ipasteApi } from "../lib/ipasteApi";
import { categoryOrderByIds, compareCategoryItemOrder, compareClipOrder } from "../lib/clipOrder";
import { matchesClipQuery } from "../lib/clipSearch";
import { shortcutDefaults } from "../lib/shortcuts";
import type {
  AppendCopyChangedEvent,
  AppSettings,
  CapturedEvent,
  Category,
  CategoryItem,
  ClipItem,
  ClipUpdatedEvent,
  ClipViewItem,
  CloudSettings,
  ListeningChangedEvent,
  Language,
  OcrMode,
  PanelLayout,
  PanelOpenBehavior,
  SettingsChangedEvent,
} from "../types";

const CATEGORY_COLORS = ["#0D9488", "#2563EB", "#7C3AED", "#D97706", "#DC2626", "#475569"];
const DEFAULT_RETENTION_DAYS = 30;
const DEFAULT_APPEND_COPY_TIMEOUT_MINUTES = 1;
const APPEND_COPY_TIMEOUT_OPTIONS = [1, 3, 5, 10];
const DEFAULT_PANEL_LAYOUT: PanelLayout = "top";
const DEFAULT_OCR_MODE: OcrMode = "fast";
const DEFAULT_LANGUAGE: Language = "en";
const CLIP_PAGE_SIZE = 20;
const isTauri = "__TAURI_INTERNALS__" in window;

export const useIpasteStore = defineStore("ipaste", () => {
  const clips = ref<ClipItem[]>([]);
  const categories = ref<Category[]>([]);
  const categoryItems = ref<CategoryItem[]>([]);
  const selectedCategoryId = ref<string>("history");
  const selectedIndex = ref(0);
  const search = ref("");
  const shortcut = ref<string>(shortcutDefaults.panel);
  const documentShortcut = ref<string>(shortcutDefaults.document);
  const appCenterShortcut = ref<string>(shortcutDefaults.appCenter);
  const authenticatorShortcut = ref<string>(shortcutDefaults.authenticator);
  const isListening = ref(true);
  const isAppendCopyEnabled = ref(false);
  const isLoading = ref(false);
  const isLoadingMoreClips = ref(false);
  const isUpdatingPin = ref(false);
  const isReorderingCategoryItems = ref(false);
  const hasMoreClips = ref(false);
  const clipTotalCount = ref(0);
  const visibleHistoryTotalCount = ref(0);
  const error = ref<string | null>(null);
  const retentionDays = ref(DEFAULT_RETENTION_DAYS);
  const appendCopyTimeoutMinutes = ref(DEFAULT_APPEND_COPY_TIMEOUT_MINUTES);
  const panelOpenBehavior = ref<PanelOpenBehavior>("history");
  const panelLayout = ref<PanelLayout>(DEFAULT_PANEL_LAYOUT);
  const ocrMode = ref<OcrMode>(DEFAULT_OCR_MODE);
  const language = ref<Language>(DEFAULT_LANGUAGE);
  const cloud = ref<CloudSettings>(disconnectedCloudSettings());
  const canSync = computed(() => cloud.value.enabled && cloud.value.hasApiKey);
  let lastCloudWake = 0;
  let categoryRequestId = 0;
  let backgroundSyncTimer: number | null = null;
  let clipRequestId = 0;
  let loadedClipSearch = "";
  let isReloadingClips = false;
  let historyRevision = 0;
  let historyNeedsReload = false;

  const activeCategory = computed(() =>
    categories.value.find((category) => category.id === selectedCategoryId.value),
  );

  // Keep card objects stable while typing; only rebuild them when their source changes.
  const sourceItems = computed<ClipViewItem[]>(() => {
    if (selectedCategoryId.value === "history") {
      return [...clips.value].sort(compareClipOrder).map((clip) => ({ ...clip, collection: "history" as const }));
    }
    return categoryItems.value
      .filter((item) => item.categoryId === selectedCategoryId.value)
      .sort(compareCategoryItemOrder)
      .map((item) => ({ ...item, collection: "category" as const }));
  });

  const visibleItems = computed<ClipViewItem[]>(() => {
    const query = search.value.trim().toLowerCase();
    const source = sourceItems.value;
    return query ? source.filter((item) => matchesClipQuery(item, query)) : source;
  });

  const selectedItem = computed(() => visibleItems.value[selectedIndex.value]);

  async function load() {
    isLoading.value = true;
    error.value = null;

    try {
      const snapshot = await ipasteApi.snapshot();
      clips.value = snapshot.clips;
      loadedClipSearch = "";
      hasMoreClips.value = snapshot.hasMoreClips;
      clipTotalCount.value = snapshot.clipTotalCount;
      visibleHistoryTotalCount.value = snapshot.clipTotalCount;
      categories.value = snapshot.categories;
      categoryItems.value = snapshot.categoryItems;
      shortcut.value = snapshot.shortcut;
      appCenterShortcut.value = snapshot.settings.appCenterShortcut;
      documentShortcut.value = snapshot.settings.documentShortcut ?? shortcutDefaults.document;
      authenticatorShortcut.value = snapshot.settings.authenticatorShortcut ?? shortcutDefaults.authenticator;
      isListening.value = snapshot.isListening;
      isAppendCopyEnabled.value = snapshot.isAppendCopyEnabled;
      retentionDays.value = snapshot.settings.retentionDays;
      appendCopyTimeoutMinutes.value = cleanAppendCopyTimeoutMinutes(snapshot.settings.appendCopyTimeoutMinutes);
      panelOpenBehavior.value = snapshot.settings.panelOpenBehavior;
      panelLayout.value = cleanPanelLayout(snapshot.settings.panelLayout);
      ocrMode.value = cleanOcrMode(snapshot.settings.ocrMode);
      language.value = cleanLanguage(snapshot.settings.language);
      setLanguage(language.value);
      setCloudStatus(snapshot.settings.cloud);

      if (!categories.value.some((category) => category.id === selectedCategoryId.value)) {
        selectedCategoryId.value = "history";
      }
      clampSelection();
    } catch (unknownError) {
      error.value = String(unknownError);
    } finally {
      isLoading.value = false;
    }
  }

  async function loadSettings() {
    const before = cloud.value;
    const settings = await ipasteApi.settings();
    applySettings(cloud.value === before ? settings : { ...settings, cloud: cloud.value });
  }

  async function listenForSettings() {
    if (!isTauri) return;
    return listen<SettingsChangedEvent>("ipaste://settings-changed", ({ payload }) => applySettings(payload.settings));
  }

  async function listenForCloudStatus() {
    if (!isTauri) return;
    return listen<CloudSettings>("ipaste://cloud-status", ({ payload }) => setCloudStatus(payload));
  }

  async function bindEvents() {
    if (!isTauri) return;

    await listen<CapturedEvent>("ipaste://clipboard-captured", (event) => {
      upsertClip(event.payload.clip, event.payload.clipTotalCount, event.payload.wasInserted);
    });

    await listen<ListeningChangedEvent>("ipaste://listening-changed", (event) => {
      isListening.value = event.payload.isListening;
    });

    await listen<AppendCopyChangedEvent>("ipaste://append-copy-changed", (event) => {
      isAppendCopyEnabled.value = event.payload.isEnabled;
    });

    await listen<ClipUpdatedEvent>("ipaste://clip-updated", (event) => {
      if (event.payload.mergedFromId && event.payload.mergedFromId !== event.payload.item.id) {
        if (event.payload.collection === "history") {
          clips.value = clips.value.filter((clip) => clip.id !== event.payload.mergedFromId);
          clipTotalCount.value = Math.max(0, clipTotalCount.value - 1);
          visibleHistoryTotalCount.value = Math.max(0, visibleHistoryTotalCount.value - 1);
        } else {
          categoryItems.value = categoryItems.value.filter((item) => item.id !== event.payload.mergedFromId);
        }
      }
      patchItem(event.payload.collection, event.payload.item);
      if (event.payload.collection === "category") {
        syncCloudInBackground();
      } else {
        historyRevision += 1;
        void reloadClips({ preserveSelection: true, minCount: clips.value.length });
      }
    });

    await listen("ipaste://history-pruned", () => {
      historyRevision += 1;
      void reloadClips({ preserveSelection: true, minCount: clips.value.length });
    });
    await listen("ipaste://preview-cache-cleared", clearThumbnailCache);
    await listenForSettings();
    const stopStatus = await listenForCloudStatus();
    const stopCategories = await listen("ipaste://categories-changed", refreshCloudCategories);

    const stopVisibility = await listen<{ visible: boolean }>("ipaste://panel-visibility-changed", (event) => {
      if (event.payload.visible) {
        activatePanelDefault();
        wakeCloudOnPanelOpen();
      }
    });

    // Native sync can finish between the initial snapshot and listener registration.
    // Only an active connection can have changed categories during that gap.
    const wasActive = canSync.value;
    await refreshCloudStatus();
    if (wasActive || canSync.value) await refreshCloudCategories();

    return () => {
      stopStatus?.();
      stopCategories();
      stopVisibility();
      categoryRequestId++;
      clearBackgroundSyncTimer();
    };
  }

  async function createCategory(name: string, options: { select?: boolean } = {}) {
    const color = CATEGORY_COLORS[categories.value.length % CATEGORY_COLORS.length];
    const category = await ipasteApi.createCategory(name, color);
    categories.value = [...categories.value, category].sort(compareSortOrder);
    syncCloudInBackground();
    if (options.select ?? true) {
      selectedCategoryId.value = category.id;
      selectedIndex.value = 0;
    }
    return category;
  }

  async function loadMoreClips() {
    if (selectedCategoryId.value !== "history" || isLoadingMoreClips.value || !hasMoreClips.value) return;
    if (isReloadingClips || isUpdatingPin.value || search.value !== loadedClipSearch) return;
    if (historyNeedsReload) {
      await reloadClips({ preserveSelection: true, minCount: clips.value.length + CLIP_PAGE_SIZE });
      return;
    }

    const requestId = clipRequestId;
    const revision = historyRevision;
    const query = search.value;
    isLoadingMoreClips.value = true;
    try {
      const page = await ipasteApi.listClips(clips.value.length, CLIP_PAGE_SIZE, query);
      if (requestId !== clipRequestId || query !== search.value) return;
      if (revision !== historyRevision) {
        await reloadClips({ preserveSelection: true, minCount: clips.value.length + CLIP_PAGE_SIZE });
        return;
      }
      const existingIds = new Set(clips.value.map((clip) => clip.id));
      clips.value = [
        ...clips.value,
        ...page.clips.filter((clip) => !existingIds.has(clip.id)),
      ];
      hasMoreClips.value = page.hasMore;
      visibleHistoryTotalCount.value = page.totalCount;
      clipTotalCount.value = page.allCount;
      clampSelection();
    } catch (unknownError) {
      if (requestId === clipRequestId && query === search.value) {
        error.value = String(unknownError);
      }
    } finally {
      if (requestId === clipRequestId) isLoadingMoreClips.value = false;
    }
  }

  async function reloadClips(options: {
    preserveSelection?: boolean;
    minCount?: number;
    revealId?: string;
    signal?: AbortSignal;
  } = {}) {
    const requestId = ++clipRequestId;
    const query = search.value;
    const selection = options.preserveSelection && selectedCategoryId.value === "history"
      ? selectedItem.value : undefined;
    const minCount = Math.max(CLIP_PAGE_SIZE, options.minCount ?? CLIP_PAGE_SIZE);
    const targetId = options.revealId ?? selection?.id;
    isReloadingClips = true;
    isLoadingMoreClips.value = false;
    historyNeedsReload = true;
    const isCurrent = () => requestId === clipRequestId && query === search.value
      && !options.signal?.aborted && (!options.revealId || selectedCategoryId.value === "history");

    try {
      // Keep offsets contiguous when revealing a search result or preserving an unpinned item.
      // Restart if a capture changes offsets while the pages are in flight.
      while (isCurrent()) {
        const revision = historyRevision;
        let page = await ipasteApi.listClips(0, options.revealId ? 100 : Math.min(100, minCount), query);
        if (!isCurrent()) return;
        const items = [...page.clips];
        while (revision === historyRevision && page.hasMore && page.clips.length > 0
          && ((options.minCount !== undefined && items.length < minCount)
            || (targetId && !items.some((item) => item.id === targetId)))) {
          page = await ipasteApi.listClips(items.length, 100, query);
          if (!isCurrent()) return;
          items.push(...page.clips);
        }
        if (revision !== historyRevision) continue;
        if (options.revealId && !items.some((item) => item.id === options.revealId)) return;

        const currentSelection = selectedItem.value;
        clips.value = items.sort(compareClipOrder);
        loadedClipSearch = query;
        hasMoreClips.value = page.hasMore;
        visibleHistoryTotalCount.value = page.totalCount;
        clipTotalCount.value = page.allCount;
        historyNeedsReload = false;
        if (options.preserveSelection) restoreSelection(currentSelection);
        else if (selectedCategoryId.value === "history") selectedIndex.value = 0;
        return;
      }
    } catch (unknownError) {
      if (isCurrent() && !options.revealId) {
        error.value = String(unknownError);
      }
    } finally {
      if (requestId === clipRequestId) isReloadingClips = false;
    }
  }

  async function revealClip(item: ClipViewItem, signal: AbortSignal) {
    const categoryId = item.collection === "history" ? "history" : item.categoryId;
    const isCurrent = () => !signal.aborted && selectedCategoryId.value === categoryId;
    const findIndex = () => visibleItems.value.findIndex((entry) => entry.id === item.id);
    if (!isCurrent()) return false;

    let index = findIndex();
    if (index < 0 && item.collection === "history") {
      await reloadClips({ revealId: item.id, minCount: clips.value.length, preserveSelection: true, signal });
      if (!isCurrent()) return false;
      index = findIndex();
    }
    if (index < 0) return false;

    setSelectedIndex(index);
    return true;
  }

  async function createCategoryWithClip(name: string, source: ClipViewItem, options: { select?: boolean } = {}) {
    const color = CATEGORY_COLORS[categories.value.length % CATEGORY_COLORS.length];
    const { category, item } = await ipasteApi.createCategoryWithClip(name, color, source);
    categories.value = [...categories.value, category].sort(compareSortOrder);
    recordFavorite(source, item);
    if (options.select ?? true) {
      selectedCategoryId.value = category.id;
      selectedIndex.value = 0;
    }
    return { category, item };
  }

  async function renameCategory(category: Category, name: string) {
    const next = await ipasteApi.updateCategory(category.id, name, category.color);
    categories.value = categories.value.map((item) => (item.id === next.id ? next : item));
    syncCloudInBackground();
  }

  async function updateCategoryColor(category: Category, color: string) {
    const next = await ipasteApi.updateCategory(category.id, category.name, color);
    categories.value = categories.value.map((item) => (item.id === next.id ? next : item));
    syncCloudInBackground();
  }

  async function deleteCategory(id: string) {
    await ipasteApi.deleteCategory(id);
    categories.value = categories.value.filter((category) => category.id !== id);
    categoryItems.value = categoryItems.value.filter((item) => item.categoryId !== id);
    selectedCategoryId.value = "history";
    selectedIndex.value = 0;
    syncCloudInBackground();
  }

  async function addToCategory(source: ClipViewItem, categoryId: string) {
    recordFavorite(source, await ipasteApi.addClipToCategory(source, categoryId));
  }

  function recordFavorite(source: ClipViewItem, item: CategoryItem) {
    if (categoryItems.value.some((entry) => entry.id === item.id)) return;
    categoryItems.value = [...categoryItems.value, item].sort(compareCategoryItemOrder);
    const historyId = originalClipId(source);
    clips.value = clips.value.map((clip) =>
      clip.id === historyId ? { ...clip, favoriteCount: clip.favoriteCount + 1 } : clip,
    );
    syncCloudInBackground();
  }

  async function removeCategoryItem(id: string) {
    await ipasteApi.removeCategoryItem(id);
    categoryItems.value = categoryItems.value.filter((item) => item.id !== id);
    clampSelection();
    syncCloudInBackground();
  }

  async function deleteClip(id: string) {
    await ipasteApi.deleteClip(id);
    historyRevision += 1;
    const hadClip = clips.value.some((clip) => clip.id === id);
    clips.value = clips.value.filter((clip) => clip.id !== id);
    if (hadClip) {
      clipTotalCount.value = Math.max(0, clipTotalCount.value - 1);
      visibleHistoryTotalCount.value = Math.max(0, visibleHistoryTotalCount.value - 1);
    }
    clampSelection();
  }

  async function renameClip(item: ClipViewItem, displayName: string | null) {
    const next = await ipasteApi.renameClip(item.id, item.collection, displayName);
    patchItem(item.collection, next);
    if (item.collection === "category") {
      syncCloudInBackground();
    }
  }

  async function togglePinned(item: ClipViewItem) {
    if (isUpdatingPin.value || isReorderingCategoryItems.value) return;
    const source = item.collection === "history" ? clips.value : categoryItems.value;
    const current = source.find((entry) => entry.id === item.id);
    if (!current) return;
    isUpdatingPin.value = true;
    error.value = null;
    if (item.collection === "history") {
      clipRequestId += 1;
      isReloadingClips = false;
      isLoadingMoreClips.value = false;
    }
    try {
      const next = await ipasteApi.setClipPinned(item.id, item.collection, !current.isPinned);
      patchItem(item.collection, next);
      if (item.collection === "history") {
        historyRevision += 1;
        await reloadClips({ preserveSelection: true, minCount: clips.value.length });
      } else {
        syncCloudInBackground();
      }
    } catch (unknownError) {
      error.value = String(unknownError);
    } finally {
      isUpdatingPin.value = false;
    }
  }

  async function reorderCategories(categoryIds: string[]) {
    if (categoryIds.length !== categories.value.length) return;

    const previous = categories.value;
    categories.value = orderCategoriesByIds(previous, categoryIds);

    try {
      categories.value = await ipasteApi.reorderCategories(categoryIds);
      syncCloudInBackground();
    } catch (unknownError) {
      categories.value = previous;
      error.value = String(unknownError);
      throw unknownError;
    }
  }

  async function reorderCategoryItems(categoryId: string, itemIds: string[]) {
    if (isUpdatingPin.value || isReorderingCategoryItems.value) return;
    const targetItems = categoryItems.value.filter((item) => item.categoryId === categoryId);
    const ordered = categoryOrderByIds(targetItems, itemIds);
    if (!ordered) return;

    const previous = categoryItems.value;
    const selectedItemId = selectedItem.value?.collection === "category" ? selectedItem.value.id : null;
    categoryItems.value = [
      ...previous.filter((item) => item.categoryId !== categoryId),
      ...ordered,
    ].sort(compareCategoryItemOrder);
    restoreCategorySelection(selectedItemId);
    isReorderingCategoryItems.value = true;

    try {
      categoryItems.value = await ipasteApi.reorderCategoryItems(categoryId, itemIds);
      restoreCategorySelection(selectedItemId);
      syncCloudInBackground();
    } catch (unknownError) {
      categoryItems.value = previous;
      restoreCategorySelection(selectedItemId);
      error.value = String(unknownError);
      throw unknownError;
    } finally {
      isReorderingCategoryItems.value = false;
    }
  }

  async function updateClipContent(item: ClipViewItem, text: string) {
    const next = await ipasteApi.updateClipContent(item.id, item.collection, text);
    patchItem(item.collection, next);
    if (item.collection === "category") {
      syncCloudInBackground();
    }
    return next;
  }

  async function applySelected() {
    if (!selectedItem.value) return;
    error.value = null;
    try {
      await ipasteApi.applyClip(
        originalClipId(selectedItem.value),
        selectedItem.value.clipType,
        selectedItem.value.text,
      );
    } catch (unknownError) {
      error.value = String(unknownError);
    }
  }

  async function applyItem(item: ClipViewItem) {
    error.value = null;
    try {
      await ipasteApi.applyClip(originalClipId(item), item.clipType, item.text);
    } catch (unknownError) {
      error.value = String(unknownError);
    }
  }

  async function copyItem(item: ClipViewItem) {
    error.value = null;
    try {
      await ipasteApi.copyClip(item.clipType, item.text);
    } catch (unknownError) {
      error.value = String(unknownError);
    }
  }

  async function setAppendCopyEnabled(enabled: boolean) {
    try {
      isAppendCopyEnabled.value = await ipasteApi.setAppendCopyEnabled(enabled);
    } catch (unknownError) {
      error.value = String(unknownError);
      throw unknownError;
    }
  }

  async function toggleAppendCopy() {
    await setAppendCopyEnabled(!isAppendCopyEnabled.value);
  }

  async function hidePanel() {
    await ipasteApi.hidePanel();
  }

  async function showSettings() {
    await ipasteApi.showSettings();
  }

  async function updateRetentionDays(days: number, confirmedCount = 0) {
    const settings = await ipasteApi.updateSettings(days, confirmedCount);
    applySettings(settings);
  }

  async function updateAppendCopyTimeout(minutes: number) {
    const nextMinutes = cleanAppendCopyTimeoutMinutes(minutes);
    appendCopyTimeoutMinutes.value = nextMinutes;

    try {
      const settings = await ipasteApi.updateAppendCopyTimeout(nextMinutes);
      applySettings(settings);
    } catch (unknownError) {
      const message = String(unknownError);
      if (message.includes("update_append_copy_timeout") && message.includes("not found")) {
        return;
      }

      error.value = message;
      throw unknownError;
    }
  }

  async function updateShortcut(value: string) {
    const settings = await ipasteApi.updateShortcut(value);
    applySettings(settings);
  }

  async function updateAppCenterShortcut(value: string) {
    const settings = await ipasteApi.updateAppCenterShortcut(value);
    applySettings(settings);
  }

  async function updateAuthenticatorShortcut(value: string) {
    applySettings(await ipasteApi.updateAuthenticatorShortcut(value));
  }

  async function setAppShortcutEnabled(enabled: boolean) {
    if (!isTauri) return;
    applySettings(await ipasteApi.setAppShortcutEnabled(enabled));
  }

  async function updatePanelOpenBehavior(behavior: PanelOpenBehavior) {
    const settings = await ipasteApi.updatePanelOpenBehavior(behavior);
    applySettings(settings);
  }

  async function updatePanelLayout(layout: PanelLayout) {
    const nextLayout = cleanPanelLayout(layout);
    panelLayout.value = nextLayout;

    try {
      const settings = await ipasteApi.updatePanelLayout(nextLayout);
      applySettings(settings);
    } catch (unknownError) {
      const message = String(unknownError);
      if (message.includes("update_panel_layout") && message.includes("not found")) {
        return;
      }

      error.value = message;
      throw unknownError;
    }
  }

  async function updateOcrMode(mode: OcrMode) {
    const nextMode = cleanOcrMode(mode);

    try {
      const settings = await ipasteApi.updateOcrMode(nextMode);
      applySettings(settings);
    } catch (unknownError) {
      const message = String(unknownError);
      if (message.includes("update_ocr_mode") && message.includes("not found")) {
        return;
      }

      error.value = message;
      throw unknownError;
    }
  }

  async function updateLanguage(value: Language) {
    const nextLanguage = cleanLanguage(value);
    language.value = nextLanguage;
    setLanguage(nextLanguage);

    try {
      const settings = await ipasteApi.updateLanguage(nextLanguage);
      applySettings(settings);
    } catch (unknownError) {
      const message = String(unknownError);
      if (message.includes("update_language") && message.includes("not found")) {
        return;
      }

      error.value = message;
      throw unknownError;
    }
  }

  function sameCloudTarget(left: CloudSettings, right: CloudSettings) {
    return left.enabled === right.enabled && left.apiAddress === right.apiAddress && left.workspaceId === right.workspaceId;
  }

  function setCloudStatus(next: CloudSettings) {
    if (!next.enabled || !sameCloudTarget(next, cloud.value)) {
      clearBackgroundSyncTimer();
      lastCloudWake = 0;
    }
    cloud.value = next;
  }

  async function changeCloudSettings(change: () => Promise<AppSettings>) {
    const before = cloud.value;
    const settings = await change();
    // A resumed transfer may already have emitted a newer status before IPC returns.
    const current = cloud.value;
    const hasNewStatus = current !== before && sameCloudTarget(current, settings.cloud);
    applySettings(hasNewStatus ? { ...settings, cloud: current } : settings);
  }

  function saveCloudSettings(apiAddress: string, apiKey: string, workspaceId: string) {
    return changeCloudSettings(() => ipasteApi.updateCloudSettings(apiAddress, apiKey, workspaceId));
  }

  function setCloudSyncEnabled(enabled: boolean) {
    return changeCloudSettings(() => ipasteApi.setCloudSyncEnabled(enabled));
  }

  function disconnectCloudSync() {
    return changeCloudSettings(() => ipasteApi.disconnectCloudSync());
  }

  function testCloudSettings(apiAddress: string, apiKey: string) {
    return ipasteApi.testCloudSettings(apiAddress, apiKey);
  }

  async function syncCloudNow() {
    const before = cloud.value;
    if (!canSync.value || before.status === "syncing") return;
    clearBackgroundSyncTimer();
    const result = await ipasteApi.syncCloudNow();
    const current = cloud.value;
    const sameSync = current.status === "syncing" && sameCloudTarget(current, result);
    if (current === before || sameSync) setCloudStatus(result);
  }

  function wakeCloudSync() {
    if (!canSync.value) return;
    clearBackgroundSyncTimer();
    lastCloudWake = Date.now();
    // Sync errors arrive via cloud-status, never replace the clipboard panel with an error.
    void ipasteApi.syncCloudInBackground().catch(() => {});
  }

  function wakeCloudOnPanelOpen() {
    const lastSuccess = Date.parse(cloud.value.lastSyncedAt ?? "") || 0;
    if (Date.now() - Math.max(lastSuccess, lastCloudWake) >= 30_000) wakeCloudSync();
  }

  function syncCloudInBackground() {
    if (!canSync.value) return;
    clearBackgroundSyncTimer();
    backgroundSyncTimer = window.setTimeout(wakeCloudSync, 600);
  }

  async function refreshCloudStatus() {
    const before = cloud.value;
    try {
      const { cloud: current } = await ipasteApi.settings();
      if (cloud.value === before) setCloudStatus(current);
    } catch {
      console.warn("[iPaste] Could not refresh cloud status");
    }
  }

  async function refreshCloudCategories() {
    const requestId = ++categoryRequestId;
    const previousCategories = categories.value;
    const previousItems = categoryItems.value;
    try {
      const snapshot = await ipasteApi.getCloudCategories();
      if (requestId !== categoryRequestId) return;
      // Don't overwrite a local edit that finished while the snapshot was in flight.
      if (categories.value !== previousCategories || categoryItems.value !== previousItems) {
        void refreshCloudCategories();
        return;
      }
      const selection = selectedItem.value;
      categories.value = snapshot.categories;
      categoryItems.value = snapshot.categoryItems;
      if (selectedCategoryId.value === "history") return;
      if (!activeCategory.value) {
        selectedCategoryId.value = "history";
        selectedIndex.value = 0;
      } else {
        restoreSelection(selection);
      }
    } catch {
      console.warn("[iPaste] Could not refresh synced categories");
    }
  }

  function clearBackgroundSyncTimer() {
    if (backgroundSyncTimer === null) return;
    window.clearTimeout(backgroundSyncTimer);
    backgroundSyncTimer = null;
  }

  function applySettings(settings: {
    shortcut: string;
    appCenterShortcut: string;
    documentShortcut?: string;
    authenticatorShortcut?: string;
    retentionDays: number;
    appendCopyTimeoutMinutes?: number;
    panelOpenBehavior: PanelOpenBehavior;
    panelLayout?: PanelLayout;
    ocrMode?: OcrMode;
    language?: Language;
    cloud: CloudSettings;
  }) {
    shortcut.value = settings.shortcut;
    appCenterShortcut.value = settings.appCenterShortcut;
    if (settings.documentShortcut !== undefined) documentShortcut.value = settings.documentShortcut;
    if (settings.authenticatorShortcut !== undefined) authenticatorShortcut.value = settings.authenticatorShortcut;
    retentionDays.value = settings.retentionDays;
    appendCopyTimeoutMinutes.value = cleanAppendCopyTimeoutMinutes(settings.appendCopyTimeoutMinutes);
    panelOpenBehavior.value = settings.panelOpenBehavior;
    panelLayout.value = cleanPanelLayout(settings.panelLayout);
    ocrMode.value = cleanOcrMode(settings.ocrMode);
    language.value = cleanLanguage(settings.language);
    setLanguage(language.value);
    setCloudStatus(settings.cloud);
  }

  function cleanAppendCopyTimeoutMinutes(minutes: unknown) {
    const normalized = Number(minutes);
    return APPEND_COPY_TIMEOUT_OPTIONS.includes(normalized)
      ? normalized
      : DEFAULT_APPEND_COPY_TIMEOUT_MINUTES;
  }

  function cleanPanelLayout(layout: unknown): PanelLayout {
    return layout === "side" ? "side" : DEFAULT_PANEL_LAYOUT;
  }

  function cleanOcrMode(mode: unknown): OcrMode {
    return mode === "best" ? "best" : DEFAULT_OCR_MODE;
  }

  function selectCategory(id: string) {
    selectedCategoryId.value = id;
    selectedIndex.value = 0;
    if (id === "history") {
      void reloadClips();
    }
  }

  function clearSearch() {
    if (!search.value) return;

    search.value = "";
    selectedIndex.value = 0;
  }

  function activatePanelDefault() {
    if (panelOpenBehavior.value === "history" || !categories.value.some((category) => category.id === selectedCategoryId.value)) {
      selectCategory("history");
      return;
    }

    selectedIndex.value = 0;
  }

  function moveSelection(delta: number) {
    if (!visibleItems.value.length) return;
    const next = selectedIndex.value + delta;
    selectedIndex.value = Math.min(Math.max(next, 0), visibleItems.value.length - 1);
  }

  function setSelectedIndex(index: number) {
    selectedIndex.value = index;
  }

  function clampSelection() {
    if (!visibleItems.value.length) {
      selectedIndex.value = 0;
      return;
    }

    selectedIndex.value = Math.min(selectedIndex.value, visibleItems.value.length - 1);
  }

  function upsertClip(clip: ClipItem, totalCount?: number, wasInserted = false) {
    historyRevision += 1;
    const selection = selectedItem.value;
    const hadClip = clips.value.some((item) => item.id === clip.id);
    const hasSearch = Boolean(search.value.trim());
    const matchesCurrentSearch = matchesClipQuery(clip, search.value.trim().toLowerCase());

    if (!hasSearch || matchesCurrentSearch) {
      const ordered = [...clips.value].sort(compareClipOrder);
      const last = ordered[ordered.length - 1];
      // Do not append a normal capture after a partially loaded pinned group:
      // records in the next page may still precede it.
      if (hadClip || !hasMoreClips.value || (last && compareClipOrder(clip, last) < 0)) {
        clips.value = [clip, ...ordered.filter((item) => item.id !== clip.id)].sort(compareClipOrder);
      }
    }

    if (typeof totalCount === "number") {
      clipTotalCount.value = totalCount;
      if (!hasSearch) {
        visibleHistoryTotalCount.value = totalCount;
      } else if (wasInserted && matchesCurrentSearch) {
        visibleHistoryTotalCount.value += 1;
      }
    } else if (!hadClip && !hasMoreClips.value) {
      clipTotalCount.value += 1;
      visibleHistoryTotalCount.value += 1;
    }
    if (!hasSearch) {
      hasMoreClips.value = hasMoreClips.value || clips.value.length >= CLIP_PAGE_SIZE;
    }
    restoreSelection(selection);
  }

  function patchItem(collection: "history" | "category", item: ClipItem | CategoryItem) {
    const selection = selectedItem.value;
    if (collection === "history") {
      const clip = item as ClipItem;
      const hasClip = clips.value.some((entry) => entry.id === clip.id);
      if (hasClip) {
        clips.value = clips.value.map((entry) => (entry.id === clip.id ? clip : entry)).sort(compareClipOrder);
      } else if (matchesClipQuery(clip, search.value.trim().toLowerCase())) {
        clips.value = [clip, ...clips.value].sort(compareClipOrder);
      }
      restoreSelection(selection);
      return;
    }

    categoryItems.value = categoryItems.value.map((categoryItem) =>
      categoryItem.id === item.id ? (item as CategoryItem) : categoryItem,
    ).sort(compareCategoryItemOrder);
    restoreSelection(selection);
  }

  function originalClipId(item: ClipViewItem) {
    return item.collection === "history" ? item.id : item.clipSnapshotId;
  }

  function orderCategoriesByIds(items: Category[], ids: string[]) {
    const byId = new Map(items.map((item) => [item.id, item]));
    return ids
      .map((id, index) => {
        const item = byId.get(id);
        return item ? { ...item, sortOrder: index } : null;
      })
      .filter((item): item is Category => Boolean(item));
  }

  function compareSortOrder(left: Category, right: Category) {
    return left.sortOrder - right.sortOrder || left.createdAt.localeCompare(right.createdAt);
  }

  function restoreSelection(item: ClipViewItem | undefined) {
    if (item) {
      const index = visibleItems.value.findIndex((entry) => entry.collection === item.collection && entry.id === item.id);
      if (index >= 0) {
        selectedIndex.value = index;
        return;
      }
    }
    clampSelection();
  }

  function restoreCategorySelection(itemId: string | null) {
    if (!itemId) {
      clampSelection();
      return;
    }

    const index = visibleItems.value.findIndex((item) => item.collection === "category" && item.id === itemId);
    if (index >= 0) {
      selectedIndex.value = index;
      return;
    }

    clampSelection();
  }

  return {
    clips,
    categories,
    categoryItems,
    selectedCategoryId,
    selectedIndex,
    search,
    shortcut,
    appCenterShortcut,
    authenticatorShortcut,
    updateAuthenticatorShortcut,
    documentShortcut,
    async updateDocumentShortcut(binding: string) {
      documentShortcut.value = await ipasteApi.updateDocumentShortcut(binding);
    },
    isListening,
    isAppendCopyEnabled,
    isLoading,
    isLoadingMoreClips,
    isUpdatingPin,
    isReorderingCategoryItems,
    hasMoreClips,
    clipTotalCount,
    visibleHistoryTotalCount,
    error,
    retentionDays,
    appendCopyTimeoutMinutes,
    panelOpenBehavior,
    panelLayout,
    ocrMode,
    language,
    cloud,
    activeCategory,
    visibleItems,
    selectedItem,
    load,
    loadSettings,
    listenForSettings,
    listenForCloudStatus,
    reloadClips,
    revealClip,
    loadMoreClips,
    bindEvents,
    createCategory,
    createCategoryWithClip,
    renameCategory,
    updateCategoryColor,
    deleteCategory,
    addToCategory,
    reorderCategories,
    reorderCategoryItems,
    removeCategoryItem,
    deleteClip,
    renameClip,
    togglePinned,
    updateClipContent,
    applySelected,
    applyItem,
    copyItem,
    setAppendCopyEnabled,
    toggleAppendCopy,
    hidePanel,
    showSettings,
    updateRetentionDays,
    updateAppendCopyTimeout,
    updateShortcut,
    updateAppCenterShortcut,
    setAppShortcutEnabled,
    updatePanelOpenBehavior,
    updatePanelLayout,
    updateOcrMode,
    updateLanguage,
    saveCloudSettings,
    setCloudSyncEnabled,
    disconnectCloudSync,
    testCloudSettings,
    syncCloudNow,
    syncCloudInBackground,
    wakeCloudSync,
    wakeCloudOnPanelOpen,
    selectCategory,
    clearSearch,
    activatePanelDefault,
    moveSelection,
    setSelectedIndex,
    clampSelection,
  };
});
