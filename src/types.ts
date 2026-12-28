import type { Language } from "./i18n/catalogs";

export type { Language } from "./i18n/catalogs";

export type PrivacyKeyword = {
  mode: "contains" | "startsWith" | "endsWith";
  value: string;
  enabled: boolean;
};

export type PrivacyRules = {
  apiKeys: boolean;
  tokens: boolean;
  sensitive: boolean;
  credentials: boolean;
  privateKeys: boolean;
  randomPasswords: boolean;
  codes: boolean;
  custom: PrivacyKeyword[];
};

export type ClipType = "text" | "link" | "color" | "image" | "file" | "html";

// A file clip stores an immutable absolute path in `text`, never file contents.

export type FileReferencePreview = {
  size: number;
  thumbnailPath: string | null;
  dimensions: { width: number; height: number } | null;
};

export type ClipItem = {
  id: string;
  clipType: ClipType;
  contentHash: string;
  displayName?: string | null;
  previewText: string;
  text: string;
  sourceApp?: string | null;
  lastCapturedAt: string;
  favoriteCount: number;
  isPinned: boolean;
  pinOrder?: number | null;
};

export type Category = {
  id: string;
  name: string;
  color: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
};

export type CategoryItem = {
  id: string;
  categoryId: string;
  clipSnapshotId: string;
  clipType: ClipType;
  contentHash: string;
  displayName?: string | null;
  previewText: string;
  text: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
  syncState: "local" | "syncing" | "synced" | "conflict";
  isPinned: boolean;
  pinOrder?: number | null;
};

export type CategoryWithItem = {
  category: Category;
  item: CategoryItem;
};

export type PanelOpenBehavior = "history" | "last_selected";
export type PanelLayout = "top" | "side";
export type OcrMode = "fast" | "best";
export type MfaAlgorithm = "SHA1" | "SHA256" | "SHA512";

export type MfaAccount = {
  id: string;
  name: string;
  issuer?: string | null;
  description?: string | null;
  secret: string;
  algorithm: MfaAlgorithm;
  digits: number;
  period: number;
  sourceUri?: string | null;
  createdAt: string;
  updatedAt: string;
  lastUsedAt?: string | null;
};

export type MfaAccountInput = {
  name: string;
  issuer?: string | null;
  description?: string | null;
  secret: string;
  algorithm?: MfaAlgorithm;
  digits?: number;
  period?: number;
  sourceUri?: string | null;
};

export type AppSnapshot = {
  clips: ClipItem[];
  hasMoreClips: boolean;
  clipTotalCount: number;
  categories: Category[];
  categoryItems: CategoryItem[];
  shortcut: string;
  isListening: boolean;
  isAppendCopyEnabled: boolean;
  settings: AppSettings;
};

export type ClipPage = {
  clips: ClipItem[];
  hasMore: boolean;
  totalCount: number;
  allCount: number;
};

export type AppSettings = {
  // An empty string means the shortcut is not configured.
  shortcut: string;
  appCenterShortcut: string;
  documentShortcut?: string;
  authenticatorShortcut?: string;
  captureShortcut?: string;
  retentionDays: number;
  appendCopyTimeoutMinutes: number;
  showDockIcon?: boolean;
  panelOpenBehavior: PanelOpenBehavior;
  panelLayout: PanelLayout;
  ocrMode: OcrMode;
  language: Language;
  cloud: CloudSettings;
};

export type SettingsTarget = "ocr" | "shortcuts" | "document-shortcut";

export type AppInfo = {
  version: string;
};

export type StarPromptState = {
  status: "pending" | "snoozed" | "starred" | "retired";
  successfulPasteCount: number;
  snoozeCount: number;
  nextShowAt?: string | null;
  nextShowAfterPasteCount?: number | null;
  shouldShow: boolean;
};

export type OcrInstallStatus = {
  installed: boolean;
  needsRepair: boolean;
  hasResources: boolean;
  engineId: string;
  engineVersion?: string | null;
  mode: OcrMode;
  platform: string;
  manifestUrl: string;
  installDir: string;
  downloadedBytes: number;
  totalBytes: number;
  missingFiles: string[];
};

export type OcrInstallProgress = {
  mode: OcrMode;
  phase: "fetchingManifest" | "downloading" | "verifying" | "completed";
  fileName?: string | null;
  downloadedBytes: number;
  totalBytes: number;
  networkBytes: number;
};

export type ImageOcrResult = {
  text: string;
  engine: string;
  language: string;
  words: ImageOcrWord[];
};

export type ImageOcrWord = {
  text: string;
  left: number;
  top: number;
  width: number;
  height: number;
  confidence: number;
  blockIndex?: number;
  paragraphIndex?: number;
  lineIndex?: number;
  wordIndex?: number;
};

export type CloudSettings = {
  enabled: boolean;
  apiAddress: string;
  hasApiKey: boolean;
  workspaceId: string | null;
  lastSyncedAt: string | null;
  pendingCount: number;
  status: "disconnected" | "idle" | "syncing" | "error" | "retrying";
  error: string | null;
};

export type CloudTestResult = {
  workspaceId: string;
  localCount: number;
};

export type CloudCategories = Pick<AppSnapshot, "categories" | "categoryItems">;

export type CapturedEvent = {
  clip: ClipItem;
  clipTotalCount: number;
  wasInserted: boolean;
};

export type ListeningChangedEvent = {
  isListening: boolean;
};

export type AppendCopyChangedEvent = {
  isEnabled: boolean;
};

export type SettingsChangedEvent = {
  settings: AppSettings;
};

export type ClipViewItem =
  | (ClipItem & { collection: "history" })
  | (CategoryItem & { collection: "category" });

export type ClipViewerPayload = {
  label: string;
  originalClipId: string;
  item: ClipViewItem;
};

export type ClipUpdatedEvent = {
  collection: "history" | "category";
  item: ClipItem | CategoryItem;
  mergedFromId?: string;
};

export type StorageCleanupTarget = "cache" | "orphanImages" | "database" | "history" | "safeAll";

export interface StorageUsage {
  images: number;
  database: number;
  cache: number;
  ocr: number;
  orphanImages: number;
  databaseFree: number;
  history: { count: number; revision: string };
  expiring: Record<number, number>;
}
