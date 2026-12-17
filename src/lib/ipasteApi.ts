import { invoke } from "@tauri-apps/api/core";
import appPackage from "../../package.json";
import { localizeFileError } from "./fileError";
import { categoryOrderByIds, compareCategoryItemOrder, compareClipOrder } from "./clipOrder";
import { matchesClipQuery } from "./clipSearch";
import { shortcutDefaults } from "./shortcuts";
import type {
  AppInfo,
  AppSettings,
  AppSnapshot,
  Category,
  CategoryItem,
  CategoryWithItem,
  ClipItem,
  ClipPage,
  ClipViewerPayload,
  ClipViewItem,
  FileReferencePreview,
  ImageOcrResult,
  Language,
  MfaAccount,
  MfaAccountInput,
  OcrMode,
  OcrInstallStatus,
  SettingsTarget,
  StarPromptState,
  StorageCleanupTarget,
  StorageUsage,
} from "../types";

const isTauri = "__TAURI_INTERNALS__" in window;
const fallbackAppInfo: AppInfo = {
  version: appPackage.version,
};
const fallbackOcrInstallStatus: OcrInstallStatus = {
  installed: false,
  needsRepair: false,
  hasResources: false,
  engineId: "paddleocr-onnx",
  engineVersion: null,
  mode: "fast",
  platform: "windows-x64",
  manifestUrl: "https://www.modelscope.cn/models/RapidAI/RapidOCR",
  installDir: "",
  downloadedBytes: 0,
  totalBytes: 6_932_119,
  missingFiles: [],
};
const mockInstalledOcrModes = new Set<OcrMode>();
let mockStarPromptState: StarPromptState = {
  status: "pending",
  successfulPasteCount: 0,
  snoozeCount: 0,
  nextShowAt: null,
  nextShowAfterPasteCount: null,
  shouldShow: false,
};

const mockCategories: Category[] = [
  {
    id: "dev",
    name: "Dev Snippets",
    color: "#2563EB",
    sortOrder: 0,
    createdAt: new Date(Date.now() - 42_400_000).toISOString(),
    updatedAt: new Date(Date.now() - 42_400_000).toISOString(),
  },
];

const mockClips: ClipItem[] = [
  {
    id: "clip-image",
    clipType: "image",
    contentHash: "mock-image",
    displayName: null,
    previewText: "Image 240 x 160",
    text: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='240' height='160' viewBox='0 0 240 160'%3E%3Crect width='240' height='160' rx='18' fill='%23dbeafe'/%3E%3Ccircle cx='76' cy='70' r='28' fill='%230d9488'/%3E%3Cpath d='M40 126l48-42 34 30 28-24 50 36z' fill='%232563eb' opacity='.75'/%3E%3C/svg%3E",
    sourceApp: "Preview",
    lastCapturedAt: new Date(Date.now() - 60_000).toISOString(),
    favoriteCount: 0,
    isPinned: false,
  },
  {
    id: "clip-link",
    clipType: "link",
    contentHash: "mock-link",
    displayName: "Tauri clipboard docs",
    previewText: "https://tauri.app/plugin/clipboard/",
    text: "https://tauri.app/plugin/clipboard/",
    sourceApp: "Safari",
    lastCapturedAt: new Date(Date.now() - 120_000).toISOString(),
    favoriteCount: 1,
    isPinned: false,
  },
  {
    id: "clip-color",
    clipType: "color",
    contentHash: "mock-color",
    displayName: null,
    previewText: "#0D9488",
    text: "#0D9488",
    sourceApp: "Figma",
    lastCapturedAt: new Date(Date.now() - 500_000).toISOString(),
    favoriteCount: 0,
    isPinned: false,
  },
  {
    id: "clip-text",
    clipType: "text",
    contentHash: "mock-text",
    displayName: null,
    previewText: "Use Tauri commands for native clipboard capture, keeping Vue state focused on UI interactions.",
    text: "Use Tauri commands for native clipboard capture, keeping Vue state focused on UI interactions.",
    sourceApp: "Notes",
    lastCapturedAt: new Date(Date.now() - 1_100_000).toISOString(),
    favoriteCount: 2,
    isPinned: false,
  },
];

const mockCategoryItems: CategoryItem[] = [
  {
    id: "saved-text",
    categoryId: "dev",
    clipSnapshotId: "clip-text",
    clipType: "text",
    contentHash: "mock-text",
    displayName: "Tauri state note",
    previewText: "Use Tauri commands for native clipboard capture, keeping Vue state focused on UI interactions.",
    text: "Use Tauri commands for native clipboard capture, keeping Vue state focused on UI interactions.",
    sortOrder: 0,
    createdAt: new Date(Date.now() - 90_000).toISOString(),
    updatedAt: new Date(Date.now() - 90_000).toISOString(),
    syncState: "local",
    isPinned: false,
  },
];

const mockMfaAccounts: MfaAccount[] = [];

const mockSnapshot: AppSnapshot = {
  clips: mockClips,
  hasMoreClips: false,
  clipTotalCount: mockClips.length,
  categories: mockCategories,
  categoryItems: mockCategoryItems,
  shortcut: "CommandOrControl+Shift+V",
  isListening: true,
  isAppendCopyEnabled: false,
  settings: {
    shortcut: "CommandOrControl+Shift+V",
    appCenterShortcut: "CommandOrControl+Shift+A",
    authenticatorShortcut: shortcutDefaults.authenticator,
    retentionDays: 30,
    appendCopyTimeoutMinutes: 1,
    panelOpenBehavior: "history",
    panelLayout: "top",
    ocrMode: "fast",
    language: "en",
    cloud: {
      apiAddress: "",
      apiKey: "",
      enabled: false,
      lastConnectedAt: null,
    },
  },
};

async function call<T>(command: string, args?: Record<string, unknown>, fallback?: T) {
  if (isTauri) return invoke<T>(command, args);
  if (fallback !== undefined) return structuredClone(fallback);
  return undefined as T;
}

export const ipasteApi = {
  fileReferencePreview(path: string): Promise<FileReferencePreview | null> {
    return isTauri
      ? invoke<FileReferencePreview>("file_reference_preview", { path }).catch(localizeFileError)
      : Promise.resolve(null);
  },
  imageThumbnail(path: string): Promise<string> {
    return isTauri ? invoke<string>("image_thumbnail", { path }) : Promise.resolve(path);
  },
  settings() {
    return call<AppSettings>("get_app_settings", undefined, mockSnapshot.settings);
  },
  snapshot() {
    return call<AppSnapshot>("get_snapshot", undefined, {
      ...mockSnapshot,
      clips: [...mockClips].sort(compareClipOrder),
      categoryItems: [...mockCategoryItems].sort(compareCategoryItemOrder),
    });
  },
  listClips(offset = 0, limit = 20, search = "") {
    const query = search.trim().toLowerCase();
    const source = query ? mockClips.filter((item) => matchesClipQuery(item, query)) : mockClips;
    return call<ClipPage>("list_clips", { offset, limit, search }, {
      clips: [...source].sort(compareClipOrder).slice(offset, offset + limit),
      hasMore: offset + limit < source.length,
      totalCount: source.length,
      allCount: mockClips.length,
    });
  },
  listCategories() {
    return call<Category[]>("list_categories", undefined, mockCategories);
  },
  listCategoryItems() {
    return call<CategoryItem[]>("list_category_items", undefined, mockCategoryItems);
  },
  reorderCategories(categoryIds: string[]) {
    if (!isTauri) {
      const ordered = categoryIds
        .map((id, index) => {
          const category = mockCategories.find((item) => item.id === id);
          return category ? { ...category, sortOrder: index, updatedAt: new Date().toISOString() } : null;
        })
        .filter((item): item is Category => Boolean(item));
      mockCategories.splice(0, mockCategories.length, ...ordered);
      return Promise.resolve(structuredClone(mockCategories));
    }
    return invoke<Category[]>("reorder_categories", { categoryIds });
  },
  reorderCategoryItems(categoryId: string, itemIds: string[]) {
    if (!isTauri) {
      const timestamp = new Date().toISOString();
      const ordered = categoryOrderByIds(mockCategoryItems.filter((item) => item.categoryId === categoryId), itemIds);
      if (!ordered) return Promise.reject(new Error("Invalid category item order"));
      const otherItems = mockCategoryItems.filter((item) => item.categoryId !== categoryId);
      mockCategoryItems.splice(0, mockCategoryItems.length, ...otherItems,
        ...ordered.map((item) => ({ ...item, updatedAt: timestamp })));
      mockCategoryItems.sort(compareCategoryItemOrder);
      return Promise.resolve(structuredClone(mockCategoryItems));
    }
    return invoke<CategoryItem[]>("reorder_category_items", { categoryId, itemIds });
  },
  createCategory(name: string, color: string) {
    return call<Category>("create_category", { name, color }, {
      id: crypto.randomUUID(),
      name,
      color,
      sortOrder: mockCategories.length,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
    });
  },
  async createCategoryWithClip(name: string, color: string, clipId: string) {
    const clip = mockClips.find((item) => item.id === clipId) ?? mockClips[0];
    const category: Category = {
      id: crypto.randomUUID(),
      name,
      color,
      sortOrder: mockCategories.length,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
    };
    const fallback: CategoryWithItem = {
      category,
      item: {
        id: crypto.randomUUID(),
        categoryId: category.id,
        clipSnapshotId: clip.id,
        clipType: clip.clipType,
        contentHash: clip.contentHash,
        displayName: clip.displayName,
        previewText: clip.previewText,
        text: clip.text,
        sortOrder: 0,
        createdAt: new Date().toISOString(),
        updatedAt: new Date().toISOString(),
        syncState: "local",
        isPinned: false,
      },
    };

    if (!isTauri) return structuredClone(fallback);

    try {
      return await invoke<CategoryWithItem>("create_category_with_clip", { name, color, clipId });
    } catch (unknownError) {
      if (!isMissingCommandError(unknownError, "create_category_with_clip")) throw unknownError;

      const category = await invoke<Category>("create_category", { name, color });
      const item = await invoke<CategoryItem>("add_clip_to_category", { clipId, categoryId: category.id });
      return { category, item };
    }
  },
  updateCategory(id: string, name: string, color: string) {
    return call<Category>("update_category", { id, name, color }, {
      id,
      name,
      color,
      sortOrder: 0,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
    });
  },
  deleteCategory(id: string) {
    return call<void>("delete_category", { id });
  },
  addClipToCategory(clipId: string, categoryId: string) {
    const clip = mockClips.find((item) => item.id === clipId) ?? mockClips[0];
    return call<CategoryItem>("add_clip_to_category", { clipId, categoryId }, {
      id: crypto.randomUUID(),
      categoryId,
      clipSnapshotId: clip.id,
      clipType: clip.clipType,
      contentHash: clip.contentHash,
      displayName: clip.displayName,
      previewText: clip.previewText,
      text: clip.text,
      sortOrder: 0,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      syncState: "local",
      isPinned: false,
    });
  },
  removeCategoryItem(id: string) {
    return call<void>("remove_category_item", { id });
  },
  listMfaAccounts() {
    return call<MfaAccount[]>("list_mfa_accounts", undefined, mockMfaAccounts);
  },
  createMfaAccount(input: MfaAccountInput) {
    if (!isTauri) {
      const timestamp = new Date().toISOString();
      const account: MfaAccount = {
        id: crypto.randomUUID(),
        name: input.name.trim(),
        issuer: input.issuer?.trim() || null,
        description: input.description?.trim() || null,
        secret: input.secret.replace(/[\s=-]/g, "").toUpperCase(),
        algorithm: input.algorithm ?? "SHA1",
        digits: input.digits ?? 6,
        period: input.period ?? 30,
        sourceUri: input.sourceUri ?? null,
        createdAt: timestamp,
        updatedAt: timestamp,
        lastUsedAt: null,
      };
      mockMfaAccounts.unshift(account);
      return Promise.resolve(structuredClone(account));
    }
    return invoke<MfaAccount>("create_mfa_account", { input });
  },
  updateMfaAccount(id: string, input: MfaAccountInput) {
    if (!isTauri) {
      const index = mockMfaAccounts.findIndex((account) => account.id === id);
      if (index < 0) return Promise.reject(new Error("MFA account not found"));
      mockMfaAccounts[index] = {
        ...mockMfaAccounts[index],
        name: input.name.trim(),
        issuer: input.issuer?.trim() || null,
        description: input.description?.trim() || null,
        secret: input.secret.replace(/[\s=-]/g, "").toUpperCase(),
        algorithm: input.algorithm ?? "SHA1",
        digits: input.digits ?? 6,
        period: input.period ?? 30,
        sourceUri: input.sourceUri ?? null,
        updatedAt: new Date().toISOString(),
      };
      return Promise.resolve(structuredClone(mockMfaAccounts[index]));
    }
    return invoke<MfaAccount>("update_mfa_account", { id, input });
  },
  deleteMfaAccount(id: string) {
    if (!isTauri) {
      const index = mockMfaAccounts.findIndex((account) => account.id === id);
      if (index >= 0) mockMfaAccounts.splice(index, 1);
      return Promise.resolve();
    }
    return invoke<void>("delete_mfa_account", { id });
  },
  touchMfaAccount(id: string) {
    if (!isTauri) {
      const index = mockMfaAccounts.findIndex((account) => account.id === id);
      if (index < 0) return Promise.reject(new Error("MFA account not found"));
      mockMfaAccounts[index] = {
        ...mockMfaAccounts[index],
        lastUsedAt: new Date().toISOString(),
      };
      return Promise.resolve(structuredClone(mockMfaAccounts[index]));
    }
    return invoke<MfaAccount>("touch_mfa_account", { id });
  },
  deleteClip(id: string) {
    return call<void>("delete_clip", { id });
  },
  async setClipPinned(id: string, collection: "history" | "category", isPinned: boolean) {
    if (isTauri) return invoke<ClipItem | CategoryItem>("set_clip_pinned", { id, collection, isPinned });
    const source = collection === "history" ? mockClips : mockCategoryItems;
    const item = source.find((entry) => entry.id === id);
    if (!item) throw new Error("Clipboard item not found");
    if (item.isPinned === isPinned) return structuredClone(item);
    const peers = source.filter((entry) => !("categoryId" in item)
      || ("categoryId" in entry && entry.categoryId === item.categoryId));
    item.pinOrder = isPinned ? Math.max(0, ...peers.map((entry) => entry.pinOrder ?? 0)) + 1 : null;
    item.isPinned = isPinned;
    if ("categoryId" in item) {
      item.updatedAt = new Date().toISOString();
      item.syncState = "local";
    }
    return structuredClone(item);
  },
  renameClip(id: string, collection: "history" | "category", displayName: string | null) {
    const normalizedName = displayName?.trim() || null;
    const fallback =
      collection === "history"
        ? mockClips.find((item) => item.id === id)
        : mockCategoryItems.find((item) => item.id === id);
    return call<ClipItem | CategoryItem>(
      "rename_clip",
      { id, collection, displayName: normalizedName },
      fallback ? { ...fallback, displayName: normalizedName } : undefined,
    );
  },
  updateClipContent(id: string, collection: "history" | "category", text: string) {
    const fallback =
      collection === "history"
        ? mockClips.find((item) => item.id === id)
        : mockCategoryItems.find((item) => item.id === id);
    if (!isTauri && fallback?.clipType === "file") {
      return Promise.reject("FILE_READ_ONLY").catch(localizeFileError);
    }
    return call<ClipItem | CategoryItem>(
      "update_clip_content",
      { id, collection, text },
      fallback ? { ...fallback, text, previewText: previewText(text) } : undefined,
    ).catch(localizeFileError);
  },
  copyClip(clipType: string, text: string) {
    if (!isTauri && clipType === "file") {
      return Promise.reject("FILE_NATIVE_ONLY").catch(localizeFileError);
    }
    if (!isTauri && navigator.clipboard && clipType !== "image") {
      return navigator.clipboard.writeText(text);
    }
    return call<void>("copy_clip", { clipType, text }).catch(localizeFileError);
  },
  copyTextEphemeral(text: string) {
    if (!isTauri && navigator.clipboard) {
      return navigator.clipboard.writeText(text);
    }
    return call<void>("copy_text_ephemeral", { text });
  },
  setListening(enabled: boolean) {
    return call<boolean>("set_listening", { enabled }, enabled);
  },
  setAppendCopyEnabled(enabled: boolean) {
    return call<boolean>("set_append_copy_enabled", { enabled }, enabled);
  },
  async getStorageUsage(): Promise<StorageUsage> {
    if (isTauri) return invoke<StorageUsage>("get_storage_usage");
    const history = mockClips.filter(clip => !clip.isPinned);
    return {
      database: new Blob([JSON.stringify(mockSnapshot)]).size,
      images: 0, cache: 0, ocr: 0, orphanImages: 0, databaseFree: 0,
      history: { count: history.length, revision: history.map(item => item.id).join(",") },
      expiring: Object.fromEntries([7, 14, 30, 90].map(days => [days,
        history.filter(clip => Date.parse(clip.lastCapturedAt) < Date.now() - days * 86_400_000).length,
      ])),
    };
  },
  async cleanupStorage(target: StorageCleanupTarget, confirmed?: StorageUsage["history"]) {
    if (isTauri) return invoke<void>("cleanup_storage", { target, confirmed });
    if (target === "history") {
      mockClips.splice(0, mockClips.length, ...mockClips.filter(clip => clip.isPinned));
      mockSnapshot.clipTotalCount = mockClips.length;
    }
  },
  openStorageDirectory() {
    return call<void>("open_storage_directory");
  },
  updateSettings(retentionDays: number, confirmedCount: number) {
    if (!isTauri) {
      const cutoff = Date.now() - retentionDays * 86_400_000;
      mockClips.splice(0, mockClips.length, ...mockClips.filter(clip => clip.isPinned || Date.parse(clip.lastCapturedAt) >= cutoff));
      mockSnapshot.clipTotalCount = mockClips.length;
      mockSnapshot.settings.retentionDays = retentionDays;
    }
    return call<AppSettings>("update_settings", { retentionDays, confirmedCount }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  starPromptState() {
    return call<StarPromptState>("get_star_prompt_state", undefined, mockStarPromptState);
  },
  snoozeStarPrompt() {
    if (!isTauri) {
      const snoozeCount = mockStarPromptState.snoozeCount + 1;
      mockStarPromptState = {
        ...mockStarPromptState,
        status: snoozeCount >= 3 ? "retired" : "snoozed",
        snoozeCount,
        nextShowAt: snoozeCount >= 3 ? null : new Date(Date.now() + (snoozeCount === 1 ? 7 : 30) * 86_400_000).toISOString(),
        nextShowAfterPasteCount: snoozeCount >= 3
          ? null
          : mockStarPromptState.successfulPasteCount + (snoozeCount === 1 ? 30 : 100),
        shouldShow: false,
      };
    }
    return call<StarPromptState>("snooze_star_prompt", undefined, mockStarPromptState);
  },
  markStarPromptStarred() {
    if (!isTauri) {
      mockStarPromptState = {
        ...mockStarPromptState,
        status: "starred",
        nextShowAt: null,
        nextShowAfterPasteCount: null,
        shouldShow: false,
      };
    }
    return call<StarPromptState>("mark_star_prompt_starred", undefined, mockStarPromptState);
  },
  updateAppendCopyTimeout(minutes: number) {
    return call<AppSettings>("update_append_copy_timeout", { minutes }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: mockSnapshot.settings.retentionDays,
      appendCopyTimeoutMinutes: minutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  updateShortcut(shortcut: string) {
    return call<AppSettings>("update_shortcut", { shortcut }, {
      shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: mockSnapshot.settings.retentionDays,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  updateAppCenterShortcut(shortcut: string) {
    return call<AppSettings>("update_app_center_shortcut", { shortcut }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: shortcut,
      retentionDays: mockSnapshot.settings.retentionDays,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  updateDocumentShortcut(binding: string) {
    return call<string>("doc_shortcut", { binding }, binding);
  },
  updateAuthenticatorShortcut(shortcut: string) {
    if (!isTauri) mockSnapshot.settings.authenticatorShortcut = shortcut;
    return call<AppSettings>("update_authenticator_shortcut", { shortcut }, mockSnapshot.settings);
  },
  setAppShortcutEnabled(enabled: boolean) {
    return call<AppSettings>("set_app_shortcut_enabled", { enabled }, mockSnapshot.settings);
  },
  updatePanelOpenBehavior(behavior: AppSettings["panelOpenBehavior"]) {
    return call<AppSettings>("update_panel_open_behavior", { behavior }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: mockSnapshot.settings.retentionDays,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: behavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  updatePanelLayout(layout: AppSettings["panelLayout"]) {
    return call<AppSettings>("update_panel_layout", { layout }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: mockSnapshot.settings.retentionDays,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: layout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  updateOcrMode(mode: OcrMode) {
    return call<AppSettings>("update_ocr_mode", { mode }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: mockSnapshot.settings.retentionDays,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mode,
      language: mockSnapshot.settings.language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  updateLanguage(language: Language) {
    return call<AppSettings>("update_language", { language }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: mockSnapshot.settings.retentionDays,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language,
      cloud: mockSnapshot.settings.cloud,
    });
  },
  updateCloudSettings(apiAddress: string, apiKey: string) {
    return call<AppSettings>("update_cloud_settings", { apiAddress, apiKey }, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: 30,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: {
        apiAddress,
        apiKey,
        enabled: Boolean(apiAddress && apiKey),
        lastConnectedAt: new Date().toISOString(),
      },
    });
  },
  disableCloudSync() {
    return call<AppSettings>("disable_cloud_sync", undefined, {
      shortcut: mockSnapshot.settings.shortcut,
      appCenterShortcut: mockSnapshot.settings.appCenterShortcut,
      retentionDays: 30,
      appendCopyTimeoutMinutes: mockSnapshot.settings.appendCopyTimeoutMinutes,
      panelOpenBehavior: mockSnapshot.settings.panelOpenBehavior,
      panelLayout: mockSnapshot.settings.panelLayout,
      ocrMode: mockSnapshot.settings.ocrMode,
      language: mockSnapshot.settings.language,
      cloud: {
        apiAddress: "",
        apiKey: "",
        enabled: false,
        lastConnectedAt: null,
      },
    });
  },
  syncCloudNow() {
    return call<AppSnapshot>("sync_cloud_now", undefined, mockSnapshot);
  },
  syncCloudInBackground() {
    return call<void>("sync_cloud_in_background");
  },
  testCloudSettings(apiAddress: string, apiKey: string) {
    return call<boolean>("test_cloud_settings", { apiAddress, apiKey }, true);
  },
  appInfo() {
    return call<AppInfo>("get_app_info", undefined, fallbackAppInfo);
  },
  ocrInstallStatus(mode?: OcrMode) {
    const fallbackMode = mode ?? fallbackOcrInstallStatus.mode;
    const installed = mockInstalledOcrModes.has(fallbackMode);
    const totalBytes = fallbackMode === "best" ? 31_824_456 : 6_932_119;
    return call<OcrInstallStatus>("get_ocr_install_status", mode ? { mode } : undefined, {
      ...fallbackOcrInstallStatus,
      mode: fallbackMode,
      installed,
      hasResources: mockInstalledOcrModes.size > 0,
      downloadedBytes: installed ? totalBytes : 0,
      totalBytes,
    });
  },
  async installOcrAssets(mode: OcrMode, activate = true) {
    if (!isTauri) {
      mockInstalledOcrModes.add(mode);
      if (activate) mockSnapshot.settings.ocrMode = mode;
    }
    const totalBytes = mode === "best" ? 31_824_456 : 6_932_119;
    return call<OcrInstallStatus>("install_ocr_assets", { mode, activate }, {
      ...fallbackOcrInstallStatus,
      installed: true,
      hasResources: true,
      engineVersion: "PP-OCRv6",
      mode,
      downloadedBytes: totalBytes,
      totalBytes,
    });
  },
  removeOcrAssets() {
    if (!isTauri) mockInstalledOcrModes.clear();
    return call<OcrInstallStatus>("remove_ocr_assets", undefined, fallbackOcrInstallStatus);
  },
  recognizeImageText(imagePath: string) {
    return call<ImageOcrResult>("recognize_image_text", { imagePath }, {
      text: "iPaste image OCR test Select text from image 2026",
      engine: "mock",
      language: "zh-Hans+en",
      words: [],
    });
  },
  readClipImageDataUrl(imagePath: string) {
    return call<string>("read_clip_image_data_url", { imagePath }, imagePath);
  },
  showPanel() {
    return call<void>("show_panel");
  },
  showSettings(tab?: SettingsTarget) {
    return call<void>("show_settings", tab ? { tab } : undefined);
  },
  takeSettingsTarget() {
    return call<SettingsTarget | null>("take_settings_target", undefined, null);
  },
  hidePanel() {
    return call<void>("hide_panel");
  },
  hideSettings() {
    return call<void>("hide_settings");
  },
  openAccessibilitySettings() {
    return call<void>("open_accessibility_settings");
  },
  applyClip(id: string, clipType: string, text: string) {
    if (!isTauri && clipType === "file") {
      return Promise.reject("FILE_NATIVE_ONLY").catch(localizeFileError);
    }
    return call<void>("apply_clip", { id, clipType, text }).catch(localizeFileError);
  },
  applyTextEphemeral(text: string) {
    return call<void>("apply_text_ephemeral", { text });
  },
  closeClipViewer(label: string) {
    return call<void>("close_clip_viewer", { label });
  },
  openClipViewer(item: ClipViewItem, originalClipId: string) {
    const label = `clip-viewer-${Date.now()}-${crypto.randomUUID().slice(0, 8)}`;
    const payload: ClipViewerPayload = { label, originalClipId, item };
    localStorage.setItem(clipViewerStorageKey(label), JSON.stringify(payload));

    if (!isTauri) {
      window.open(
        `${window.location.origin}${window.location.pathname}?window=clip-viewer&label=${encodeURIComponent(label)}`,
        label,
        "width=840,height=620",
      );
      return Promise.resolve();
    }

    return invoke<void>("open_clip_viewer", {
      label,
      title: item.displayName?.trim() || item.previewText || "iPaste",
    });
  },
};

function isMissingCommandError(error: unknown, command: string) {
  const message = String(error).toLowerCase();
  return message.includes(command.toLowerCase()) && message.includes("command");
}

export function clipViewerStorageKey(label: string) {
  return `ipaste.clipViewer.${label}`;
}

function previewText(text: string) {
  return text.split(/\s+/).filter(Boolean).join(" ").slice(0, 180);
}
