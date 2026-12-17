import assert from "node:assert/strict";
import { test } from "node:test";
import { createPinia, setActivePinia } from "pinia";
import { effectScope, nextTick } from "vue";
import { useCloudSettings } from "../src/composables/useCloudSettings";
import { catalogs } from "../src/i18n/catalogs";
import { cloudErrorKey, disconnectedCloudSettings } from "../src/lib/cloudApi";
import { useIpasteStore } from "../src/stores/ipasteStore";
import type { CategoryItem, ClipItem, CloudSettings } from "../src/types";

const apiAddress = "https://sync.example.com/team";
const connected: CloudSettings = {
  ...disconnectedCloudSettings(), enabled: true, apiAddress, hasApiKey: true,
  workspaceId: "primary", status: "idle",
};
const settings = (cloud: CloudSettings) => ({
  cloud, shortcut: "", appCenterShortcut: "", retentionDays: 90, appendCopyTimeoutMinutes: 1,
  panelOpenBehavior: "last_selected", panelLayout: "side", language: "en", ocrMode: "fast",
});
const history: ClipItem = {
  id: "history-clip", clipType: "text", text: "match", contentHash: "a", previewText: "match",
  isPinned: false, favoriteCount: 0, lastCapturedAt: "2026-12-01T12:00:00Z",
};
const category = { id: "dev", name: "Dev", color: "#0D9488", sortOrder: 0, createdAt: "", updatedAt: "" };
const saved = (id: string, sortOrder = 0): CategoryItem => ({
  id, categoryId: "dev", clipSnapshotId: `remote-${id}`, clipType: "text", text: `match ${id}`,
  contentHash: id, previewText: id, isPinned: false, sortOrder, createdAt: "", updatedAt: "", syncState: "synced",
});

function fixture() {
  setActivePinia(createPinia());
  const store = useIpasteStore();
  const calls: [string, unknown][] = [];
  const handlers: Record<string, (args: any) => unknown> = {
    get_app_settings: () => settings(disconnectedCloudSettings()),
    get_cloud_categories: () => ({ categories: [], categoryItems: [] }),
  };
  window.__TAURI_INTERNALS__.invoke = async (command, args) => {
    calls.push([command, args]);
    return handlers[command](args);
  };
  const listeners = globalThis.__cloudListeners;
  listeners.clear();
  const emit = (name: string, payload?: unknown) => listeners.get(`ipaste://${name}`)({ payload });
  return { store, handlers, calls, emit, listeners };
}

test("first connection requires a current test and consent and never starts a second sync", async () => {
  const { store, handlers, calls, emit } = fixture();
  const stop = await store.listenForCloudStatus();
  store.cloud = { ...disconnectedCloudSettings(), enabled: true };
  const scope = effectScope();
  const form = scope.run(useCloudSettings)!;
  handlers.test_cloud_settings = () => ({ workspaceId: "primary", localCount: 0 });
  handlers.update_cloud_settings = () => {
    emit("cloud-status", { ...connected, status: "retrying", error: "TIMEOUT", pendingCount: 5 });
    return settings(connected);
  };
  form.apiAddress.value = ` ${apiAddress}/ `;
  await form.test();
  assert.equal(calls.length, 0);
  form.apiKey.value = "first";
  await form.test();
  assert.equal(form.tested.value?.workspaceId, "primary");
  await form.save();
  assert.equal(calls.length, 1);
  form.consent.value = true;
  form.apiKey.value = "changed";
  await form.save();
  assert.equal(form.tested.value, null);
  assert.equal(form.consent.value, false);
  await form.test();
  form.consent.value = true;
  await form.save();
  assert.deepEqual(calls, [
    ["test_cloud_settings", { apiAddress, apiKey: "first" }],
    ["test_cloud_settings", { apiAddress, apiKey: "changed" }],
    ["update_cloud_settings", { apiAddress, apiKey: "changed", workspaceId: "primary", confirmMerge: true }],
  ]);
  assert.equal(store.cloud.pendingCount, 5);
  assert.equal(form.error.value, "settings.cloud.error.network");
  assert.equal(form.apiKey.value, "");
  assert.ok(!("apiKey" in store.cloud));
  assert.equal(store.retentionDays, 90);
  stop?.();
  scope.stop();
});

test("blank keys are reusable only at the saved address; address and workspace changes each need consent", async () => {
  const { store, handlers, calls } = fixture();
  store.cloud = connected;
  const scope = effectScope();
  const form = scope.run(useCloudSettings)!;
  form.editing.value = true;
  let workspaceId = "primary";
  handlers.test_cloud_settings = () => ({ workspaceId, localCount: 9 });
  handlers.update_cloud_settings = () => { throw "WORKSPACE_MISMATCH"; };
  form.apiKey.value = "  ";
  await form.test();
  assert.equal(form.canSave.value, true);
  assert.deepEqual(calls[0], ["test_cloud_settings", { apiAddress, apiKey: "" }]);
  store.cloud = { ...connected, pendingCount: 5 };
  await nextTick();
  assert.equal(form.canSave.value, true);
  form.apiAddress.value = "https://sync.example.com/other";
  await form.test();
  assert.equal(calls.length, 1);
  form.apiKey.value = "other";
  await form.test();
  assert.equal(form.canSave.value, false);
  form.consent.value = true;
  form.apiAddress.value = apiAddress;
  workspaceId = "other";
  await form.test();
  assert.equal(form.canSave.value, false);
  form.consent.value = true;
  await form.save();
  assert.equal(form.error.value, "settings.cloud.error.workspace");
  assert.equal(form.canSave.value, false);
  assert.equal(store.cloud.workspaceId, "primary");
  scope.stop();
});

test("the switch defaults to off, needs confirmation to pause and only wakes a configured target", async () => {
  const { store, handlers, calls } = fixture();
  const scope = effectScope();
  const form = scope.run(useCloudSettings)!;
  handlers.set_cloud_sync_enabled = ({ enabled }) => settings({ ...store.cloud, enabled });
  assert.equal(store.cloud.enabled, false);
  assert.equal(form.showForm.value, false);
  form.apiAddress.value = apiAddress;
  form.apiKey.value = "unused";
  await form.test();
  store.wakeCloudSync();
  await store.syncCloudNow();
  assert.deepEqual(calls, []);
  await form.toggle();
  assert.equal(form.showForm.value, true);
  store.wakeCloudSync();
  await store.syncCloudNow();
  assert.deepEqual(calls, [["set_cloud_sync_enabled", { enabled: true }]]);
  store.cloud = connected;
  await nextTick();
  form.toggle();
  assert.equal(form.confirmation.value, "disable");
  assert.equal(store.cloud.enabled, true);
  form.confirmation.value = null;
  assert.equal(calls.length, 1);
  form.toggle();
  await form.confirm();
  assert.equal(store.cloud.enabled, false);
  assert.equal(store.cloud.hasApiKey, true);
  assert.equal(form.showForm.value, false);
  assert.equal(form.error.value, null);
  await form.toggle();
  assert.equal(store.cloud.enabled, true);
  assert.equal(form.showForm.value, false);
  assert.equal(store.cloud.apiAddress, apiAddress);
  assert.deepEqual(calls.slice(1), [
    ["set_cloud_sync_enabled", { enabled: false }],
    ["set_cloud_sync_enabled", { enabled: true }],
  ]);
  scope.stop();
});

test("disabled startup skips category re-reads, reconnect events and background scheduling", async () => {
  const { store, handlers, calls, emit } = fixture();
  handlers.get_app_settings = () => settings({ ...connected, enabled: false, status: "disconnected" });
  store.panelOpenBehavior = "last_selected";
  store.categories = [category];
  store.selectedCategoryId = category.id;
  const stop = await store.bindEvents();
  emit("panel-visibility-changed", { visible: true });
  store.wakeCloudSync();
  store.syncCloudInBackground();
  await store.syncCloudNow();
  assert.deepEqual(calls.map(([name]) => name), ["get_app_settings"]);
  stop?.();
});

test("a failed switch keeps the current state and displays an error", async () => {
  const { store, handlers } = fixture();
  const scope = effectScope();
  const form = scope.run(useCloudSettings)!;
  handlers.set_cloud_sync_enabled = () => { throw "DATABASE"; };
  await form.toggle();
  assert.equal(store.cloud.enabled, false);
  assert.equal(form.error.value, "settings.cloud.error.failed");
  scope.stop();
});

test("categories-changed preserves paged history and search, follows the selected id and drops stale reads", async () => {
  const { store, handlers, calls, emit, listeners } = fixture();
  const stop = await store.bindEvents();
  calls.length = 0;
  store.clips = [history];
  const clips = store.clips;
  store.clipTotalCount = 90;
  store.visibleHistoryTotalCount = 25;
  store.hasMoreClips = true;
  store.search = "match";
  store.categories = [category];
  store.categoryItems = [saved("a"), saved("b", 1)];
  store.selectedCategoryId = "dev";
  store.selectedIndex = 1;
  let finish!: (value: unknown) => void;
  handlers.get_cloud_categories = () => new Promise(resolve => { finish = resolve; });
  const old = emit("categories-changed");
  handlers.get_cloud_categories = () => ({ categories: [category], categoryItems: [saved("b"), saved("a", 1)] });
  await emit("categories-changed");
  finish({ categories: [], categoryItems: [] });
  await old;
  assert.equal(store.selectedCategoryId, "dev");
  assert.equal(store.selectedItem?.id, "b");
  assert.equal(store.selectedIndex, 0);
  handlers.get_cloud_categories = () => ({ categories: [], categoryItems: [] });
  await emit("categories-changed");
  assert.equal(store.selectedCategoryId, "history");
  assert.equal(store.clips, clips);
  assert.equal(store.search, "match");
  assert.equal(store.clipTotalCount, 90);
  assert.equal(store.visibleHistoryTotalCount, 25);
  assert.equal(store.hasMoreClips, true);
  assert.deepEqual(calls.map(([name]) => name), Array(3).fill("get_cloud_categories"));
  stop?.();
  assert.ok(!listeners.has("ipaste://categories-changed") && !listeners.has("ipaste://cloud-status"));
});

test("manual sync only updates status, panel wakes are throttled and pausing cancels scheduled work", async () => {
  const { store, handlers, calls, emit } = fixture();
  const stop = await store.bindEvents();
  calls.length = 0;
  store.panelOpenBehavior = "last_selected";
  store.categories = [category];
  store.selectedCategoryId = category.id;
  emit("cloud-status", connected);
  const now = Date.now();
  handlers.sync_cloud_now = () => ({ ...connected, lastSyncedAt: new Date(now).toISOString() });
  handlers.sync_cloud_in_background = () => {};
  handlers.set_cloud_sync_enabled = () => settings({ ...connected, enabled: false });
  await store.syncCloudNow();
  emit("panel-visibility-changed", { visible: true });
  assert.equal(calls.length, 1);
  emit("cloud-status", { ...connected, lastSyncedAt: new Date(now - 31_000).toISOString() });
  emit("panel-visibility-changed", { visible: false });
  emit("panel-visibility-changed", { visible: true });
  emit("panel-visibility-changed", { visible: true });
  store.wakeCloudSync();
  assert.deepEqual(calls.map(([name]) => name), ["sync_cloud_now", "sync_cloud_in_background", "sync_cloud_in_background"]);
  handlers.sync_cloud_now = () => { throw new Error("NETWORK"); };
  await assert.rejects(store.syncCloudNow(), /NETWORK/);
  assert.equal(store.error, null);
  handlers.create_category = () => ({ ...category, id: "local" });
  const originalClear = window.clearTimeout;
  let cancelled = false;
  window.clearTimeout = timer => { cancelled = true; originalClear(timer); };
  try {
    await store.createCategory("Local");
    await store.setCloudSyncEnabled(false);
    store.wakeCloudSync();
    assert.equal(cancelled, true);
    assert.equal(calls.at(-1)?.[0], "set_cloud_sync_enabled");
    assert.equal(store.cloud.enabled, false);
  } finally { window.clearTimeout = originalClear; stop?.(); }
});

test("copying a favorite passes its own id and source, including the old command fallback; history stays unchanged", async () => {
  const { store, calls, handlers } = fixture();
  handlers.add_clip_to_category = () => saved("copy");
  handlers.create_category_with_clip = () => ({ category, item: saved("new") });
  const remote = { ...saved("remote"), collection: "category" as const };
  const local = { ...history, collection: "history" as const };
  await store.addToCategory(remote, "dest");
  await store.createCategoryWithClip("Dev", remote);
  await store.addToCategory(local, "dest");
  await store.createCategoryWithClip("Other", local);
  assert.deepEqual(calls.slice(0, 4), [
    ["add_clip_to_category", { categoryId: "dest", clipId: "remote", sourceCollection: "category" }],
    ["create_category_with_clip", { color: "#0D9488", name: "Dev", clipId: "remote", sourceCollection: "category" }],
    ["add_clip_to_category", { categoryId: "dest", clipId: history.id }],
    ["create_category_with_clip", { color: "#2563EB", name: "Other", clipId: history.id }],
  ]);
  handlers.create_category_with_clip = () => { throw "Command create_category_with_clip not found"; };
  handlers.create_category = () => category;
  await store.createCategoryWithClip("Legacy", remote);
  assert.deepEqual(calls.at(-1), ["add_clip_to_category", { categoryId: "dev", clipId: "remote", sourceCollection: "category" }]);
});

test("all cloud labels and error groups are translated, with no raw rejection fallback", () => {
  const groups = {
    workspace: ["WORKSPACE_MISMATCH", "CONFIRM_MERGE"], address: ["INVALID_ADDRESS", "INSECURE_ADDRESS"],
    key: ["INVALID_KEY", "AUTH_FAILED", "UNAUTHORIZED"], credentials: ["CREDENTIALS", "KEYRING_UNAVAILABLE", "KEY_NOT_FOUND"],
    network: ["NETWORK", "TIMEOUT"], protocol: ["PROTOCOL", "INVALID_RESPONSE"],
    size: ["RESPONSE_TOO_LARGE", "PAYLOAD_TOO_LARGE"], busy: ["SERVER_ERROR", "RATE_LIMITED"], failed: ["private detail"],
  };
  for (const [group, codes] of Object.entries(groups)) {
    for (const code of codes) assert.equal(cloudErrorKey(code), `settings.cloud.error.${group}`);
  }
  const keys = Object.keys(catalogs.en.messages).filter(key => key.startsWith("settings.cloud."));
  for (const [locale, { messages }] of Object.entries(catalogs)) {
    for (const key of keys) assert.ok(messages[key]?.trim(), `${locale}/${key}`);
  }
});

test("startup catches up after subscribing without replaying history, and newer events win over both reads", async () => {
  const { store, handlers, listeners, calls, emit } = fixture();
  handlers.get_snapshot = () => ({
    clips: [history], clipTotalCount: 24, hasMoreClips: true, isListening: true, isAppendCopyEnabled: false,
    shortcut: "", categories: [], categoryItems: [], settings: settings(disconnectedCloudSettings()),
  });
  await store.load();
  const clips = store.clips;
  handlers.get_app_settings = () => {
    assert.ok(listeners.has("ipaste://cloud-status"));
    return settings(connected);
  };
  handlers.get_cloud_categories = () => {
    assert.ok(listeners.has("ipaste://categories-changed"));
    return { categories: [category], categoryItems: [saved("gap")] };
  };
  const stop = await store.bindEvents();
  assert.equal(store.categoryItems[0].id, "gap");
  assert.equal(store.cloud.workspaceId, "primary");
  assert.deepEqual(calls.map(([name]) => name), ["get_snapshot", "get_app_settings", "get_cloud_categories"]);
  stop?.();
  handlers.get_app_settings = () => {
    emit("cloud-status", { ...connected, status: "error", error: "NETWORK" });
    return settings(connected);
  };
  handlers.get_cloud_categories = async () => {
    handlers.get_cloud_categories = () => ({ categories: [category], categoryItems: [saved("fresh")] });
    await emit("categories-changed");
    return { categories: [], categoryItems: [] };
  };
  const cleanup = await store.bindEvents();
  assert.equal(store.cloud.error, "NETWORK");
  assert.equal(store.categoryItems[0].id, "fresh");
  assert.equal(store.clips, clips);
  assert.equal(store.clipTotalCount, 24);
  cleanup?.();
});
