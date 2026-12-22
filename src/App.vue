<script setup lang="ts">
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import {
  AlertCircle, CheckCircle2, ChevronLeft, ChevronRight, ClipboardCopy, CornerDownLeft, FolderInput,
  Inbox, Pencil, PenTool, PictureInPicture2, Plus, Share2, TextCursorInput, Trash2, X,
} from "lucide-vue-next";
import AppCenterView from "./components/AppCenterView.vue";
import CategoryRail from "./components/CategoryRail.vue";
import ClipCard from "./components/ClipCard.vue";
import ContentPinIcon from "./components/ContentPinIcon.vue";
import ClipViewerWindow from "./components/ClipViewerWindow.vue";
import QuickSearchPanel from "./components/QuickSearchPanel.vue";
import SettingsWindow from "./components/SettingsWindow.vue";
import StarPrompt from "./components/StarPrompt.vue";
import TopBar from "./components/TopBar.vue";
import UpdateDialog from "./components/UpdateDialog.vue";
import LanShareDialog from "./components/LanShareDialog.vue";
import { useUpdater } from "./composables/useUpdater";
import { usePanelViewport } from "./composables/usePanelViewport";
import { useElementWidth } from "./composables/useElementWidth";
import {
  refreshFileReferencePreviews,
  setFileReferencePreviewSurfaceVisible,
  useFileReferencePreview,
} from "./composables/useFileReferencePreview";
import { cleanLanguage, currentLanguage, setLanguage, t } from "./i18n";
import type { BuiltinAppId } from "./lib/appCenter";
import { clipImageSrc } from "./lib/clipMedia";
import { clipFileName, fileIconSrc } from "./lib/clipFile";
import { categoryDisplayName, clipMetricText, formatTime, typeLabel } from "./lib/format";
import { ipasteApi } from "./lib/ipasteApi";
import { desktopPlatform } from "./lib/platform";
import { clipColumnCount, CONTEXT_MENU_PADDING, placeContextMenu, selectionDelta, type SubmenuPlacement } from "./lib/panelLayout";
import { openGitHubRepository } from "./lib/starPrompt";
import { dismissTooltipWithin } from "./lib/tooltips";
import { useIpasteStore } from "./stores/ipasteStore";
import type { Category, ClipViewItem } from "./types";

const store = useIpasteStore();
const updater = useUpdater();
const shareItem = ref<ClipViewItem | null>(null);
const shareDialog = ref<InstanceType<typeof LanShareDialog> | null>(null);
const showShareEnded = ref(false);
let shareEndedTimer: ReturnType<typeof setTimeout> | undefined;
const windowSearchParams = new URLSearchParams(window.location.search);
const isSettingsWindow = windowSearchParams.get("window") === "settings";
const isClipViewerWindow = windowSearchParams.get("window") === "clip-viewer";
const isStarPromptPreview = import.meta.env.DEV && windowSearchParams.get("preview") === "star-prompt";
const starPromptPreviewLanguage = windowSearchParams.get("preview-language");
const { isMacOs, isWayland } = desktopPlatform();
const topBar = ref<InstanceType<typeof TopBar> | null>(null);
const quickSearch = ref<InstanceType<typeof QuickSearchPanel> | null>(null);
const isSearchOpen = ref(false);
const isPreservingCurrentApp = ref(false);
const showStarPrompt = ref(false);
const isStarPromptBusy = ref(false);
const showStarThanks = ref(false);
type MoveSubmenuView =
  | { placement: "left" | "right"; top: number }
  | { placement: "page" };
const contextMenu = shallowRef<{ item: ClipViewItem; index: number; x: number; y: number } | null>(null);
const contextMenuPosition = ref<{ x: number; y: number; submenu: SubmenuPlacement } | null>(null);
const contextMenuElement = ref<HTMLElement | null>(null);
const moveSubmenuTriggerElement = ref<HTMLButtonElement | null>(null);
const moveSubmenuElement = ref<HTMLElement | null>(null);
const contextMenuWidth = useElementWidth(contextMenuElement);
const moveSubmenuWidth = useElementWidth(moveSubmenuElement);
const moveSubmenuView = ref<MoveSubmenuView | null>(null);
const isMoveSubmenuPage = computed(() => moveSubmenuView.value?.placement === "page");
const editingCategoryId = ref<string | null>(null);
const categoryRailElement = ref<InstanceType<typeof CategoryRail> | null>(null);
const clipListElement = ref<HTMLElement | null>(null);
const hoveredPreviewItemKey = ref<string | null>(null);
const lockedPreviewItemKey = ref<string | null>(null);
const isQuickPreviewPinned = ref(false);
const isQuickPreviewKeyDown = ref(false);
const isQuickPreviewActive = ref(false);
const quickPreviewSelectedText = ref("");
const quickPreviewApplyLabel = computed(() => {
  if (isWayland) return t("viewer.copySelection");
  return t(quickPreviewItem.value?.clipType === "file" ? "file.pasteFile" : "common.paste");
});
const isAppCenterOpen = ref(false);
const appCenterElement = ref<InstanceType<typeof AppCenterView> | null>(null);
const pendingDeleteContextKey = ref<string | null>(null);
const editingClipKey = ref<string | null>(null);
const editingClipName = ref("");
const isClipListScrolling = ref(false);
const draggingItemKey = ref<string | null>(null);
const itemDropTargetKey = ref<string | null>(null);
const itemDropSide = ref<"before" | "after" | null>(null);
const itemDragOffset = ref({ x: 0, y: 0 });
const isTauri = "__TAURI_INTERNALS__" in window;
let itemDragState: {
  key: string;
  id: string;
  isPinned: boolean;
  startX: number;
  startY: number;
  width: number;
  height: number;
  hasMoved: boolean;
  targetKey: string | null;
  targetId: string | null;
  side: "before" | "after" | null;
} | null = null;
let stopCloudEvents: UnlistenFn | undefined;
let unlistenShortcutOpened: UnlistenFn | null = null;
let unlistenAppCenterShortcutOpened: UnlistenFn | null = null;
let unlistenAuthenticatorShortcutOpened: UnlistenFn | null = null;
let unlistenPanelVisibilityChanged: UnlistenFn | null = null;
let unlistenPanelKey: UnlistenFn | null = null;
let moveSubmenuCloseTimer: number | null = null;
let clipListScrollTimer: number | null = null;
let clipListResetFrame: number | null = null;
let selectionScrollFrame: number | null = null;
let quickPreviewOpenTimer: number | null = null;
let starPromptTimer: number | null = null;
let starThanksTimer: number | null = null;
let starPromptRequestId = 0;
let lastUpdateCheckAt = 0;
let suppressNextItemSelect = false;
let suppressQuickPreviewUntilModifierUp = false;
let isPanelVisible = true;

const categoryById = computed(() =>
  store.categories.reduce<Record<string, Category>>((categories, category) => {
    categories[category.id] = category;
    return categories;
  }, {}),
);

const categoriesByHash = computed(() =>
  store.categoryItems.reduce<Record<string, Category[]>>((groups, item) => {
    const category = categoryById.value[item.categoryId];
    if (!category) return groups;

    groups[item.contentHash] = [...(groups[item.contentHash] ?? []), category];
    return groups;
  }, {}),
);

const categoryItemCounts = computed(() =>
  store.categoryItems.reduce<Record<string, number>>((counts, item) => {
    counts[item.categoryId] = (counts[item.categoryId] ?? 0) + 1;
    return counts;
  }, {}),
);

const { width: panelWidth, flushSize } = usePanelViewport(!isSettingsWindow && !isClipViewerWindow, () => {
  closeFloatingLayers();
  scheduleSelectedClipScroll();
});
const isSideLayout = computed(() => store.panelLayout === "side");
const categoryRailWidth = useElementWidth(() => categoryRailElement.value?.$el);
const columnCount = computed(() => clipColumnCount(panelWidth.value, isSideLayout.value ? categoryRailWidth.value : 0));
const isSingleColumn = computed(() => columnCount.value === 1);
const canReorderVisibleItems = computed(() =>
  store.selectedCategoryId !== "history" && !store.search.trim()
    && !store.isUpdatingPin && !store.isReorderingCategoryItems && store.visibleItems.length > 1,
);
const quickPreviewItem = computed(() => {
  if (!isQuickPreviewActive.value || contextMenu.value || editingClipKey.value) return null;

  const itemKey = lockedPreviewItemKey.value ?? hoveredPreviewItemKey.value;
  if (!itemKey) return null;
  return store.visibleItems.find((item) => contextItemKey(item) === itemKey) ?? null;
});
const isQuickPreviewLocked = computed(() => isQuickPreviewPinned.value);
const quickPreviewTitle = computed(() => {
  const item = quickPreviewItem.value;
  if (!item) return "";
  return item.displayName?.trim() || (item.clipType === "file" ? clipFileName(item.text) : "");
});
const quickPreviewAriaLabel = computed(() => {
  const item = quickPreviewItem.value;
  if (!item) return "";
  return item.displayName?.trim() || (item.clipType === "file" ? clipFileName(item.text) : t("clip.clipboardTitle", { type: typeLabel(item.clipType) }));
});
const quickPreviewContent = computed(() => quickPreviewItem.value?.text || quickPreviewItem.value?.previewText || "");
const quickPreviewImageSrc = computed(() => quickPreviewItem.value ? clipImageSrc(quickPreviewItem.value) : "");
const quickPreviewTime = computed(() => {
  const item = quickPreviewItem.value;
  if (!item) return "";
  return item.collection === "history" ? item.lastCapturedAt : item.createdAt;
});
const quickPreviewFile = useFileReferencePreview(
  () => quickPreviewItem.value?.clipType === "file" ? quickPreviewItem.value.text : null,
  () => {
    const item = quickPreviewItem.value;
    if (!item) return "";
    return item.collection === "history" ? item.lastCapturedAt : item.updatedAt;
  },
);
const quickPreviewSize = computed(() => {
  const item = quickPreviewItem.value;
  if (!item) return "";
  return clipMetricText(item.clipType, item.text, item.previewText, quickPreviewFile.size.value);
});
const quickPreviewColorValue = computed(() => quickPreviewContent.value.trim());
const contextImage = computed(() => {
  const item = contextMenu.value?.item;
  return item?.collection === "history" && item.clipType === "image" ? item : null;
});
const isContextDeletePending = computed(() => {
  const item = contextMenu.value?.item;
  return item ? pendingDeleteContextKey.value === contextItemKey(item) : false;
});
const contextDeleteLabels = computed(() => {
  return contextMenu.value?.item.collection === "history"
    ? { action: t("common.delete"), confirm: t("common.confirmDelete") }
    : { action: t("context.removeFromCategory"), confirm: t("context.confirmRemove") };
});

function openSearch() {
  if (isAppCenterOpen.value || shareItem.value || updater.updateDialogOpen.value) return;
  if (isSearchOpen.value) {
    quickSearch.value?.focusInput(true);
    return;
  }
  closeFloatingLayers();
  cancelItemDrag();
  isSearchOpen.value = true;
}

function closeSearch(restoreFocus = true) {
  if (!isSearchOpen.value) return;
  isSearchOpen.value = false;
  if (restoreFocus) topBar.value?.focusSearchTrigger();
}

function toggleSearch() {
  if (isSearchOpen.value) closeSearch();
  else openSearch();
}

function handleTopBarPress(event: PointerEvent) {
  if (!topBar.value?.isSearchTrigger(event.target)) closeSearch(false);
}

function finishSearchReveal() {
  closeSearch(false);
  void nextTick(() => {
    const card = clipListElement.value?.querySelector<HTMLElement>(".clip-card-selected");
    if (card) card.focus({ preventScroll: true });
    else topBar.value?.focusSearchTrigger();
    scheduleSelectedClipScroll();
  });
}

function toggleAppCenter() {
  isAppCenterOpen.value = !isAppCenterOpen.value;
  closeFloatingLayers();
  scheduleClipListScrollReset();
  blurActiveElement();
}

function handlePanelShortcutOpened() {
  closeSearch(false);
  isAppCenterOpen.value = false;
  closeFloatingLayers();
  scheduleClipListScrollReset();
  refreshFileReferencePreviews();
}

function openAppCenterFromShortcut(appId: BuiltinAppId | null) {
  closeSearch(false);
  isAppCenterOpen.value = true;
  closeFloatingLayers();
  scheduleClipListScrollReset();
  blurActiveElement();
  void nextTick(() => appCenterElement.value?.selectApp(appId));
}

onMounted(async () => {
  if (isClipViewerWindow) return;
  if (isSettingsWindow) return;

  document.addEventListener("keydown", handleKeydown, true);
  document.addEventListener("keyup", handleKeyup, true);
  document.addEventListener("selectionchange", handleSelectionChange);
  window.addEventListener("blur", handleWindowBlur);
  document.addEventListener("visibilitychange", handleVisibilityChange);

  await store.load();
  if (isStarPromptPreview && starPromptPreviewLanguage) {
    setLanguage(cleanLanguage(starPromptPreviewLanguage), { persist: false });
  }
  stopCloudEvents = await store.bindEvents();
  window.addEventListener("online", store.wakeCloudSync);
  if (isTauri) {
    scheduleSilentUpdateCheck();
  }
  if (isTauri) {
    unlistenShortcutOpened = await listen("ipaste://shortcut-opened", handlePanelShortcutOpened);
    unlistenAppCenterShortcutOpened = await listen(
      "ipaste://app-center-shortcut-opened",
      () => openAppCenterFromShortcut(null),
    );
    unlistenAuthenticatorShortcutOpened = await listen(
      "ipaste://authenticator-shortcut-opened",
      () => openAppCenterFromShortcut("mfa-manager"),
    );
    unlistenPanelKey = await listen<{ key: PanelKey }>("ipaste://panel-key", (event) => {
      handlePanelKey(event.payload.key);
    });
    unlistenPanelVisibilityChanged = await listen<{ visible: boolean; preservesCurrentApp: boolean; nativePanel?: boolean }>(
      "ipaste://panel-visibility-changed",
      (event) => {
        applyPanelVisibility(event.payload);
      },
    );
  }
  if (!isTauri || (await getCurrentWindow().isVisible().catch(() => false))) {
    store.wakeCloudOnPanelOpen();
    scheduleStarPromptForPanelOpen();
  }
});

onUnmounted(() => {
  if (isClipViewerWindow) return;
  if (isSettingsWindow) return;

  clearShareEndedMessage();

  document.removeEventListener("keydown", handleKeydown, true);
  document.removeEventListener("keyup", handleKeyup, true);
  document.removeEventListener("selectionchange", handleSelectionChange);
  window.removeEventListener("blur", handleWindowBlur);
  window.removeEventListener("online", store.wakeCloudSync);
  stopCloudEvents?.();
  document.removeEventListener("visibilitychange", handleVisibilityChange);
  clearMoveSubmenuCloseTimer();
  clearClipListScrollTimer();
  clearClipListResetFrame();
  clearSelectionScrollFrame();
  clearQuickPreviewTimer();
  clearStarPromptTimer();
  clearStarThanksTimer();
  cleanupItemDrag();
  unlistenShortcutOpened?.();
  unlistenAppCenterShortcutOpened?.();
  unlistenAuthenticatorShortcutOpened?.();
  unlistenPanelKey?.();
  unlistenPanelVisibilityChanged?.();
  unlistenShortcutOpened = null;
  unlistenAppCenterShortcutOpened = null;
  unlistenPanelKey = null;
  unlistenPanelVisibilityChanged = null;
  document.body.classList.remove("ipaste-preserve-current-app");
});

watch([isAppCenterOpen, () => store.selectedCategoryId], ([open, id], [wasOpen, previous]) => {
  // If sync removed the active category, keep the query open on the history fallback.
  if (open === wasOpen && id === "history" && !categoryById.value[previous]) return;
  closeSearch(false);
});
watch(updater.updateDialogOpen, (open) => { if (open) closeSearch(false); });
watch([currentLanguage, contextMenuWidth, moveSubmenuWidth], async () => {
  const context = contextMenu.value;
  if (!context || !contextMenuPosition.value) return;
  positionContextMenu();
  await nextTick();
  if (contextMenu.value !== context || !moveSubmenuView.value || isMoveSubmenuPage.value) return;

  const view = measureMoveSubmenu();
  if (view && view.placement !== "page") {
    moveSubmenuView.value = view;
  } else if (moveSubmenuElement.value?.contains(document.activeElement)) {
    await returnToContextMenu();
  } else {
    closeMoveSubmenu();
  }
}, { flush: "post" });

watch(
  () => [store.selectedIndex, store.selectedCategoryId],
  () => scheduleSelectedClipScroll(),
  { flush: "post" },
);

watch(isPreservingCurrentApp, (preservesCurrentApp) => {
  document.body.classList.toggle("ipaste-preserve-current-app", preservesCurrentApp);
});

function applyPanelVisibility(
  payload: { visible: boolean; preservesCurrentApp: boolean; nativePanel?: boolean },
  activateDefault = false,
) {
  isPanelVisible = payload.visible;
  setFileReferencePreviewSurfaceVisible(payload.visible);
  closeSearch(false);
  closeFloatingLayers();
  const nativePanel = payload.visible && Boolean(payload.nativePanel);
  isPreservingCurrentApp.value = payload.visible && payload.preservesCurrentApp && !nativePanel;
  if (!payload.visible) {
    clearShareEndedMessage();
    void flushSize();
    clearStarPromptTimer();
    clearStarThanksTimer();
    showStarPrompt.value = false;
    showStarThanks.value = false;
    clearClipListResetFrame();
    clearSelectionScrollFrame();
    clearClipListScrollTimer();
    isClipListScrolling.value = false;
    isAppCenterOpen.value = false;
    blurActiveElement();
    return;
  }

  if (activateDefault) {
    store.activatePanelDefault();
  }
  scheduleClipListScrollReset();
  if (!nativePanel) {
    scheduleActiveElementBlur();
  }
  blurCategoryFocus();
  refreshFileReferencePreviews();
  scheduleSilentUpdateCheck();
  scheduleStarPromptForPanelOpen();
}

function scheduleStarPromptForPanelOpen() {
  clearStarPromptTimer();
  if (isStarPromptPreview) {
    showStarPrompt.value = true;
    return;
  }
  if (showStarPrompt.value || updater.updateDialogOpen.value) return;

  const requestId = ++starPromptRequestId;
  starPromptTimer = window.setTimeout(() => {
    starPromptTimer = null;
    void refreshStarPromptVisibility(requestId);
  }, 320);
}

async function refreshStarPromptVisibility(requestId: number) {
  if (updater.updateDialogOpen.value) return;

  try {
    const state = await ipasteApi.starPromptState();
    if (requestId !== starPromptRequestId || updater.updateDialogOpen.value) return;
    showStarPrompt.value = state.shouldShow;
  } catch {
    if (requestId === starPromptRequestId) {
      showStarPrompt.value = false;
    }
  }
}

function clearStarPromptTimer() {
  starPromptRequestId += 1;
  if (starPromptTimer === null) return;
  window.clearTimeout(starPromptTimer);
  starPromptTimer = null;
}

function clearStarThanksTimer() {
  if (starThanksTimer === null) return;
  window.clearTimeout(starThanksTimer);
  starThanksTimer = null;
}

function showStarThanksMessage() {
  clearStarThanksTimer();
  showStarThanks.value = true;
  starThanksTimer = window.setTimeout(() => {
    starThanksTimer = null;
    showStarThanks.value = false;
  }, 1800);
}

function hideStarSupport() {
  showStarPrompt.value = false;
}

async function openStarSupport() {
  if (isStarPromptBusy.value) return;
  isStarPromptBusy.value = true;
  try {
    await openGitHubRepository();
  } finally {
    isStarPromptBusy.value = false;
  }
}

async function confirmStarredSupport() {
  if (isStarPromptBusy.value) return;
  isStarPromptBusy.value = true;
  try {
    await ipasteApi.markStarPromptStarred();
    showStarPrompt.value = false;
    showStarThanksMessage();
  } finally {
    isStarPromptBusy.value = false;
  }
}

async function snoozeStarSupport() {
  if (isStarPromptBusy.value) return;
  isStarPromptBusy.value = true;
  try {
    await ipasteApi.snoozeStarPrompt();
    showStarPrompt.value = false;
  } finally {
    isStarPromptBusy.value = false;
  }
}

async function createCategory() {
  const category = await store.createCategory(t("category.newCategory"));
  editingCategoryId.value = category.id;
}

async function renameCategory(category: Category, name: string) {
  if (!name || name === category.name) return;
  await store.renameCategory(category, name);
}

async function updateCategoryColor(category: Category, color: string) {
  await store.updateCategoryColor(category, color);
}

async function editCategory(id: string) {
  editingCategoryId.value = id;
}

function finishEditingCategory() {
  editingCategoryId.value = null;
}

async function createCategoryForContextItem() {
  const item = contextMenu.value?.item;
  if (!item) return;

  closeFloatingLayers();
  const { category } = await store.createCategoryWithClip(t("category.newCategory"), item);
  editingCategoryId.value = category.id;
}

async function deleteCategory(id: string) {
  await store.deleteCategory(id);
}

async function reorderCategories(categoryIds: string[]) {
  await store.reorderCategories(categoryIds);
}

function itemCategoryTags(item: ClipViewItem) {
  if (item.collection === "history") return categoriesByHash.value[item.contentHash] ?? [];

  const categoryId = "categoryId" in item ? item.categoryId : store.selectedCategoryId;
  const category = categoryById.value[categoryId];
  return category ? [category] : [];
}

async function openClipContextMenu(payload: { item: ClipViewItem; index: number; x: number; y: number }) {
  closeMoveSubmenu();
  store.setSelectedIndex(payload.index);
  pendingDeleteContextKey.value = null;
  contextMenuPosition.value = null;
  contextMenu.value = payload;
  await nextTick();
  if (contextMenu.value !== payload) return;
  positionContextMenu();
  await nextTick();
  if (contextMenu.value === payload) contextMenuElement.value?.focus({ preventScroll: true });
}

function positionContextMenu() {
  const pointer = contextMenu.value;
  const menu = contextMenuElement.value;
  const submenu = moveSubmenuElement.value;
  if (!pointer || !menu || !submenu) return;

  const isPage = isMoveSubmenuPage.value;
  const anchor = isPage ? contextMenuPosition.value ?? pointer : pointer;
  const { width, height } = menu.getBoundingClientRect();
  const submenuWidth = isPage ? null : submenu.getBoundingClientRect().width;
  const padding = CONTEXT_MENU_PADDING;
  const maxY = Math.max(padding, window.innerHeight - height - padding);
  contextMenuPosition.value = {
    ...placeContextMenu(anchor.x, width, submenuWidth, window.innerWidth),
    y: clamp(anchor.y, padding, maxY),
  };
}

async function pasteContextItem() {
  const item = contextMenu.value?.item;
  closeFloatingLayers();
  if (!item) return;
  await store.applyItem(item);
}

async function copyContextItem() {
  const item = contextMenu.value?.item;
  closeFloatingLayers();
  if (!item) return;
  await store.copyItem(item);
}

function shareContextItem() {
  const item = contextMenu.value?.item;
  closeFloatingLayers();
  clearShareEndedMessage();
  if (item) shareItem.value = item;
}

function clearShareEndedMessage() {
  clearTimeout(shareEndedTimer);
  shareEndedTimer = undefined;
  showShareEnded.value = false;
}

function handleShareEnded() {
  shareItem.value = null;
  clearShareEndedMessage();
  if (!isPanelVisible) return;
  showShareEnded.value = true;
  shareEndedTimer = setTimeout(clearShareEndedMessage, 1800);
}

async function openContextImage(action: "edit" | "pin") {
  const item = contextImage.value;
  closeFloatingLayers();
  if (!item) return;
  store.error = null;
  try {
    const dataUrl = await ipasteApi.readClipImageDataUrl(item.text);
    if (action === "edit") await ipasteApi.editCaptureImage(dataUrl);
    else await ipasteApi.pinCaptureImage(dataUrl);
  } catch {
    store.error = t("apps.capture.imageFailed");
  }
}

async function copyContextFilePath() {
  const item = contextMenu.value?.item;
  closeFloatingLayers();
  if (item?.clipType !== "file") return;
  store.error = null;
  try {
    await ipasteApi.copyTextEphemeral(item.text);
  } catch (error) {
    store.error = String(error);
  }
}

async function pasteContextFilePath() {
  const item = contextMenu.value?.item;
  closeFloatingLayers();
  if (item?.clipType !== "file") return;
  store.error = null;
  try {
    await ipasteApi.applyTextEphemeral(item.text);
  } catch (error) {
    store.error = String(error);
  }
}

async function renameContextItem() {
  const item = contextMenu.value?.item;
  closeFloatingLayers();
  if (!item) return;

  await startEditingClipName(item);
}

async function addContextItemToCategory(categoryId: string) {
  const item = contextMenu.value?.item;
  if (!item) return;
  closeFloatingLayers();
  await store.addToCategory(item, categoryId);
}

async function toggleContextItemPinned() {
  const item = contextMenu.value?.item;
  if (!item || store.isUpdatingPin || store.isReorderingCategoryItems) return;
  closeFloatingLayers();
  cancelItemDrag();
  await store.togglePinned(item);
  scheduleSelectedClipScroll();
}

function startItemDrag(payload: { item: ClipViewItem; index: number; event: PointerEvent }) {
  if (!canReorderVisibleItems.value || payload.item.collection !== "category" || payload.event.button !== 0) {
    payload.event.preventDefault();
    return;
  }

  payload.event.preventDefault();
  const key = contextItemKey(payload.item);
  const dragSource = (payload.event.currentTarget ?? payload.event.target) as Element | null;
  const card = dragSource?.closest<HTMLElement>("[data-item-key]");
  const rect = card?.getBoundingClientRect();
  pendingDeleteContextKey.value = null;
  closeMoveSubmenu();
  itemDragState = {
    key,
    id: payload.item.id,
    isPinned: payload.item.isPinned,
    startX: payload.event.clientX,
    startY: payload.event.clientY,
    width: rect?.width ?? 0,
    height: rect?.height ?? 0,
    hasMoved: false,
    targetKey: null,
    targetId: null,
    side: null,
  };
  itemDragOffset.value = { x: 0, y: 0 };
  window.addEventListener("pointermove", handleItemPointerMove);
  window.addEventListener("pointerup", finishItemDrag);
  window.addEventListener("pointercancel", cancelItemDrag);
}

function handleItemPointerMove(event: PointerEvent) {
  const state = itemDragState;
  if (!state || !canReorderVisibleItems.value) return;

  event.preventDefault();
  if (Math.hypot(event.clientX - state.startX, event.clientY - state.startY) > 3) {
    if (!state.hasMoved) {
      draggingItemKey.value = state.key;
    }
    state.hasMoved = true;
  }
  if (!state.hasMoved) return;

  itemDragOffset.value = {
    x: event.clientX - state.startX,
    y: event.clientY - state.startY,
  };

  const target = itemTargetFromPoint(event.clientX, event.clientY);
  const targetItem = store.visibleItems.find((item) => item.id === target?.id);
  if (!target || target.key === state.key || targetItem?.isPinned !== state.isPinned) {
    state.targetKey = null;
    state.targetId = null;
    state.side = null;
    itemDropTargetKey.value = null;
    itemDropSide.value = null;
    return;
  }

  const side = event.clientY < target.rect.top + target.rect.height / 2 ? "before" : "after";
  state.targetKey = target.key;
  state.targetId = target.id;
  state.side = side;
  itemDropTargetKey.value = target.key;
  itemDropSide.value = side;
  scrollItemsNearPointer(event.clientY);
  showClipListScrollbar();
}

async function finishItemDrag(event?: PointerEvent) {
  event?.preventDefault();

  const state = itemDragState;
  if (state?.hasMoved) {
    suppressNextItemSelect = true;
    window.setTimeout(() => {
      suppressNextItemSelect = false;
    }, 0);
  }
  cleanupItemDrag();
  if (!state?.hasMoved || !state.targetKey || !state.targetId || !state.side || state.key === state.targetKey) return;
  const currentItems = store.visibleItems.filter((item) => item.collection === "category");
  const draggedItem = currentItems.find((item) => contextItemKey(item) === state.key);
  const targetItem = currentItems.find((item) => item.id === state.targetId);
  if (!draggedItem || !targetItem || draggedItem.isPinned !== targetItem.isPinned) return;

  const nextIds = currentItems
    .filter((item) => contextItemKey(item) !== state.key)
    .map((item) => item.id);
  const targetIndex = nextIds.indexOf(state.targetId);
  if (targetIndex < 0) return;

  nextIds.splice(state.side === "after" ? targetIndex + 1 : targetIndex, 0, draggedItem.id);
  const currentIds = currentItems.map((item) => item.id);
  if (nextIds.join("\n") === currentIds.join("\n")) return;

  await store.reorderCategoryItems(store.selectedCategoryId, nextIds);
}

function cancelItemDrag() {
  cleanupItemDrag();
}

function cleanupItemDrag() {
  window.removeEventListener("pointermove", handleItemPointerMove);
  window.removeEventListener("pointerup", finishItemDrag);
  window.removeEventListener("pointercancel", cancelItemDrag);
  itemDragState = null;
  draggingItemKey.value = null;
  itemDropTargetKey.value = null;
  itemDropSide.value = null;
  itemDragOffset.value = { x: 0, y: 0 };
}

function itemTargetFromPoint(clientX: number, clientY: number) {
  const element = document.elementFromPoint(clientX, clientY);
  const card = element instanceof Element ? element.closest<HTMLElement>("[data-item-key]") : null;
  if (!card || !clipListElement.value?.contains(card)) return null;

  const key = card.dataset.itemKey;
  const id = card.dataset.itemId;
  if (!key || !id) return null;
  return {
    key,
    id,
    rect: card.getBoundingClientRect(),
  };
}

function scrollItemsNearPointer(clientY: number) {
  const list = clipListElement.value;
  if (!list) return;

  const rect = list.getBoundingClientRect();
  const edge = 48;
  if (clientY < rect.top + edge) {
    list.scrollTop -= 14;
  } else if (clientY > rect.bottom - edge) {
    list.scrollTop += 14;
  }
}

function itemDragStyle(item: ClipViewItem) {
  if (draggingItemKey.value !== contextItemKey(item)) return undefined;
  const state = itemDragState;
  return {
    transform: `translate(${itemDragOffset.value.x}px, ${itemDragOffset.value.y}px)`,
    width: state?.width ? `${state.width}px` : undefined,
    height: state?.height ? `${state.height}px` : undefined,
  };
}

function selectClipCard(index: number) {
  if (suppressNextItemSelect) {
    suppressNextItemSelect = false;
    return;
  }

  store.setSelectedIndex(index);
}

function hoverPreviewItem(item: ClipViewItem) {
  if (isQuickPreviewActive.value) return;

  hoveredPreviewItemKey.value = contextItemKey(item);
  if (isQuickPreviewKeyDown.value && !suppressQuickPreviewUntilModifierUp) {
    scheduleQuickPreview();
  }
}

function clearHoveredPreviewItem(item: ClipViewItem) {
  if (isQuickPreviewKeyDown.value) return;

  if (hoveredPreviewItemKey.value === contextItemKey(item)) {
    hoveredPreviewItemKey.value = null;
  }
  stopQuickPreview();
}

function clearQuickPreviewHover() {
  if (isQuickPreviewActive.value) return;

  hoveredPreviewItemKey.value = null;
  stopQuickPreview();
}

function scheduleQuickPreview() {
  if (!hoveredPreviewItemKey.value || contextMenu.value || isEditableTarget(document.activeElement)) return;

  clearQuickPreviewTimer();
  const previewItemKey = hoveredPreviewItemKey.value;
  quickPreviewOpenTimer = window.setTimeout(() => {
    quickPreviewOpenTimer = null;
    if (isQuickPreviewKeyDown.value && hoveredPreviewItemKey.value && !suppressQuickPreviewUntilModifierUp) {
      lockedPreviewItemKey.value = previewItemKey;
      isQuickPreviewActive.value = true;
    }
  }, 140);
}

function stopQuickPreview(options: { force?: boolean } = {}) {
  clearQuickPreviewTimer();
  if (isQuickPreviewPinned.value && !options.force) return;

  lockedPreviewItemKey.value = null;
  isQuickPreviewPinned.value = false;
  isQuickPreviewActive.value = false;
}

function lockQuickPreview() {
  const item = quickPreviewItem.value;
  if (!item) return;
  lockedPreviewItemKey.value = contextItemKey(item);
  isQuickPreviewPinned.value = true;
  isQuickPreviewActive.value = true;
}

function closeQuickPreview() {
  lockedPreviewItemKey.value = null;
  isQuickPreviewPinned.value = false;
  isQuickPreviewKeyDown.value = false;
  suppressQuickPreviewUntilModifierUp = false;
  quickPreviewSelectedText.value = "";
  window.getSelection()?.removeAllRanges();
  stopQuickPreview({ force: true });
}

async function copyQuickPreviewItem() {
  const item = quickPreviewItem.value;
  if (!item) return;
  await store.copyItem(item);
  if (store.error) closeQuickPreview();
}

async function pasteQuickPreviewSelection() {
  const item = quickPreviewItem.value;
  if (item?.clipType === "file") {
    await store.applyItem(item);
    closeQuickPreview();
    return;
  }
  const selectedText = quickPreviewSelectedText.value.trim();
  if (!item || !selectedText) return;

  await ipasteApi.applyClip(originalClipId(item), item.clipType, selectedText);
  closeQuickPreview();
}

function handleSelectionChange() {
  if (!quickPreviewItem.value || quickPreviewItem.value.clipType === "file") {
    quickPreviewSelectedText.value = "";
    return;
  }

  const selection = window.getSelection();
  const text = selection?.toString() ?? "";
  const anchorNode = selection?.anchorNode;
  const focusNode = selection?.focusNode;
  const previewElement = clipListElement.value?.parentElement?.querySelector(".quick-preview-overlay");
  const selectionInPreview = Boolean(
    previewElement
      && anchorNode
      && focusNode
      && previewElement.contains(anchorNode)
      && previewElement.contains(focusNode),
  );

  quickPreviewSelectedText.value = selectionInPreview ? text : "";
}

function clearQuickPreviewTimer() {
  if (quickPreviewOpenTimer === null) return;
  window.clearTimeout(quickPreviewOpenTimer);
  quickPreviewOpenTimer = null;
}

async function deleteContextItem() {
  const item = contextMenu.value?.item;
  if (!item) return;

  const deleteKey = contextItemKey(item);
  if (pendingDeleteContextKey.value !== deleteKey) {
    pendingDeleteContextKey.value = deleteKey;
    return;
  }

  closeFloatingLayers();
  if (item.collection === "history") {
    await store.deleteClip(item.id);
    return;
  }

  await store.removeCategoryItem(item.id);
}

function contextItemKey(item: ClipViewItem) {
  return `${item.collection}-${item.id}`;
}

function originalClipId(item: ClipViewItem) {
  return item.collection === "history" ? item.id : item.clipSnapshotId;
}

async function startEditingClipName(item: ClipViewItem) {
  const index = store.visibleItems.findIndex((visibleItem) => contextItemKey(visibleItem) === contextItemKey(item));
  if (index >= 0) {
    store.setSelectedIndex(index);
  }

  editingClipKey.value = contextItemKey(item);
  editingClipName.value = item.displayName?.trim() || typeLabel(item.clipType);
  await focusEditingClipName();
}

function updateEditingClipName(value: string) {
  editingClipName.value = value;
}

async function commitEditingClipName(item: ClipViewItem) {
  if (editingClipKey.value !== contextItemKey(item)) return;

  const name = editingClipName.value.trim();
  editingClipKey.value = null;
  editingClipName.value = "";
  await store.renameClip(item, name || null);
}

function cancelEditingClipName() {
  editingClipKey.value = null;
  editingClipName.value = "";
}

async function openClipViewer(item: ClipViewItem) {
  await ipasteApi.openClipViewer(item, originalClipId(item));
}

function handleKeydown(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || event.keyCode === 229) return;
  if (event.target instanceof Element && event.target.closest("dialog[open]")) return;

  if (shareItem.value) {
    if (event.key === "Escape") {
      event.preventDefault();
      shareItem.value = null;
    }
    return;
  }

  if (updater.updateDialogOpen.value) {
    if (event.key === "Escape") {
      event.preventDefault();
      updater.dismissUpdateDialog();
    }
    return;
  }

  if (handleSearchKeydown(event)) return;
  if (event.repeat && (event.key === "Enter" || event.key === "Escape") && !isEditableTarget(event.target)) {
    event.preventDefault();
    return;
  }

  if (showStarPrompt.value && event.target instanceof HTMLElement && event.target.closest(".star-prompt")) {
    if (event.key === "Escape") {
      event.preventDefault();
      hideStarSupport();
    }
    return;
  }

  if (showStarPrompt.value && event.key === "Escape") {
    event.preventDefault();
    hideStarSupport();
    return;
  }

  if (showStarPrompt.value && event.key === "Tab") return;

  if (quickPreviewItem.value) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeQuickPreview();
    }
    if (event.key === "Enter" && quickPreviewSelectedText.value.trim()) {
      event.preventDefault();
      void pasteQuickPreviewSelection();
    }
    return;
  }

  if (isAppCenterOpen.value) {
    if (isEditableTarget(event.target)) return;
    if (event.key === "Escape") {
      if (document.querySelector(".mfa-context-menu, .mfa-editor-open")) return;
      event.preventDefault();
      if (!appCenterElement.value?.handleNativePanelKey("Escape")) isAppCenterOpen.value = false;
      return;
    }
    return;
  }

  if (isQuickPreviewModifierKey(event)) {
    isQuickPreviewKeyDown.value = true;
    suppressQuickPreviewUntilModifierUp = false;
    scheduleQuickPreview();
  } else if (hasQuickPreviewModifier(event)) {
    suppressQuickPreviewUntilModifierUp = true;
    stopQuickPreview();
  }

  if (handleCategoryShortcut(event)) return;

  if (event.key === "Tab") {
    event.preventDefault();
    return;
  }

  if (isEditableTarget(event.target)) return;
  if (event.key === "Enter" && topBar.value?.isSearchTrigger(event.target)) return;

  if (contextMenu.value) {
    if (handleContextMenuKey(event.key)) event.preventDefault();
    return;
  }

  if (handlePanelKey(event.key)) event.preventDefault();
}

function handleSearchKeydown(event: KeyboardEvent) {
  if (quickSearch.value?.isComposing()) return true;
  const isSearchShortcut = (event.metaKey || event.ctrlKey) && !event.altKey && !event.shiftKey
    && event.key.toLowerCase() === "f";
  if (isSearchShortcut && (isSearchOpen.value || !isEditableTarget(event.target))) {
    event.preventDefault();
    if (!event.repeat) {
      if (isAppCenterOpen.value) appCenterElement.value?.focusAppSearch();
      else openSearch();
    }
    return true;
  }
  if (!isSearchOpen.value) return false;

  if (event.key !== "Escape" && (event.altKey || event.shiftKey || event.ctrlKey || event.metaKey)) {
    return true;
  }
  if (event.key === "Enter" && event.target instanceof HTMLElement && event.target.closest("button")) {
    if (event.repeat) event.preventDefault();
    return true;
  }

  if (quickSearch.value?.handleKey(event.key, event.repeat)) event.preventDefault();
  return true;
}

function handleKeyup(event: KeyboardEvent) {
  if (!isQuickPreviewModifierKey(event)) return;

  isQuickPreviewKeyDown.value = false;
  suppressQuickPreviewUntilModifierUp = false;
  stopQuickPreview();
}

function isQuickPreviewModifierKey(event: KeyboardEvent) {
  return isMacOs ? event.key === "Meta" || event.key === "Command" : event.key === "Control";
}

function hasQuickPreviewModifier(event: KeyboardEvent) {
  return isMacOs ? event.metaKey : event.ctrlKey;
}

type PanelKey = "ArrowDown" | "ArrowUp" | "ArrowRight" | "ArrowLeft" | "Enter" | "Escape";

function handlePanelKey(key: string) {
  if (shareItem.value) {
    if (key === "Escape") shareItem.value = null;
    if (key === "Enter") shareDialog.value?.handleNativeEnter();
    return true;
  }
  if (updater.updateDialogOpen.value) {
    if (key === "Escape") updater.dismissUpdateDialog();
    return true;
  }
  if (isSearchOpen.value) {
    quickSearch.value?.handleKey(key);
    return true;
  }
  if (showStarPrompt.value && key === "Escape") {
    hideStarSupport();
    return true;
  }

  if (isAppCenterOpen.value) {
    if (appCenterElement.value?.handleNativePanelKey(key)) return true;
    if (key === "Escape") {
      isAppCenterOpen.value = false;
      return true;
    }
    return false;
  }

  if (contextMenu.value) {
    const active = document.activeElement;
    if (key === "Enter" && active instanceof HTMLButtonElement && contextMenuElement.value?.contains(active)) {
      active.click();
      return true;
    }
    return handleContextMenuKey(key);
  }

  const delta = selectionDelta(key, columnCount.value);
  if (delta !== null) {
    store.moveSelection(delta);
    return true;
  }

  if (key === "Enter") {
    void store.applySelected();
    return true;
  }

  if (key === "Escape") {
    void hidePanelFromUi();
    return true;
  }

  return false;
}

function handleCategoryShortcut(event: KeyboardEvent) {
  if (!(event.metaKey || event.ctrlKey) || event.altKey || !/^[1-9]$/.test(event.key)) {
    return false;
  }

  event.preventDefault();

  const categoryIds = ["history", ...store.categories.map((category) => category.id)];
  const targetCategoryId = categoryIds[Number(event.key) - 1];
  if (!targetCategoryId) return true;

  closeFloatingLayers();
  finishEditingCategory();
  if (targetCategoryId !== store.selectedCategoryId) {
    store.selectCategory(targetCategoryId);
  }
  return true;
}

function isEditableTarget(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false;
  return Boolean(target.closest("input, textarea, select, [contenteditable='true']"));
}

async function hidePanelFromUi() {
  closeSearch(false);
  blurActiveElement();
  await flushSize();
  await store.hidePanel();
}

function scheduleActiveElementBlur() {
  void nextTick(() => {
    window.requestAnimationFrame(() => { if (!isSearchOpen.value) blurActiveElement(); });
  });
}

function blurActiveElement() {
  const activeElement = document.activeElement;
  if (activeElement instanceof HTMLElement && activeElement !== document.body) {
    activeElement.blur();
  }
}

function blurCategoryFocus() {
  window.requestAnimationFrame(() => {
    const activeElement = document.activeElement;
    if (activeElement instanceof HTMLElement && activeElement.closest(".tag-strip")) {
      activeElement.blur();
    }
  });
}

function closeFloatingLayers() {
  contextMenu.value = null;
  contextMenuPosition.value = null;
  pendingDeleteContextKey.value = null;
  hoveredPreviewItemKey.value = null;
  isQuickPreviewKeyDown.value = false;
  suppressQuickPreviewUntilModifierUp = false;
  stopQuickPreview({ force: true });
  closeMoveSubmenu();
  categoryRailElement.value?.closeFloatingLayers();
}

function handleWindowBlur() {
  closeSearch(false);
  closeFloatingLayers();
}

function handleVisibilityChange() {
  if (document.hidden) {
    handleWindowBlur();
  } else {
    refreshFileReferencePreviews();
    scheduleSilentUpdateCheck();
  }
}

function scheduleSilentUpdateCheck() {
  if (!isTauri) return;

  const now = Date.now();
  if (now - lastUpdateCheckAt < 30 * 60 * 1000) return;
  lastUpdateCheckAt = now;
  void updater.checkForUpdate({ silent: true });
}

async function focusEditingClipName() {
  await nextTick();
  window.setTimeout(() => {
    const input = document.querySelector<HTMLInputElement>(".clip-title-input");
    input?.focus();
    input?.select();
  }, 40);
}

function handleContextMenuKey(key: string) {
  const active = document.activeElement;
  const submenu = moveSubmenuElement.value;
  const inSubmenu = isMoveSubmenuPage.value || submenu?.contains(active);
  if (key === "Escape" || (key === "ArrowLeft" && inSubmenu)) {
    if (inSubmenu) {
      void returnToContextMenu();
    } else {
      closeFloatingLayers();
    }
    return true;
  }
  if (key === "ArrowRight" && active === moveSubmenuTriggerElement.value) {
    void openMoveSubmenu("keyboard");
    return true;
  }
  if (key !== "ArrowDown" && key !== "ArrowUp" && key !== "Home" && key !== "End") return false;

  const menu = inSubmenu ? submenu : contextMenuElement.value;
  if (!menu) return false;
  const items = [...menu.querySelectorAll<HTMLButtonElement>('button[role="menuitem"]:not(:disabled)')]
    .filter((item) => item.closest('[role="menu"]') === menu);
  if (!items.length) return false;

  const index = items.findIndex((item) => item === active);
  let nextIndex = 0;
  if (key === "ArrowDown") nextIndex = (index + 1) % items.length;
  if (key === "ArrowUp") nextIndex = (Math.max(0, index) + items.length - 1) % items.length;
  if (key === "End") nextIndex = items.length - 1;
  items[nextIndex].focus();
  if (!inSubmenu && active === moveSubmenuTriggerElement.value) closeMoveSubmenu();
  return true;
}

async function openMoveSubmenu(source: "hover" | "click" | "keyboard") {
  clearMoveSubmenuCloseTimer();
  if (isMoveSubmenuPage.value) return;

  const view = measureMoveSubmenu();
  if (!view || (view.placement === "page" && source === "hover")) return;

  moveSubmenuView.value = view;
  if (view.placement === "page" || source === "keyboard") {
    await nextTick();
    if (moveSubmenuView.value?.placement !== view.placement) return;
    if (view.placement === "page") positionContextMenu();
    moveSubmenuElement.value?.querySelector<HTMLButtonElement>('button[role="menuitem"]')
      ?.focus({ preventScroll: view.placement === "page" });
  }
}

async function returnToContextMenu() {
  const context = contextMenu.value;
  const wasPage = isMoveSubmenuPage.value;
  closeMoveSubmenu();
  if (wasPage) {
    await nextTick();
    if (contextMenu.value !== context) return;
    positionContextMenu();
  }
  moveSubmenuTriggerElement.value?.focus({ preventScroll: true });
}

function scheduleCloseMoveSubmenu() {
  clearMoveSubmenuCloseTimer();
  if (!moveSubmenuView.value || isMoveSubmenuPage.value || moveSubmenuElement.value?.contains(document.activeElement)) return;
  moveSubmenuCloseTimer = window.setTimeout(() => {
    closeMoveSubmenu();
  }, 120);
}

function closeMoveSubmenu() {
  clearMoveSubmenuCloseTimer();
  const submenu = moveSubmenuElement.value;
  dismissTooltipWithin(submenu);
  if (submenu) submenu.scrollTop = 0;
  moveSubmenuView.value = null;
}

function clearMoveSubmenuCloseTimer() {
  if (moveSubmenuCloseTimer === null) return;
  window.clearTimeout(moveSubmenuCloseTimer);
  moveSubmenuCloseTimer = null;
}

function showClipListScrollbar() {
  clearClipListScrollTimer();
  isClipListScrolling.value = true;
  clipListScrollTimer = window.setTimeout(() => {
    isClipListScrolling.value = false;
    clipListScrollTimer = null;
  }, 780);
}

function handleClipListScroll() {
  if (!isPanelVisible) return;
  showClipListScrollbar();

  const list = clipListElement.value;
  if (!list || store.selectedCategoryId !== "history" || !store.hasMoreClips) return;

  const distanceToBottom = list.scrollHeight - list.scrollTop - list.clientHeight;
  if (distanceToBottom < 160) {
    void store.loadMoreClips();
  }
}

function clearClipListScrollTimer() {
  if (clipListScrollTimer === null) return;
  window.clearTimeout(clipListScrollTimer);
  clipListScrollTimer = null;
}

function scheduleClipListScrollReset() {
  clearClipListResetFrame();
  // WKWebView can suspend its scrolling layers while the native panel is hidden.
  // Reset after showing it, even when selectedIndex was already zero and no watcher ran.
  clipListResetFrame = window.requestAnimationFrame(() => {
    clipListResetFrame = null;
    clearClipListScrollTimer();
    isClipListScrolling.value = false;
    if (clipListElement.value) {
      clipListElement.value.scrollTop = 0;
    }
  });
}

function clearClipListResetFrame() {
  if (clipListResetFrame === null) return;
  window.cancelAnimationFrame(clipListResetFrame);
  clipListResetFrame = null;
}

function measureMoveSubmenu(): MoveSubmenuView | null {
  const position = contextMenuPosition.value;
  const menu = contextMenuElement.value;
  const trigger = moveSubmenuTriggerElement.value;
  const submenu = moveSubmenuElement.value;
  if (!position || !menu || !trigger || !submenu) return null;

  const placement = position.submenu;
  if (placement === "page") return { placement };
  const menuRect = menu.getBoundingClientRect();
  const submenuRect = submenu.getBoundingClientRect();
  const padding = CONTEXT_MENU_PADDING;
  const maxY = Math.max(padding, window.innerHeight - submenuRect.height - padding);
  const top = clamp(trigger.getBoundingClientRect().top, padding, maxY);
  return { placement, top: top - menuRect.top - menu.clientTop };
}

function clamp(value: number, min: number, max: number) {
  return Math.min(Math.max(value, min), max);
}

function scheduleSelectedClipScroll() {
  clearSelectionScrollFrame();
  if (!isPanelVisible) return;
  selectionScrollFrame = window.requestAnimationFrame(() => {
    selectionScrollFrame = null;
    scrollSelectedClipIntoView();
  });
}

function clearSelectionScrollFrame() {
  if (selectionScrollFrame === null) return;
  window.cancelAnimationFrame(selectionScrollFrame);
  selectionScrollFrame = null;
}

function scrollSelectedClipIntoView() {
  const list = clipListElement.value;
  const selectedCard = list?.querySelector<HTMLElement>(".clip-card-selected");
  if (!list || !selectedCard) return;

  const listRect = list.getBoundingClientRect();
  const cardRect = selectedCard.getBoundingClientRect();
  const edgePadding = 16;
  const visibleTop = listRect.top + edgePadding;
  const visibleBottom = listRect.bottom - edgePadding;

  if (cardRect.top < visibleTop) {
    list.scrollBy({ top: cardRect.top - visibleTop, behavior: "auto" });
    showClipListScrollbar();
    return;
  }

  if (cardRect.bottom > visibleBottom) {
    list.scrollBy({ top: cardRect.bottom - visibleBottom, behavior: "auto" });
    showClipListScrollbar();
  }
}
</script>

<template>
  <SettingsWindow v-if="isSettingsWindow" />
  <ClipViewerWindow v-else-if="isClipViewerWindow" />

  <main
    v-else
    class="app-shell"
    :class="{ 'app-shell-preserve-current-app': isPreservingCurrentApp }"
    @click="closeFloatingLayers"
  >
    <section class="flex min-w-0 flex-1 flex-col">
      <TopBar
        ref="topBar"
        :search-open="isSearchOpen"
        :settings-open="false"
        :app-center-open="isAppCenterOpen"
        :append-copy-enabled="store.isAppendCopyEnabled"
        :append-copy-timeout-minutes="store.appendCopyTimeoutMinutes"
        :has-update="updater.hasAvailableUpdate.value"
        :downloading-update="updater.updateStatus.value === 'downloading'"
        :update-progress="updater.updateProgressPercent.value"
        :update-label="updater.updateButtonText.value"
        @pointerdown.capture="handleTopBarPress"
        @toggle-search="toggleSearch"
        @toggle-settings="store.showSettings"
        @toggle-app-center="toggleAppCenter"
        @toggle-append-copy="store.toggleAppendCopy"
        @open-update="updater.openUpdateDialog"
        @close="hidePanelFromUi"
      />

      <LanShareDialog v-if="shareItem" ref="shareDialog" :item="shareItem" @dismiss="shareItem = null" @ended="handleShareEnded" />

      <Transition name="share-ended-toast">
        <div v-if="showShareEnded" class="share-ended-toast" role="status" aria-live="polite">
          <CheckCircle2 class="size-4" aria-hidden="true" />
          <span>{{ t("share.ended") }}</span>
        </div>
      </Transition>

      <UpdateDialog
        :open="updater.updateDialogOpen.value"
        :status="updater.updateStatus.value"
        :update="updater.availableUpdate.value"
        :error="updater.updateError.value"
        :error-phase="updater.updateErrorPhase.value"
        :downloaded-bytes="updater.updateDownloadedBytes.value"
        :total-bytes="updater.updateTotalBytes.value"
        @dismiss="updater.dismissUpdateDialog"
        @install="updater.installAvailableUpdate"
        @retry="updater.retryUpdate"
        @relaunch="updater.relaunchForUpdate"
      />

      <StarPrompt
        :open="showStarPrompt"
        :busy="isStarPromptBusy"
        @already-starred="confirmStarredSupport"
        @open-repository="openStarSupport"
        @snooze="snoozeStarSupport"
      />

      <Transition name="star-thanks-toast">
        <div v-if="showStarThanks" class="star-thanks-toast" role="status" aria-live="polite">
          <CheckCircle2 class="size-4" aria-hidden="true" />
          <span>{{ t("starPrompt.thanks") }}</span>
        </div>
      </Transition>

      <section
        class="main-content"
        :class="{ 'main-content-side': isSideLayout && !isAppCenterOpen, 'main-content-single-column': isSingleColumn }"
      >
        <QuickSearchPanel
          v-if="isSearchOpen && !isAppCenterOpen"
          ref="quickSearch"
          @dismiss="closeSearch()"
          @reveal="finishSearchReveal"
        />

        <CategoryRail
          v-if="!isAppCenterOpen"
          ref="categoryRailElement"
          :inert="isSearchOpen"
          :categories="store.categories"
          :selected-category-id="store.selectedCategoryId"
          :editing-category-id="editingCategoryId"
          :history-count="store.clipTotalCount"
          :category-counts="categoryItemCounts"
          :hide-counts="isSingleColumn"
          :orientation="isSideLayout ? 'vertical' : 'horizontal'"
          @select="store.selectCategory"
          @create="createCategory"
          @edit="editCategory"
          @rename="renameCategory"
          @recolor="updateCategoryColor"
          @finish-editing="finishEditingCategory"
          @delete="deleteCategory"
          @reorder="reorderCategories"
        />

        <AppCenterView v-if="isAppCenterOpen" ref="appCenterElement" />

        <section v-else class="clip-area" :inert="isSearchOpen">
          <div v-if="store.error" class="mx-4 mt-4 flex items-center gap-2 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700">
            <AlertCircle class="size-4" />
            <span class="min-w-0 flex-1 truncate">{{ store.error }}</span>
          </div>

          <div
            ref="clipListElement"
            class="clip-list-scroll subtle-scrollbar min-h-0 flex-1 overflow-y-auto p-4"
            :class="{
              'subtle-scrollbar-active': isClipListScrolling,
              'clip-list-scroll-previewing': quickPreviewItem,
            }"
            @scroll="handleClipListScroll"
            @pointerleave="clearQuickPreviewHover"
          >
            <div
              v-if="store.isLoading"
              class="clip-card-grid"
            >
              <div v-for="index in 9" :key="index" class="h-40 animate-pulse rounded-lg border border-slate-200 bg-white" />
            </div>

            <div
              v-else-if="store.visibleItems.length"
              class="clip-card-grid"
            >
              <ClipCard
                v-for="(item, index) in store.visibleItems"
                :key="`${item.collection}-${item.id}`"
                :item="item"
                :index="index"
                :data-item-key="contextItemKey(item)"
                :data-item-id="item.id"
                tabindex="-1"
                :selected="store.selectedIndex === index"
                :category-tags="itemCategoryTags(item)"
                :editing-name="editingClipKey === contextItemKey(item) ? editingClipName : null"
                :reorder-enabled="canReorderVisibleItems && item.collection === 'category'"
                :style="itemDragStyle(item)"
                :class="{
                  'clip-card-dragging': draggingItemKey === contextItemKey(item),
                  'clip-card-drop-before': itemDropTargetKey === contextItemKey(item) && itemDropSide === 'before',
                  'clip-card-drop-after': itemDropTargetKey === contextItemKey(item) && itemDropSide === 'after',
                }"
                @select="selectClipCard"
                @apply="store.applyItem"
                @expand="openClipViewer"
                @open-context-menu="openClipContextMenu"
                @update-editing-name="updateEditingClipName"
                @commit-rename="commitEditingClipName"
                @cancel-rename="cancelEditingClipName"
                @reorder-pointer-down="startItemDrag"
                @pointerenter="hoverPreviewItem(item)"
                @pointerleave="clearHoveredPreviewItem(item)"
              />
              <div
                v-if="store.selectedCategoryId === 'history' && store.isLoadingMoreClips"
                class="clip-grid-full h-24 animate-pulse rounded-lg border border-slate-200 bg-white"
              />
            </div>

            <div v-else class="flex h-full min-h-[360px] flex-col items-center justify-center rounded-lg border border-dashed border-slate-300 bg-white/70 text-center">
              <Inbox class="size-10 text-slate-300" />
              <h2 class="mt-3 text-base font-semibold text-slate-900">{{ t("empty.title") }}</h2>
              <p class="mt-1 max-w-sm text-sm text-slate-500">
                {{ t("empty.description") }}
              </p>
            </div>
          </div>

          <div
            v-if="quickPreviewItem"
            class="quick-preview-overlay"
            :class="{ 'quick-preview-overlay-locked': isQuickPreviewLocked }"
            role="dialog"
            :aria-label="quickPreviewAriaLabel"
            @pointerdown.stop="lockQuickPreview"
            @click.stop="lockQuickPreview"
            @contextmenu.stop
          >
            <div class="quick-preview-meta">
              <span class="quick-preview-type">{{ typeLabel(quickPreviewItem.clipType) }}</span>
              <span v-if="quickPreviewTitle" class="quick-preview-title">{{ quickPreviewTitle }}</span>
              <span class="quick-preview-spacer" />
              <span>{{ formatTime(quickPreviewTime) }}</span>
              <span v-if="quickPreviewSize">{{ quickPreviewSize }}</span>
              <button
                v-if="!isWayland || quickPreviewItem.clipType !== 'file'"
                type="button"
                class="quick-preview-action-button"
                :disabled="quickPreviewItem.clipType !== 'file' && !quickPreviewSelectedText.trim()"
                tabindex="-1"
                :aria-label="quickPreviewApplyLabel"
                :data-tooltip="quickPreviewApplyLabel"
                @pointerdown.stop
                @click.stop="pasteQuickPreviewSelection"
              >
                <CornerDownLeft class="size-3.5" />
                <span>{{ quickPreviewApplyLabel }}</span>
              </button>
              <button
                type="button"
                class="quick-preview-icon-button"
                tabindex="-1"
                :aria-label="t('common.copy')"
                :data-tooltip="t('common.copy')"
                @pointerdown.stop
                @click.stop="copyQuickPreviewItem"
              >
                <ClipboardCopy class="size-3.5" />
              </button>
              <button
                type="button"
                class="quick-preview-icon-button"
                tabindex="-1"
                :aria-label="t('common.close')"
                :data-tooltip="t('common.close')"
                @pointerdown.stop
                @click.stop="closeQuickPreview"
              >
                <X class="size-3.5" />
              </button>
            </div>

            <div v-if="quickPreviewItem.clipType === 'image'" class="quick-preview-image">
              <img :src="quickPreviewImageSrc" :alt="t('common.imagePreviewAlt')" />
            </div>

            <div v-else-if="quickPreviewItem.clipType === 'color'" class="quick-preview-color">
              <span class="quick-preview-color-swatch" :style="{ backgroundColor: quickPreviewColorValue }" />
              <code>{{ quickPreviewContent }}</code>
            </div>

            <div v-else-if="quickPreviewItem.clipType === 'file'" class="quick-preview-file">
              <img
                v-if="quickPreviewFile.thumbnailSrc.value"
                :src="quickPreviewFile.thumbnailSrc.value"
                class="quick-preview-file-thumbnail"
                :alt="quickPreviewTitle"
                draggable="false"
              />
              <img
                v-else
                :src="fileIconSrc(quickPreviewItem.text)"
                class="h-12 w-10 shrink-0 object-contain"
                alt=""
                aria-hidden="true"
                draggable="false"
              />
              <div class="min-w-0">
                <div class="select-text break-all text-sm text-slate-600" :aria-label="t('file.path')">{{ quickPreviewItem.text }}</div>
                <p v-if="quickPreviewFile.error.value" class="quick-preview-file-error" role="status">
                  {{ quickPreviewFile.error.value }}
                </p>
              </div>
            </div>

            <div v-else class="quick-preview-text">{{ quickPreviewContent }}</div>
          </div>
        </section>
      </section>
    </section>

    <div
      v-if="contextMenu"
      ref="contextMenuElement"
      class="clip-context-menu clipboard-context-menu"
      :class="{ invisible: !contextMenuPosition, 'clip-context-menu-page': isMoveSubmenuPage }"
      :style="{ left: `${contextMenuPosition?.x ?? 0}px`, top: `${contextMenuPosition?.y ?? 0}px` }"
      :role="isMoveSubmenuPage ? undefined : 'menu'"
      tabindex="-1"
      @click.stop
      @contextmenu.prevent.stop
      @mouseleave="pendingDeleteContextKey = null"
    >
      <template v-if="!isMoveSubmenuPage">
        <button v-if="!isWayland" type="button" class="context-menu-item context-menu-item-strong" tabindex="-1" role="menuitem" @click="pasteContextItem">
          <CornerDownLeft class="size-4" />
          <span>{{ t(contextMenu.item.clipType === 'file' ? "file.pasteFile" : "common.paste") }}</span>
        </button>
        <button type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="copyContextItem">
          <ClipboardCopy class="size-4" />
          <span>{{ t("common.copy") }}</span>
        </button>
        <button type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="shareContextItem">
          <Share2 class="size-4" />
          <span>{{ t("share.title") }}</span>
        </button>
        <template v-if="contextImage">
          <button type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="openContextImage('edit')">
            <PenTool class="size-4" />
            <span>{{ t("context.annotateImage") }}</span>
          </button>
          <button type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="openContextImage('pin')">
            <PictureInPicture2 class="size-4" />
            <span>{{ t("context.pinImage") }}</span>
          </button>
        </template>
        <button v-if="contextMenu.item.clipType === 'file'" type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="copyContextFilePath">
          <TextCursorInput class="size-4" />
          <span>{{ t("file.copyPath") }}</span>
        </button>
        <button v-if="!isWayland && contextMenu.item.clipType === 'file'" type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="pasteContextFilePath">
          <CornerDownLeft class="size-4" />
          <span>{{ t("file.pastePath") }}</span>
        </button>
        <div class="context-menu-separator" />
        <button
          type="button"
          class="context-menu-item"
          tabindex="-1"
          role="menuitem"
          :disabled="store.isUpdatingPin || store.isReorderingCategoryItems"
          @click="toggleContextItemPinned"
        >
          <ContentPinIcon :filled="contextMenu.item.isPinned" class="size-4" />
          <span>{{ t(contextMenu.item.isPinned ? "context.unpin" : "context.pin") }}</span>
        </button>
        <button type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="renameContextItem">
          <Pencil class="size-4" />
          <span>{{ t("common.rename") }}</span>
        </button>
        <div
          class="context-menu-branch"
          :class="{
            'context-menu-branch-open': moveSubmenuView,
            'context-menu-branch-left': moveSubmenuView?.placement === 'left',
          }"
          role="none"
          @mouseenter="openMoveSubmenu('hover')"
          @mouseleave="scheduleCloseMoveSubmenu"
        >
          <button
            ref="moveSubmenuTriggerElement"
            type="button"
            class="context-menu-item"
            tabindex="-1"
            role="menuitem"
            aria-haspopup="menu"
            :aria-expanded="moveSubmenuView !== null"
            @click.stop="openMoveSubmenu($event.detail === 0 ? 'keyboard' : 'click')"
          >
            <FolderInput class="size-4" />
            <span>{{ t("context.moveTo") }}</span>
            <ChevronRight class="ml-auto size-4 text-slate-400" />
          </button>
        </div>
        <div class="context-menu-separator" />
        <button
          type="button"
          class="context-menu-item context-menu-item-danger"
          :class="{ 'context-menu-item-confirm': isContextDeletePending }"
          tabindex="-1"
          role="menuitem"
          @click="deleteContextItem"
          @blur="pendingDeleteContextKey = null"
          @mouseleave="pendingDeleteContextKey = null"
        >
          <Trash2 class="size-4" />
          <span class="context-menu-delete-label">
            <span class="font-normal" :class="{ invisible: isContextDeletePending }">{{ contextDeleteLabels.action }}</span>
            <span class="font-[650]" :class="{ invisible: !isContextDeletePending }">{{ contextDeleteLabels.confirm }}</span>
          </span>
        </button>
      </template>

      <div
        ref="moveSubmenuElement"
        :class="[
          isMoveSubmenuPage ? 'clip-context-submenu-page' : 'clip-context-submenu',
          {
            'clip-context-submenu-left': moveSubmenuView?.placement === 'left',
            'clip-context-submenu-hidden': !moveSubmenuView,
          },
        ]"
        :style="moveSubmenuView && moveSubmenuView.placement !== 'page' ? { top: `${moveSubmenuView.top}px` } : undefined"
        role="menu"
        :aria-label="t('context.moveTo')"
        :aria-hidden="!moveSubmenuView ? true : undefined"
        @mouseenter="clearMoveSubmenuCloseTimer"
        @mouseleave="scheduleCloseMoveSubmenu"
      >
        <template v-if="isMoveSubmenuPage">
          <button type="button" class="context-menu-item shrink-0" tabindex="-1" role="menuitem" @click="returnToContextMenu">
            <ChevronLeft class="size-4" />
            <span>{{ t("common.back") }}</span>
          </button>
          <div class="context-menu-separator shrink-0" role="separator" />
        </template>
        <div class="clip-context-category-list" role="none">
          <button
            v-for="category in store.categories"
            :key="category.id"
            type="button"
            class="context-menu-item"
            tabindex="-1"
            role="menuitem"
            data-tooltip-overflow=".context-menu-category-name"
            @click="addContextItemToCategory(category.id)"
          >
            <span class="size-2 shrink-0 rounded-full" :style="{ backgroundColor: category.color }" />
            <span class="context-menu-category-name min-w-0 truncate">{{ categoryDisplayName(category.name) }}</span>
          </button>
          <div v-if="store.categories.length" class="context-menu-separator" role="separator" />
          <button type="button" class="context-menu-item" tabindex="-1" role="menuitem" @click="createCategoryForContextItem">
            <Plus class="size-4" />
            <span>{{ t("context.createCategory") }}</span>
          </button>
        </div>
      </div>
    </div>
  </main>
</template>
