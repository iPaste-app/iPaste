import assert from "node:assert/strict";
import { test } from "node:test";
import { computed, createRenderer, markRaw, nextTick, reactive, ref } from "vue";
import { disconnectedCloudSettings } from "../src/lib/cloudApi";
import SettingsWindow from "../src/components/SettingsWindow.vue";
import DocumentLibrary from "../src/documents/DocumentLibrary.vue";
import ShortcutBindingDialog from "../src/components/ShortcutBindingDialog.vue";
import OcrSetupGuide from "../src/components/OcrSetupGuide.vue";
import { getOcrErrorMessage, getOcrModelIssue } from "../src/lib/ocrError";

const state = globalThis.__settingsTest;
function deferred<T = void>() {
  let resolve!: (value: T | PromiseLike<T>) => void;
  let reject!: (reason: Error) => void;
  const promise = new Promise<T>((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}

const flush = () => new Promise<void>(resolve => setImmediate(resolve));

function node(tag = "", text = "") {
  return markRaw({
    tag, tagName: tag.toUpperCase(), text, props: {}, children: [], parent: null,
    style: {}, value: "", addEventListener() {}, removeEventListener() {},
    closest(selector) {
      for (let el = this; el; el = el.parent) {
        if (selector.startsWith(".") ? hasClass(el, selector.slice(1)) : el.tag === selector) return el;
      }
      return null;
    },
    getBoundingClientRect() {
      return hasClass(this, "settings-content") ? { top: 64, bottom: 520 } : { top: 450, bottom: 486 };
    },
    setAttribute(key, value) { this.props[key] = value; },
    removeAttribute(key) { delete this.props[key]; },
    getRootNode() { return globalThis.document; },
    focus() { globalThis.document.activeElement = this; },
    blur() { if (globalThis.document.activeElement === this) globalThis.document.activeElement = null; },
    showModal() { this.open = true; },
    close() { if (this.open) { this.open = false; this.props.onClose?.(); } },
  });
}
const renderer = createRenderer({
  createElement: (tag) => node(tag), createText: (text) => node("#text", text),
  createComment: () => node("#comment"),
  setText: (el, text) => { el.text = text; },
  setElementText: (el, text) => { el.text = text; el.children = []; },
  patchProp: (el, key, _, value) => { el.props[key] = value; },
  insert(el, parent, anchor) {
    if (el.parent) el.parent.children.splice(el.parent.children.indexOf(el), 1);
    el.parent = parent;
    const index = anchor ? parent.children.indexOf(anchor) : -1;
    if (index < 0) parent.children.push(el);
    else parent.children.splice(index, 0, el);
  },
  remove(el) {
    if (el.parent) el.parent.children.splice(el.parent.children.indexOf(el), 1);
    el.parent = null;
  },
  parentNode: (el) => el.parent,
  nextSibling: (el) => el.parent?.children[el.parent.children.indexOf(el) + 1] ?? null,
});

function all(root, predicate) {
  return [...(predicate(root) ? [root] : []), ...root.children.flatMap(child => all(child, predicate))];
}
function text(el) {
  if (el.props["aria-hidden"] === true || el.props["aria-hidden"] === "true") return "";
  return el.text + el.children.map(text).join("");
}
function hasClass(el, name) { return String(el.props.class ?? "").split(" ").includes(name); }
function button(root, label) {
  const result = all(root, el => el.tag === "button" && (text(el).trim() === label || el.props["aria-label"] === label))[0];
  assert.ok(result, `button ${label} exists`);
  return result;
}

function ocrFixture() {
  const statuses = ref({
    fast: { installed: true, needsRepair: false, downloadedBytes: 6_932_119, hasResources: true },
    best: { installed: true, needsRepair: false, downloadedBytes: 31_824_456, hasResources: true },
  });
  const operation = ref(null), loading = ref(false), removing = ref(false);
  const installed = mode => statuses.value[mode].installed;
  state.ocrCalls = [];
  state.openedPaths = [];
  state.openedUrls = [];
  return {
    statuses, operation, loading, removing,
    busy: computed(() => loading.value || removing.value || operation.value !== null),
    hasModels: computed(() => Object.values(statuses.value).some(status => status.hasResources)),
    installDir: ref("C:\\Users\\Test\\AppData\\Roaming\\com.ipaste.desktop\\ocr\\models"),
    progress: ref(null), failure: ref(null), error: ref(null), notice: ref(null),
    percent: ref(0), bytesPerSecond: ref(0), installed,
    inUse: mode => installed(mode) && state.store.ocrMode === mode,
    needsRepair: mode => statuses.value[mode].needsRepair,
    async load() { state.ocrCalls.push(["load"]); },
    async choose(mode) { state.ocrCalls.push(["choose", mode]); state.store.ocrMode = mode; },
    async removeAll() { state.ocrCalls.push(["removeAll"]); },
  };
}

test("application center shortcut records and saves independently, restoring native shortcuts", async () => {
  const f = fixture();
  try {
    f.preferences.resolve();
    await flush();
    await f.select("shortcuts");
    const section = all(f.root, el => el.tag === "section" && hasClass(el, "settings-shortcuts-item") && text(el).includes("settings.shortcuts.appCenter.title"))[0];
    await all(section, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
    assert.deepEqual(state.shortcutToggles, [false]);
    state.keyListeners.get("keydown")({
      key: "m", code: "KeyM", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false,
      preventDefault() {}, stopPropagation() {}, stopImmediatePropagation() {},
    });
    await flush();
    assert.deepEqual(state.shortcutToggles, [false, true]);
    assert.equal(state.keyListeners.has("keydown"), false);
    await button(section, "common.save").props.onClick();
    await nextTick();
    assert.deepEqual(state.shortcutWrites, [["appCenter", "Control+Shift+M"]]);
    assert.equal(state.store.shortcut, "CommandOrControl+Shift+V");
    assert.ok(text(section).includes("settings.shortcuts.saved"));
  } finally { f.preferences.resolve(); f.app.unmount(); }
});

test("the document library edits the quick note shortcut in its own dialog and preserves the other bindings", async () => {
  const f = fixture({ library: true });
  try {
    state.store.documentShortcut = "Control+Alt+J";
    button(f.root, "Quick note shortcut").props.onClick();
    f.preferences.resolve();
    await flush();
    const dialog = all(f.root, el => el.tag === "dialog")[0];
    assert.equal(dialog.open, true);
    const section = all(dialog, el => hasClass(el, "settings-shortcuts-item"))[0];
    const capture = all(section, el => hasClass(el, "shortcut-capture-button"))[0];
    assert.equal(text(capture), "Control+Alt+J");
    await capture.props.onClick();
    state.keyListeners.get("keydown")({key: "Escape", code: "Escape",
      preventDefault() {}, stopImmediatePropagation() {}});
    await flush();
    assert.equal(dialog.open, true);
    assert.equal(text(capture), "Control+Alt+J");
    assert.deepEqual(state.shortcutWrites, []);
    await capture.props.onClick();
    state.keyListeners.get("keydown")({key: "v", code: "KeyV", ctrlKey: true, shiftKey: true,
      preventDefault() {}, stopImmediatePropagation() {}});
    await flush();
    assert.equal(button(section, "common.save").props.disabled, true);
    assert.ok(text(section).includes("already assigned"));
    await capture.props.onClick();
    state.keyListeners.get("keydown")({key: "n", code: "KeyN", ctrlKey: true, shiftKey: true,
      preventDefault() {}, stopPropagation() {}, stopImmediatePropagation() {}});
    await flush();
    await button(section, "common.save").props.onClick();
    assert.deepEqual(state.shortcutWrites, [["document", "Control+Shift+N"]]);
    assert.deepEqual(state.shortcutToggles, [false, true, false, true, false, true]);
    assert.equal(state.store.shortcut, "CommandOrControl+Shift+V");
    assert.equal(state.store.appCenterShortcut, "CommandOrControl+Shift+A");
    button(dialog, "common.close").props.onClick();
    await nextTick();
    assert.equal(all(f.root, el => el.tag === "dialog").length, 0);
  } finally { f.app.unmount(); }
});

test("hiding the library while the recorder is starting restores native bindings", async () => {
  const f = fixture({ library: true });
  const paused = deferred();
  try {
    f.preferences.resolve();
    await flush();
    button(f.root, "Quick note shortcut").props.onClick();
    await flush();
    state.api.setAppShortcutEnabled = async enabled => {
      state.shortcutToggles.push(enabled);
      if (!enabled) await paused.promise;
    };
    const capture = all(f.root, el => hasClass(el, "shortcut-capture-button"))[0];
    const starting = capture.props.onClick();
    await state.closeLibrary({ preventDefault() {} });
    await nextTick();
    paused.resolve();
    await starting;
    await flush();
    assert.deepEqual(state.shortcutToggles, [false, true]);
    assert.equal(state.keyListeners.has("keydown"), false);
    assert.deepEqual(state.shortcutWrites, []);
  } finally { paused.resolve(); f.app.unmount(); }
});

test("moving from settings to a document waits for the first window to restore the shared shortcuts", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  const docRoot = node("root");
  const doc = renderer.createApp(ShortcutBindingDialog, { target: "document" });
  const restored = deferred();
  let queue = Promise.resolve();
  Object.defineProperty(navigator, "locks", { configurable: true, value: {
    request(_name, run) { const next = queue.then(run); queue = next.catch(() => {}); return next; },
  } });
  try {
    doc.mount(docRoot);
    f.preferences.resolve();
    await flush();
    state.api.setAppShortcutEnabled = async enabled => {
      state.shortcutToggles.push(enabled);
      if (enabled) await restored.promise;
    };
    await all(f.root, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
    state.keyListeners.get("blur")();
    const start = all(docRoot, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
    await flush();
    assert.deepEqual(state.shortcutToggles, [false, true]);
    assert.equal(state.keyListeners.has("keydown"), false);
    restored.resolve();
    await start;
    assert.deepEqual(state.shortcutToggles, [false, true, false]);
    state.keyListeners.get("blur")();
    await flush();
    assert.deepEqual(state.shortcutToggles, [false, true, false, true]);
  } finally {
    restored.resolve();
    doc.unmount();
    f.app.unmount();
    await queue;
    delete navigator.locks;
  }
});

for (const navigation of [{ initialTab: "shortcuts" }, { queuedTarget: "shortcuts" }] as const) {
  test(`shortcut conflict opens the shortcuts page via ${Object.keys(navigation)[0]} with unset bindings`, async () => {
    const f = fixture(navigation);
    try {
      state.store.shortcut = "";
      state.store.appCenterShortcut = "";
      f.preferences.resolve();
      await flush();
      assert.equal(text(all(f.root, el => hasClass(el, "settings-tab-active"))[0]), "settings.tabs.shortcuts");
      const recorders = all(f.root, el => hasClass(el, "shortcut-capture-button"));
      assert.deepEqual(recorders.map(text), ["settings.shortcuts.unset", "settings.shortcuts.unset", "CommandOrControl+Alt+A", "Alt+S"]);
      assert.ok(!text(f.root).includes("Quick note shortcut"));
      assert.equal(state.ocrMounts, 0);
      assert.deepEqual(state.shortcutWrites, [], "loading an unset binding must not save defaults");
    } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
  });
}

test("shortcut recovery navigates an existing settings window and clears only the affected recorder", async () => {
  const f = fixture();
  try {
    f.preferences.resolve();
    await flush();
    await f.select("about");
    state.store.appCenterShortcut = "";
    state.settingsTarget = "shortcuts";
    state.settingsListener();
    await flush();
    const recorders = all(f.root, el => hasClass(el, "shortcut-capture-button"));
    assert.deepEqual(recorders.map(text), ["CommandOrControl+Shift+V", "settings.shortcuts.unset", "CommandOrControl+Alt+A", "Alt+S"]);
    assert.equal(state.settingsTarget, null);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("an unset application center shortcut can be recorded and saved without restoring its default", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  try {
    state.store.appCenterShortcut = "";
    f.preferences.resolve();
    await flush();
    const section = all(f.root, el => el.tag === "section" && hasClass(el, "settings-shortcuts-item") && text(el).includes("settings.shortcuts.appCenter.title"))[0];
    assert.equal(text(all(section, el => hasClass(el, "shortcut-capture-button"))[0]), "settings.shortcuts.unset");
    await all(section, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
    state.keyListeners.get("keydown")({
      key: "m", code: "KeyM", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false,
      preventDefault() {}, stopPropagation() {}, stopImmediatePropagation() {},
    });
    await flush();
    await button(section, "common.save").props.onClick();
    assert.deepEqual(state.shortcutWrites, [["appCenter", "Control+Shift+M"]]);
    assert.equal(state.store.shortcut, "CommandOrControl+Shift+V");
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("saving waits for recording recovery and preserves the replacement when the old binding is cleared", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  const restored = deferred();
  try {
    f.preferences.resolve();
    await flush();
    state.api.setAppShortcutEnabled = async enabled => {
      state.shortcutToggles.push(enabled);
      if (enabled) {
        await restored.promise;
        state.store.appCenterShortcut = "";
      }
    };
    const section = all(f.root, el => el.tag === "section" && hasClass(el, "settings-shortcuts-item") && text(el).includes("settings.shortcuts.appCenter.title"))[0];
    await all(section, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
    state.keyListeners.get("keydown")({
      key: "m", code: "KeyM", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false,
      preventDefault() {}, stopPropagation() {}, stopImmediatePropagation() {},
    });
    await flush();
    const saveButton = button(section, "common.save");
    const save = saveButton.props.onClick();
    await saveButton.props.onClick();
    await flush();
    assert.deepEqual(state.shortcutWrites, []);
    assert.deepEqual(state.shortcutToggles, [false, true], "save shares the pending restore operation");
    restored.resolve();
    await save;
    await nextTick();
    assert.deepEqual(state.shortcutWrites, [["appCenter", "Control+Shift+M"]], "concurrent clicks must only save once");
    assert.equal(text(all(section, el => hasClass(el, "shortcut-capture-button"))[0]), "Control+Shift+M");
  } finally { restored.resolve(); f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("a failed recording recovery blocks saving until recovery can be retried", async (context) => {
  context.mock.method(console, "error", () => {});
  const f = fixture({ initialTab: "shortcuts" });
  try {
    f.preferences.resolve();
    await flush();
    state.api.setAppShortcutEnabled = async enabled => {
      state.shortcutToggles.push(enabled);
      if (enabled) throw new Error("recovery unavailable");
    };
    const section = all(f.root, el => el.tag === "section" && hasClass(el, "settings-shortcuts-item") && text(el).includes("settings.shortcuts.appCenter.title"))[0];
    await all(section, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
    state.keyListeners.get("keydown")({
      key: "m", code: "KeyM", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false,
      preventDefault() {}, stopPropagation() {}, stopImmediatePropagation() {},
    });
    await flush();
    await button(section, "common.save").props.onClick();
    await nextTick();
    assert.deepEqual(state.shortcutWrites, []);
    assert.ok(text(section).includes("settings.shortcuts.updateFailed"));
    assert.ok(!text(section).includes("recovery unavailable"));
    state.api.setAppShortcutEnabled = async enabled => { state.shortcutToggles.push(enabled); };
    await button(section, "common.save").props.onClick();
    assert.deepEqual(state.shortcutWrites, [["appCenter", "Control+Shift+M"]]);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("shortcut conflicts hide native IDs and modifier details while retaining diagnostic logs", async (context) => {
  const log = context.mock.method(console, "error", () => {});
  const f = fixture({ initialTab: "shortcuts" });
  const nativeError = "无法注册快捷键 CommandOrControl+Shift+A：HotKey already registered: HotKey { mods: Modifiers(CONTROL | SHIFT), key: KeyA, id: 34078739 }。请换一个未被系统或其他应用占用的组合。";
  try {
    state.store.appCenterShortcut = "";
    f.preferences.resolve();
    await flush();
    const section = all(f.root, el => el.tag === "section" && hasClass(el, "settings-shortcuts-item") && text(el).includes("settings.shortcuts.appCenter.title"))[0];
    state.store.updateAppCenterShortcut = async () => { throw nativeError; };
    button(section, "settings.shortcuts.restoreDefault").props.onClick();
    await nextTick();
    await button(section, "common.save").props.onClick();
    await nextTick();
    const message = text(all(section, el => hasClass(el, "settings-message-error"))[0]);
    assert.equal(message, "Ctrl + Shift + A 已被占用，请尝试其他组合。");
    assert.doesNotMatch(message, /34078739|HotKey|Modifiers|KeyA|CommandOrControl/);
    assert.equal(state.store.appCenterShortcut, "");
    assert.equal(log.mock.calls[0].arguments[1], nativeError);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("application center rejects the panel shortcut even when modifier aliases differ", async () => {
  const f = fixture();
  try {
    f.preferences.resolve();
    await flush();
    await f.select("shortcuts");
    const section = all(f.root, el => el.tag === "section" && hasClass(el, "settings-shortcuts-item") && text(el).includes("settings.shortcuts.appCenter.title"))[0];
    await all(section, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
    state.keyListeners.get("keydown")({
      key: "v", code: "KeyV", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false,
      preventDefault() {}, stopPropagation() {}, stopImmediatePropagation() {},
    });
    await flush();
    assert.equal(button(section, "common.save").props.disabled, true);
    assert.ok(text(section).includes("settings.shortcuts.duplicate"));
    assert.deepEqual(state.shortcutWrites, []);
    assert.deepEqual(state.shortcutToggles, [false, true]);
  } finally { f.preferences.resolve(); f.app.unmount(); }
});

test("authenticator settings reject existing bindings and retain the saved value on native rejection", async (context) => {
  context.mock.method(console, "error", () => {});
  const f = fixture({ initialTab: "shortcuts" });
  try {
    f.preferences.resolve();
    await flush();
    const section = all(f.root, el => hasClass(el, "settings-shortcuts-item") && text(el).includes("settings.shortcuts.authenticator.title"))[0];
    const capture = all(section, el => hasClass(el, "shortcut-capture-button"))[0];
    assert.equal(text(capture), "CommandOrControl+Alt+A");
    await capture.props.onClick();
    state.keyListeners.get("keydown")({
      key: "n", code: "KeyN", ctrlKey: true, altKey: true,
      preventDefault() {}, stopImmediatePropagation() {},
    });
    await flush();
    assert.equal(button(section, "common.save").props.disabled, true);
    assert.match(text(section), /Ctrl \+ Alt \+ N 已被占用/);
    assert.deepEqual(state.shortcutWrites, []);

    await capture.props.onClick();
    state.keyListeners.get("keydown")({
      key: "m", code: "KeyM", ctrlKey: true, altKey: true,
      preventDefault() {}, stopImmediatePropagation() {},
    });
    await flush();
    const save = button(section, "common.save");
    for (const [nativeError, expected] of [
      ["无法注册快捷键 Control+Alt+M：HotKey already registered: HotKey { id: 123 }", "Ctrl + Alt + M 已被占用，请尝试其他组合。"],
      ["无法注册快捷键 Control+Alt+M：Unable to register hotkey: RegisterEventHotKey failed for KeyM", "无法注册 Ctrl + Alt + M，请尝试其他组合。"],
    ]) {
      state.store.updateAuthenticatorShortcut = async () => { throw nativeError; };
      await save.props.onClick();
      await nextTick();
      assert.equal(text(all(section, el => el.props.role === "alert")[0]), expected);
      assert.equal(state.store.authenticatorShortcut, "CommandOrControl+Alt+A");
    }
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("screenshot shortcut checks conflicts both ways and saves and resets independently", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  try {
    f.preferences.resolve();
    await flush();
    const section = id => all(f.root, el => hasClass(el, "settings-shortcuts-item") && text(el).includes(`settings.shortcuts.${id}.title`))[0];
    const capture = section("capture");
    const panel = section("global");
    async function record(target, key, ctrlKey = false) {
      await all(target, el => hasClass(el, "shortcut-capture-button"))[0].props.onClick();
      state.keyListeners.get("keydown")({
        key, code: `Key${key.toUpperCase()}`, ctrlKey, altKey: true,
        preventDefault() {}, stopImmediatePropagation() {},
      });
      await flush();
    }
    assert.equal(text(all(capture, el => hasClass(el, "shortcut-capture-button"))[0]), "Alt+S");
    await record(panel, "s");
    assert.equal(button(panel, "common.save").props.disabled, true);
    assert.match(text(panel), /Alt \+ S 已被占用/);
    await record(capture, "n", true);
    assert.equal(button(capture, "common.save").props.disabled, true);
    assert.match(text(capture), /Ctrl \+ Alt \+ N 已被占用/);
    assert.deepEqual(state.shortcutWrites, []);

    await record(capture, "x");
    await button(capture, "common.save").props.onClick();
    assert.equal(state.store.captureShortcut, "Alt+X");
    button(capture, "settings.shortcuts.restoreDefault").props.onClick();
    await nextTick();
    await button(capture, "common.save").props.onClick();
    assert.deepEqual(state.shortcutWrites, [["capture", "Alt+X"], ["capture", "Alt+S"]]);
    assert.deepEqual(state.shortcutToggles, [false, true, false, true, false, true]);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

function fixture(options: { library?: boolean; initialTab?: "ocr" | "shortcuts"; queuedTarget?: "ocr" | "shortcuts" } = {}) {
  const preferences = deferred(), autostart = deferred<boolean>();
  let preferenceReads = 0, autostartReads = 0, snapshotReads = 0;
  state.ocrMounts = 0;
  window.location.search = options.initialTab ? `?window=settings&tab=${options.initialTab}` : "?window=settings";
  state.settingsTarget = options.queuedTarget ?? null;
  state.settingsListener = null;
  state.libraryWindow = {
    async hide() {},
    async onCloseRequested(handler) { state.closeLibrary = handler; return () => {}; },
  };
  state.listen = async (event, listener) => {
    if (options.library && event === "documents-changed") return () => {};
    assert.equal(event, "ipaste://settings-navigation");
    state.settingsListener = listener;
    return () => { if (state.settingsListener === listener) state.settingsListener = null; };
  };
  state.writes = 0;
  state.shortcutToggles = [];
  state.shortcutWrites = [];
  state.readAutostart = () => { autostartReads++; return autostart.promise; };
  state.api = {
    async setAppShortcutEnabled(enabled) { state.shortcutToggles.push(enabled); },
    async appInfo() { return { version: "test" }; },
    async takeSettingsTarget() {
      const target = state.settingsTarget;
      state.settingsTarget = null;
      return target;
    },
  };
  state.store = reactive({
    language: "en", retentionDays: 30, appendCopyTimeoutMinutes: 1,
    panelOpenBehavior: "history", panelLayout: "top", ocrMode: "fast", showDockIcon: false,
    shortcut: "CommandOrControl+Shift+V", cloud: disconnectedCloudSettings(),
    appCenterShortcut: "CommandOrControl+Shift+A",
    documentShortcut: "CommandOrControl+Alt+N",
    authenticatorShortcut: "CommandOrControl+Alt+A",
    captureShortcut: "Alt+S",
    async updateDocumentShortcut(value) { state.shortcutWrites.push(["document", value]); this.documentShortcut = value; },
    async updateShortcut(value) { state.shortcutWrites.push(["panel", value]); this.shortcut = value; },
    async updateAppCenterShortcut(value) { state.shortcutWrites.push(["appCenter", value]); this.appCenterShortcut = value; },
    async updateAuthenticatorShortcut(value) { state.shortcutWrites.push(["authenticator", value]); this.authenticatorShortcut = value; },
    async updateCaptureShortcut(value) { state.shortcutWrites.push(["capture", value]); this.captureShortcut = value; },
    async setAppShortcutEnabled(enabled) { await state.api.setAppShortcutEnabled(enabled); },
    async loadSettings() { preferenceReads++; await preferences.promise; },
    async listenForSettings() { return () => {}; },
    async listenForCloudStatus() { return () => {}; },
    async load() { snapshotReads++; },
  });
  state.ocr = ocrFixture();
  const root = node("root");
  const app = renderer.createApp(options.library ? DocumentLibrary : SettingsWindow);
  app.mount(root);
  async function select(tab) {
    const button = all(root, el => el.tag === "button" && hasClass(el, "settings-tab") && text(el) === `settings.tabs.${tab}`)[0];
    assert.ok(button, `tab ${tab} exists`);
    button.props.onClick();
    await nextTick();
  }
  return { app, root, select, preferences, autostart, reads: () => ({ preferenceReads, autostartReads, snapshotReads }) };
}

test("the vertical sidebar maintains a single keyboard stop and resets content scroll", async () => {
  const f = fixture();
  try {
    const list = all(f.root, el => el.props.role === "tablist")[0];
    assert.equal(list.props["aria-orientation"], "vertical");
    const tabs = all(list, el => el.props.role === "tab");
    const content = all(f.root, el => el.props.role === "tabpanel")[0];
    list.querySelectorAll = selector => selector === "button" ? tabs : [];
    for (const [key, id] of [["End", "about"], ["ArrowDown", "general"], ["ArrowUp", "about"], ["Home", "general"], ["ArrowDown", "shortcuts"]]) {
      content.scrollTop = 110;
      let prevented = false;
      list.props.onKeydown({ key, currentTarget: list, preventDefault() { prevented = true; } });
      await nextTick();
      const active = tabs.find(el => el.props.id === "settings-tab-" + id);
      assert.ok(prevented);
      assert.equal(document.activeElement, active);
      assert.deepEqual(tabs.filter(el => el.props.tabindex === 0), [active]);
      assert.deepEqual(tabs.filter(el => el.props["aria-selected"]), [active]);
      assert.equal(content.props["aria-labelledby"], active.props.id);
      assert.equal(content.scrollTop, 0);
    }
    assert.equal(state.ocrMounts, 0);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("general controls expose only the saved selection in each of the three groups", async () => {
  const f = fixture();
  try {
    const groups = all(f.root, el => el.props.role === "group");
    const controls = groups.map(group => all(group, el => el.tag === "button"));
    assert.deepEqual(controls.map(items => items.length), [2, 2, 4]);
    const selected = () => controls.map(items => items.flatMap((el, i) => el.props["aria-pressed"] ? [i] : []));
    assert.deepEqual(selected(), [[0], [0], [0]]);
    const writes = [];
    state.store.updatePanelOpenBehavior = value => writes.push(value);
    state.store.updatePanelLayout = value => writes.push(value);
    state.store.updateAppendCopyTimeout = value => writes.push(value);
    for (const items of controls) items.at(-1).props.onClick();
    await nextTick();
    assert.deepEqual(writes, ["last_selected", "side", 10]);
    assert.deepEqual(selected(), [[0], [0], [0]]);
    Object.assign(state.store, { panelOpenBehavior: "last_selected", panelLayout: "side", appendCopyTimeoutMinutes: 10 });
    await nextTick();
    assert.deepEqual(selected(), [[1], [1], [3]]);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

function strokeEvent(key, code, flags = {}) {
  return { type: "keydown", key, code, preventDefault() {}, stopImmediatePropagation() {}, ...flags };
}

test("live keycaps follow modifiers and retain a fast chord until native pause completes", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  const paused = deferred();
  try {
    f.preferences.resolve();
    await flush();
    state.api.setAppShortcutEnabled = async enabled => {
      state.shortcutToggles.push(enabled);
      if (!enabled) await paused.promise;
    };
    const row = all(f.root, el => hasClass(el, "settings-shortcuts-item"))[0];
    const input = all(row, el => hasClass(el, "shortcut-capture-button"))[0];
    const starting = input.props.onClick();
    const press = async (key, code, flags, expected) => {
      state.keyListeners.get(flags.type ?? "keydown")(strokeEvent(key, code, flags));
      await nextTick();
      assert.equal(text(input), expected);
      assert.equal(button(row, "common.save").props.disabled, true);
    };
    await press("Control", "ControlLeft", { ctrlKey: true }, "Control");
    await press("Shift", "ShiftLeft", { ctrlKey: true, shiftKey: true }, "Control+Shift");
    await press("Control", "ControlLeft", { type: "keyup", shiftKey: true }, "Shift");
    await press("Shift", "ShiftLeft", { type: "keyup" }, "settings.shortcuts.recording");
    await press("x", "KeyX", {}, "X");
    assert.equal(text(all(row, el => el.props.role === "alert")[0]), "settings.shortcuts.invalid");
    await press("Alt", "AltLeft", { altKey: true }, "Alt");
    assert.equal(all(row, el => el.props.role === "alert").length, 0);
    await press("x", "KeyX", { altKey: true }, "Alt+X");
    await press("Alt", "AltLeft", { type: "keyup" }, "Alt+X");
    assert.deepEqual(state.shortcutWrites, []);
    paused.resolve();
    await starting;
    await flush();
    assert.equal(text(input), "Alt+X");
    assert.equal(button(row, "common.save").props.disabled, false);
    assert.equal(state.keyListeners.has("keyup"), false);
    assert.deepEqual(state.shortcutToggles, [false, true]);
  } finally { paused.resolve(); f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("the focused editor can replace a conflicting chord without another click and cancel partial input", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  try {
    f.preferences.resolve();
    await flush();
    const row = all(f.root, el => hasClass(el, "settings-shortcuts-item"))[0];
    const input = all(row, el => hasClass(el, "shortcut-capture-button"))[0];
    await input.props.onClick();
    state.keyListeners.get("keydown")(strokeEvent("s", "KeyS", { altKey: true }));
    await flush();
    assert.equal(text(input), "Alt+S");
    assert.equal(button(row, "common.save").props.disabled, true);
    await input.props.onKeydown(strokeEvent("Control", "ControlLeft", { ctrlKey: true }));
    await nextTick();
    assert.equal(text(input), "Control");
    state.keyListeners.get("keydown")(strokeEvent("k", "KeyK", { ctrlKey: true }));
    await flush();
    assert.equal(text(input), "Control+K");
    assert.equal(button(row, "common.save").props.disabled, false);
    await input.props.onKeydown(strokeEvent("Enter", "Enter"));
    assert.deepEqual(state.shortcutWrites, [["panel", "Control+K"]]);
    await input.props.onClick();
    state.keyListeners.get("keydown")(strokeEvent("Shift", "ShiftLeft", { shiftKey: true }));
    state.keyListeners.get("keydown")(strokeEvent("Escape", "Escape"));
    await flush();
    assert.equal(text(input), "Control+K");
    assert.equal(state.keyListeners.has("keyup"), false);
    assert.deepEqual(state.shortcutToggles, [false, true, false, true, false, true]);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("Escape releases the shortcut field both during recording and after a complete chord", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  try {
    f.preferences.resolve();
    await flush();
    const row = all(f.root, el => hasClass(el, "settings-shortcuts-item"))[0];
    const input = all(row, el => hasClass(el, "shortcut-capture-button"))[0];
    const original = text(input);
    row.querySelector = selector => selector === ".shortcut-capture-button" ? input : null;
    for (const draft of [false, true]) {
      const edit = button(row, "common.edit");
      await edit.props.onClick({ currentTarget: edit });
      if (draft) {
        state.keyListeners.get("keydown")(strokeEvent("k", "KeyK", { ctrlKey: true }));
        await flush();
        assert.equal(text(input), "Control+K");
      }
      assert.equal(document.activeElement, input);
      const escape = strokeEvent("Escape", "Escape", { stopPropagation() {} });
      if (draft) row.props.onKeydown(escape);
      else state.keyListeners.get("keydown")(escape);
      await flush();
      assert.ok(document.activeElement !== input, "Escape should release the field focus");
      assert.equal(text(input), original);
    }
    assert.deepEqual(state.shortcutWrites, []);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("inline shortcut editing discards cancelled drafts and saves the recorded keys with Enter", async () => {
  const f = fixture({ initialTab: "shortcuts" });
  try {
    f.preferences.resolve();
    await flush();
    const [panel, center] = all(f.root, el => hasClass(el, "settings-shortcuts-item"));
    const capture = all(panel, el => hasClass(el, "shortcut-capture-button"))[0];
    const original = text(capture);
    assert.equal(all(capture, el => el.tag === "kbd").length, 3);
    const chord = () => state.keyListeners.get("keydown")({
      key: "x", code: "KeyX", ctrlKey: true, altKey: true,
      preventDefault() {}, stopImmediatePropagation() {},
    });
    await panel.props.onDblclick();
    chord();
    await flush();
    assert.equal(text(capture), "Control+Alt+X");
    assert.notEqual(button(panel, "common.save").style.display, "none");
    assert.equal(button(center, "common.save").style.display, "none");
    panel.props.onKeydown({ key: "Escape", stopPropagation() {} });
    await nextTick();
    assert.equal(text(capture), original);
    assert.equal(button(panel, "common.save").style.display, "none");
    assert.deepEqual(state.shortcutWrites, []);
    await button(panel, "common.edit").props.onClick();
    chord();
    await flush();
    await capture.props.onKeydown({ key: "Enter", preventDefault() {} });
    await nextTick();
    assert.deepEqual(state.shortcutWrites, [["panel", "Control+Alt+X"]]);
    assert.equal(button(panel, "common.save").style.display, "none");
    assert.deepEqual(state.shortcutToggles, [false, true, false, true]);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("opening settings performs no OCR mount or clipboard snapshot; autostart reads independently", async () => {
  const f = fixture();
  try {
    assert.equal(state.ocrMounts, 0);
    assert.deepEqual(f.reads(), { preferenceReads: 1, autostartReads: 1, snapshotReads: 0 });
    assert.equal(all(f.root, el => el.props.role === "switch").length, 0, "unknown state must not look disabled");
    assert.equal(all(f.root, el => hasClass(el, "autostart-pending")).length, 1);
    f.autostart.resolve(true);
    await flush();
    const control = all(f.root, el => el.props.role === "switch")[0];
    assert.equal(control.props["aria-checked"], true);
    assert.equal(state.writes, 0, "reading must not enable or disable autostart");
    assert.ok(!text(f.root).includes("settings.dock.title"));
  } finally { f.preferences.resolve(); f.app.unmount(); }
});

for (const os of ["windows", "linux"]) {
  test(`${os} omits the Dock setting after preferences load`, async () => {
    window.__IPASTE_DESKTOP__ = { os, wayland: false };
    const f = fixture();
    try {
      f.preferences.resolve();
      f.autostart.resolve(false);
      await flush();
      assert.ok(!text(f.root).includes("settings.dock.title"));
      assert.ok(!text(f.root).includes("settings.dock.description"));
      const labels = all(f.root, el => el.props.role === "switch").map(el => el.props["aria-label"]);
      assert.ok(labels.includes("settings.autostart.title"));
      assert.ok(!labels.includes("settings.dock.title"));
    } finally {
      f.app.unmount();
      delete window.__IPASTE_DESKTOP__;
    }
  });
}

test("macOS Dock switch waits for preferences, guards repeated clicks and retries failed saves", async () => {
  window.__IPASTE_DESKTOP__ = { os: "macos", wayland: false };
  const f = fixture();
  const pending = deferred();
  const writes: boolean[] = [];
  state.store.updateDockIcon = async (visible: boolean) => {
    writes.push(visible);
    if (writes.length === 1) await pending.promise;
    if (writes.length === 2) throw new Error("save failed");
    state.store.showDockIcon = visible;
  };
  try {
    assert.equal(all(f.root, el => el.props.role === "switch").length, 0);
    f.preferences.resolve();
    await flush();
    const control = button(f.root, "settings.dock.title");
    assert.equal(control.props["aria-checked"], false);
    control.props.onClick();
    control.props.onClick();
    await nextTick();
    assert.deepEqual(writes, [true]);
    assert.equal(control.props.disabled, true);
    pending.resolve();
    await flush();
    assert.equal(control.props["aria-checked"], true);
    control.props.onClick();
    await flush();
    assert.equal(control.props["aria-checked"], true);
    assert.equal(control.props.disabled, false);
    assert.ok(text(f.root).includes("settings.dock.updateError"));
    control.props.onClick();
    await flush();
    assert.equal(control.props["aria-checked"], false);
    assert.ok(!text(f.root).includes("settings.dock.updateError"));
    assert.deepEqual(writes, [true, false, false]);
    assert.equal(state.writes, 0);
  } finally {
    pending.resolve();
    f.preferences.resolve();
    f.autostart.resolve(false);
    f.app.unmount();
    delete window.__IPASTE_DESKTOP__;
  }
});

test("OCR and About are mutually exclusive, and revisiting OCR retains its component", async () => {
  const f = fixture();
  try {
    await f.select("ocr");
    assert.equal(state.ocrMounts, 1);
    assert.equal(all(f.root, el => hasClass(el, "settings-about-panel")).length, 0);
    const ocr = all(f.root, el => hasClass(el, "ocr-settings"))[0];
    assert.notEqual(ocr.style.display, "none");
    await f.select("about");
    assert.equal(all(f.root, el => hasClass(el, "settings-about-panel")).length, 1);
    assert.equal(ocr.style.display, "none");
    await f.select("ocr");
    assert.equal(state.ocrMounts, 1, "switching tabs must not remount a downloading panel");
    assert.equal(all(f.root, el => hasClass(el, "settings-about-panel")).length, 0);
    assert.notEqual(ocr.style.display, "none");
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("all Windows tabs can be selected while startup requests are pending", async () => {
  const f = fixture();
  try {
    for (const tab of ["shortcuts", "dataManagement", "about", "ocr", "general"]) {
      await f.select(tab);
      const active = all(f.root, el => hasClass(el, "settings-tab-active"));
      assert.equal(active.length, 1);
      assert.equal(active[0].props["aria-current"], "page");
      assert.equal(text(active[0]), `settings.tabs.${tab}`);
      assert.equal(all(f.root, el => hasClass(el, "settings-about-panel")).length, tab === "about" ? 1 : 0);
    }
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("failed autostart reads stay unknown and can retry without changing the system setting", async () => {
  const f = fixture();
  try {
    f.autostart.reject(new Error("registry unavailable"));
    await flush();
    assert.equal(all(f.root, el => el.props.role === "switch").length, 0);
    assert.equal(all(f.root, el => el.props.role === "alert").length, 1);
    const pending = all(f.root, el => hasClass(el, "autostart-pending"))[0];
    const retry = all(pending, el => el.tag === "button")[0];
    assert.equal(text(retry), "settings.retry");
    state.readAutostart = async () => false;
    await retry.props.onClick();
    await nextTick();
    assert.equal(all(f.root, el => el.props.role === "switch")[0].props["aria-checked"], false);
    assert.equal(all(f.root, el => el.props.role === "alert").length, 0);
    assert.equal(state.writes, 0);
  } finally { f.preferences.resolve(); f.app.unmount(); }
});

test("failed preference reads offer retry without blocking autostart or OCR navigation", async () => {
  const f = fixture();
  try {
    f.preferences.reject(new Error("database unavailable"));
    f.autostart.resolve(true);
    await flush();
    const alert = all(f.root, el => el.props.role === "alert")[0];
    assert.ok(text(alert).includes("settings.loadError"));
    assert.equal(all(f.root, el => el.props.role === "switch")[0].props["aria-checked"], true);
    let retries = 0;
    state.store.loadSettings = async () => { retries++; };
    await all(alert, el => el.tag === "button")[0].props.onClick();
    await nextTick();
    assert.equal(retries, 1);
    assert.equal(all(f.root, el => el.props.role === "alert").length, 0);
    await f.select("ocr");
    assert.equal(state.ocrMounts, 1);
    assert.equal(all(f.root, el => hasClass(el, "settings-about-panel")).length, 0);
  } finally { f.app.unmount(); }
});

test("normal OCR cards only show model selection, without a separate repair button", async () => {
  const f = fixture();
  try {
    await f.select("ocr");
    const panel = all(f.root, el => hasClass(el, "ocr-settings"))[0];
    assert.ok(hasClass(panel, "settings-panel"));
    const [fast, best] = all(panel, el => hasClass(el, "ocr-card"));
    assert.ok(hasClass(fast, "ocr-card-active"));
    assert.equal(all(panel, el => el.props.role === "progressbar").length, 0, "downloaded models have no progress bar");
    assert.equal(all(panel, el => hasClass(el, "settings-icon-button")).length, 0);
    assert.equal(all(fast, el => el.tag === "button").length, 0, "the current model needs no action");
    assert.equal(all(best, el => el.tag === "button").length, 1);
    const use = button(best, "ocr.useModel");
    assert.ok(hasClass(use, "settings-action-button"));
    await use.props.onClick();
    await nextTick();
    assert.ok(hasClass(best, "ocr-card-active"));
    assert.deepEqual(state.ocrCalls, [["choose", "best"]]);
    await button(panel, "ocr.openDownloadDir").props.onClick();
    await button(panel, "ocr.source").props.onClick();
    assert.deepEqual(state.openedPaths, [state.ocr.installDir.value]);
    assert.deepEqual(state.openedUrls, ["https://www.modelscope.cn/models/RapidAI/RapidOCR"]);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("OCR has one primary action for download, repair, or retry according to model status", async () => {
  const f = fixture();
  try {
    state.ocr.statuses.value.best = { installed: false, needsRepair: false, downloadedBytes: 500, hasResources: true };
    await f.select("ocr");
    const best = all(f.root, el => hasClass(el, "ocr-card"))[1];
    assert.ok(button(best, "ocr.downloadAndUse"));
    state.ocr.statuses.value.best.needsRepair = true;
    await nextTick();
    await button(best, "ocr.repairModel").props.onClick();
    assert.deepEqual(state.ocrCalls, [["choose", "best"]]);
    assert.equal(all(best, el => el.tag === "button").length, 1);
    state.ocr.failure.value = { mode: "best", kind: "repair", detail: "HTTP 403" };
    await nextTick();
    assert.ok(button(best, "ocr.retry"));
    assert.equal(all(best, el => el.tag === "button").length, 1);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("OCR progress fills only the downloading card and disables conflicting operations", async () => {
  const f = fixture();
  try {
    await f.select("ocr");
    state.store.ocrMode = "best";
    state.ocr.operation.value = { mode: "best", kind: "install" };
    state.ocr.progress.value = { phase: "downloading", downloadedBytes: 420, totalBytes: 1000 };
    state.ocr.percent.value = 42;
    await nextTick();
    const [fast, best] = all(f.root, el => hasClass(el, "ocr-card"));
    assert.equal(all(fast, el => hasClass(el, "ocr-progress-fill")).length, 0);
    assert.equal(all(best, el => hasClass(el, "ocr-progress-fill"))[0].props.style.transform, "scaleX(0.42)");
    assert.equal(all(best, el => el.props.role === "progressbar")[0].props["aria-valuenow"], 42);
    assert.equal(button(fast, "ocr.useModel").props.disabled, true);
    assert.equal(button(f.root, "ocr.deleteResources").props.disabled, true);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("OCR removal confirms inside the same button and resets when the mouse leaves", async () => {
  const f = fixture();
  try {
    await f.select("ocr");
    const remove = button(f.root, "ocr.deleteResources");
    await remove.props.onClick();
    assert.equal(button(f.root, "ocr.confirmRemove"), remove);
    assert.ok(hasClass(remove, "ocr-remove-confirm"));
    assert.equal(all(f.root, el => hasClass(el, "ocr-removal")).length, 0, "no confirmation panel is inserted");
    assert.deepEqual(state.ocrCalls, []);
    remove.props.onMouseleave();
    await nextTick();
    assert.equal(button(f.root, "ocr.deleteResources"), remove);
    assert.equal(hasClass(remove, "ocr-remove-confirm"), false);
    await remove.props.onClick();
    assert.deepEqual(state.ocrCalls, [], "returning to the button requires confirmation again");
    await button(f.root, "ocr.confirmRemove").props.onClick();
    assert.deepEqual(state.ocrCalls, [["removeAll"]]);
    assert.equal(button(f.root, "ocr.deleteResources"), remove);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("OCR removal confirmation resets on blur and Escape, and removal cannot be submitted twice", async () => {
  const f = fixture();
  const removal = deferred();
  state.ocr.removeAll = async () => {
    state.ocrCalls.push(["removeAll"]);
    state.ocr.removing.value = true;
    try { await removal.promise; }
    finally { state.ocr.removing.value = false; }
  };
  try {
    await f.select("ocr");
    const remove = button(f.root, "ocr.deleteResources");
    await remove.props.onClick();
    remove.props.onBlur();
    await nextTick();
    assert.equal(button(f.root, "ocr.deleteResources"), remove);
    await remove.props.onClick();
    remove.props.onKeydown({ key: "Escape", stopPropagation() {} });
    await nextTick();
    assert.equal(button(f.root, "ocr.deleteResources"), remove);
    assert.deepEqual(state.ocrCalls, []);
    await remove.props.onClick();
    const inFlight = remove.props.onClick();
    await nextTick();
    assert.equal(button(f.root, "ocr.deleting"), remove);
    assert.equal(remove.props.disabled, true);
    assert.equal(remove.props["aria-busy"], true);
    remove.props.onMouseleave();
    await remove.props.onClick();
    assert.deepEqual(state.ocrCalls, [["removeAll"]]);
    removal.resolve();
    await inFlight;
    await nextTick();
    assert.equal(button(f.root, "ocr.deleteResources"), remove);
    assert.equal(remove.props.disabled, false);
  } finally { removal.resolve(); f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("OCR removal remains disabled when no models exist", async () => {
  const f = fixture();
  state.ocr.statuses.value = {
    fast: { installed: false, needsRepair: false, downloadedBytes: 0, hasResources: false },
    best: { installed: false, needsRepair: false, downloadedBytes: 0, hasResources: false },
  };
  try {
    await f.select("ocr");
    const remove = button(f.root, "ocr.deleteResources");
    assert.equal(remove.props.disabled, true);
    await remove.props.onClick();
    assert.equal(button(f.root, "ocr.deleteResources"), remove);
    assert.deepEqual(state.ocrCalls, []);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("a new settings window opens directly on the OCR tab", async () => {
  const f = fixture({ initialTab: "ocr" });
  try {
    assert.equal(state.ocrMounts, 1);
    assert.equal(text(all(f.root, el => hasClass(el, "settings-tab-active"))[0]), "settings.tabs.ocr");
    assert.equal(all(f.root, el => hasClass(el, "settings-about-panel")).length, 0);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("Linux settings ignore direct and queued OCR navigation without mounting the model manager", async () => {
  window.__IPASTE_DESKTOP__ = { os: "linux", wayland: false };
  const f = fixture({ initialTab: "ocr", queuedTarget: "ocr" });
  try {
    await flush();
    assert.equal(state.settingsTarget, null);
    assert.equal(text(all(f.root, el => hasClass(el, "settings-tab-active"))[0]), "settings.tabs.general");
    assert.equal(all(f.root, el => hasClass(el, "settings-tab") && text(el) === "settings.tabs.ocr").length, 0);
    assert.equal(state.ocrMounts, 0);
  } finally {
    f.preferences.resolve();
    f.autostart.resolve(false);
    f.app.unmount();
    delete window.__IPASTE_DESKTOP__;
  }
});

test("Wayland settings keep in-panel keyboard controls and omit global shortcut recording", async () => {
  window.__IPASTE_DESKTOP__ = { os: "linux", wayland: true };
  const f = fixture({ initialTab: "shortcuts" });
  try {
    await nextTick();
    assert.equal(all(f.root, el => hasClass(el, "shortcut-capture-button")).length, 0);
    const shortcuts = all(f.root, el => hasClass(el, "settings-shortcut-row")).map(text);
    assert.ok(shortcuts.some(row => row.includes("Enter") && row.includes("common.copy")));
  } finally {
    f.preferences.resolve();
    f.autostart.resolve(false);
    f.app.unmount();
    delete window.__IPASTE_DESKTOP__;
  }
});

test("an OCR navigation request queued before the listener is ready is consumed on startup", async () => {
  const f = fixture({ queuedTarget: "ocr" });
  try {
    await flush();
    assert.equal(text(all(f.root, el => hasClass(el, "settings-tab-active"))[0]), "settings.tabs.ocr");
    assert.equal(state.settingsTarget, null);
    assert.equal(state.ocrMounts, 1);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("OCR navigation switches an existing window without remounting or interrupting downloads", async () => {
  const f = fixture();
  try {
    await flush();
    await f.select("ocr");
    await f.select("about");
    state.settingsTarget = "ocr";
    state.settingsListener();
    await flush();
    assert.equal(text(all(f.root, el => hasClass(el, "settings-tab-active"))[0]), "settings.tabs.ocr");
    assert.deepEqual(state.ocrCalls, [["load"]], "refresh file status when returning from the guide");
    assert.equal(state.ocrMounts, 1);
    state.ocr.operation.value = { mode: "best", kind: "install" };
    await f.select("general");
    state.settingsTarget = "ocr";
    state.settingsListener();
    await flush();
    assert.equal(text(all(f.root, el => hasClass(el, "settings-tab-active"))[0]), "settings.tabs.ocr");
    assert.equal(state.ocrMounts, 1);
    assert.deepEqual(state.ocrCalls, [["load"]], "do not recheck or reset an ongoing operation");
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
  assert.equal(state.settingsListener, null, "navigation listener is cleaned up");
});

test("OCR model error codes distinguish setup from repair without parsing technical text", () => {
  assert.deepEqual(getOcrModelIssue({ code: "models_missing", missingFiles: ["PP-OCRv6_det_small.onnx"] }), {
    kind: "download", missingFiles: ["PP-OCRv6_det_small.onnx"],
  });
  assert.deepEqual(getOcrModelIssue({ code: "models_incomplete", missingFiles: ["model.onnx", null, 3] }), {
    kind: "repair", missingFiles: ["model.onnx"],
  });
  assert.equal(getOcrModelIssue({ code: "recognition_failed", message: "image file missing" }), null);
  assert.equal(getOcrModelIssue("model.onnx"), null);
  assert.equal(getOcrErrorMessage({ code: "recognition_failed", message: "image file missing" }), "image file missing");
  assert.equal(getOcrErrorMessage(new Error("read failed")), "read failed");
});

test("the missing-model guide hides filenames and opens OCR settings only when clicked", async () => {
  const requests = [];
  state.api = { async showSettings(tab) { requests.push(tab); } };
  const root = node("root");
  const app = renderer.createApp(OcrSetupGuide, { issue: { kind: "download", missingFiles: ["PP-OCRv6_det_small.onnx"] } });
  app.mount(root);
  try {
    assert.ok(text(root).includes("ocr.setup.downloadHint"));
    assert.equal(text(root).includes("PP-OCR"), false);
    assert.equal(all(root, el => el.tag === "details").length, 0);
    assert.deepEqual(requests, []);
    await button(root, "ocr.setup.downloadAction").props.onClick();
    assert.deepEqual(requests, ["ocr"]);
  } finally { app.unmount(); }
});

test("the repair guide folds diagnostics and offers a fallback if opening settings fails", async () => {
  const opening = deferred();
  let requests = 0;
  state.api = { async showSettings() { requests++; await opening.promise; } };
  const root = node("root");
  const app = renderer.createApp(OcrSetupGuide, { issue: { kind: "repair", missingFiles: ["broken.onnx"] } });
  app.mount(root);
  try {
    assert.ok(text(root).includes("ocr.setup.repairHint"));
    const details = all(root, el => el.tag === "details")[0];
    assert.equal(details.props.open, undefined);
    assert.ok(text(details).includes("broken.onnx"));
    const action = button(root, "ocr.setup.repairAction");
    const request = action.props.onClick();
    await nextTick();
    assert.equal(button(root, "ocr.setup.opening"), action);
    assert.equal(action.props.disabled, true);
    await action.props.onClick();
    assert.equal(requests, 1);
    opening.reject(new Error("IPC unavailable"));
    await request;
    await nextTick();
    assert.equal(text(all(root, el => el.props.role === "alert")[0]), "ocr.setup.openError");
    assert.equal(action.props.disabled, false);
    assert.equal(button(root, "ocr.setup.repairAction"), action);
  } finally { opening.resolve(); app.unmount(); }
});

test("storage scans on demand, separates safe cleanup from confirmed history deletion", async () => {
  const f = fixture();
  try {
    const calls = [];
    let reads = 0;
    const usage = { images: 100, cache: 20, database: 50, ocr: 30, orphanImages: 10, databaseFree: 5, history: { count: 4, revision: "abc" }, expiring: { 7: 3, 14: 0 } };
    state.api.getStorageUsage = async () => { reads++; return { ...usage }; };
    state.api.cleanupStorage = async (...args) => { calls.push(args); };
    state.store.updateRetentionDays = async (...args) => { calls.push(args); };
    f.preferences.resolve();
    await flush();
    assert.equal(reads, 0);
    assert.ok(!text(f.root).includes("settings.retention.7"));
    await f.select("storage");
    await flush();
    assert.equal(reads, 1);
    assert.equal(text(all(f.root, el => hasClass(el, "total"))[0]), "200 B");
    await button(f.root, "storage.cleanAll").props.onClick();
    await flush();
    assert.deepEqual(calls, [["safeAll"]]);
    assert.equal(reads, 2);
    button(f.root, "storage.clearHistory").props.onClick();
    await nextTick();
    const dialog = all(f.root, el => el.tag === "dialog")[0];
    assert.ok(dialog.open);
    button(f.root, "common.cancel").props.onClick();
    await nextTick();
    assert.equal(dialog.open, false);
    assert.equal(calls.length, 1);
    button(f.root, "settings.retention.7").props.onClick();
    await nextTick();
    assert.ok(dialog.open);
    assert.equal(button(f.root, "settings.retention.30").props["aria-pressed"], true);
    assert.equal(button(f.root, "settings.retention.7").props["aria-pressed"], false);
    await button(f.root, "common.confirmDelete").props.onClick();
    await flush();
    assert.deepEqual(calls.at(-1), [7, 3]);
    await button(f.root, "settings.retention.14").props.onClick();
    await flush();
    assert.deepEqual(calls.at(-1), [14, 0]);
    button(f.root, "storage.clearHistory").props.onClick();
    await nextTick();
    await button(f.root, "common.confirmDelete").props.onClick();
    await flush();
    assert.deepEqual(calls.at(-1), ["history", usage.history]);
    assert.equal(f.reads().snapshotReads, 0);
    button(f.root, "storage.ocr").props.onClick();
    await nextTick();
    assert.equal(state.ocrMounts, 1);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("storage keeps history actions separate and routes each card to its own cleanup", async () => {
  const f = fixture();
  try {
    const calls = [];
    state.api.getStorageUsage = async () => ({
      images: 90, cache: 12, database: 50, ocr: 0, orphanImages: 7, databaseFree: 3,
      history: { count: 2, revision: "current" }, expiring: {},
    });
    state.api.openStorageDirectory = async () => { calls.push("open"); };
    state.api.cleanupStorage = async target => { calls.push(target); };
    f.preferences.resolve();
    await f.select("storage");
    await flush();
    const panel = all(f.root, el => hasClass(el, "storage"))[0];
    const sections = panel.children.filter(el => el.tag === "section");
    assert.ok(text(sections[0]).includes("storage.retention"));
    assert.ok(button(sections[0], "storage.clearHistory"));
    await button(sections[1], "storage.open").props.onClick();
    assert.deepEqual(calls, ["open"]);
    assert.ok(!all(panel, el => el.tag === "dialog")[0].open);
    const cards = all(panel, el => hasClass(el, "cleanup-card"));
    assert.equal(cards.length, 3);
    for (const [index, size] of [12, 7, 3].entries()) {
      assert.ok(text(cards[index]).includes(`${size} B`));
      await button(cards[index], index === 2 ? "storage.optimize" : "storage.clean").props.onClick();
      await flush();
    }
    assert.deepEqual(calls, ["open", "cache", "orphanImages", "database"]);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("storage refresh recovers from failure and disables destructive actions when empty", async () => {
  const f = fixture();
  try {
    const result = deferred();
    state.api.getStorageUsage = () => result.promise;
    await f.select("storage");
    assert.ok(button(f.root, "storage.cleanAll").props.disabled);
    result.reject(new Error("read failed"));
    await flush();
    assert.ok(text(f.root).includes("storage.failed"));
    state.api.getStorageUsage = async () => ({ images: 0, cache: 0, database: 100, ocr: 0, orphanImages: 0, databaseFree: 0, history: { count: 0, revision: "xyz" }, expiring: {} });
    await button(f.root, "storage.refresh").props.onClick();
    await flush();
    assert.ok(!text(f.root).includes("storage.failed"));
    assert.ok(!text(f.root).includes("storage.ocr"));
    assert.ok(button(f.root, "storage.cleanAll").props.disabled);
    assert.ok(button(f.root, "storage.clearHistory").props.disabled);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("cloud setup starts off, verifies the workspace and requires explicit merge approval", async () => {
  const f = fixture();
  try {
    state.openedUrls = [];
    state.store.setCloudSyncEnabled = async enabled => { state.store.cloud = { ...state.store.cloud, enabled }; };
    const saves = [];
    state.store.testCloudSettings = async () => ({ workspaceId: "office", localCount: 6 });
    state.store.saveCloudSettings = async (...args) => { saves.push(args); };
    await f.select("dataManagement");
    assert.equal(all(f.root, el => el.tag === "input").length, 0, "wait for preferences");
    f.preferences.resolve();
    await flush();
    const panel = all(f.root, el => hasClass(el, "cloud"))[0];
    const toggle = button(panel, "settings.cloud.toggle");
    assert.equal(toggle.props.role, "switch");
    assert.equal(toggle.props["aria-checked"], false);
    assert.equal(all(panel, el => el.tag === "input").length, 0);
    assert.ok(!text(panel).includes("settings.tabs.dataManagement"));
    await button(panel, "settings.cloud.guide").props.onClick();
    assert.deepEqual(state.openedUrls, ["https://github.com/iPaste-app/iPaste/blob/main/docs/sync/README.zh-CN.md"]);
    state.locale.value = "en-US";
    await button(panel, "settings.cloud.guide").props.onClick();
    assert.equal(state.openedUrls.at(-1), "https://github.com/iPaste-app/iPaste/blob/main/docs/sync/README.md");
    state.locale.value = "zh-CN";
    await toggle.props.onClick();
    await nextTick();
    assert.equal(toggle.props["aria-checked"], true);
    const input = type => all(panel, el => el.props.type === type)[0];
    toggle.props.onClick();
    await nextTick();
    assert.ok(text(panel).includes("settings.cloud.disableSetupPrompt"));
    button(panel, "common.cancel").props.onClick();
    await nextTick();
    assert.equal(input("password").value, "");
    assert.equal(input("url").props.placeholder, "https://sync.example.com");
    assert.equal(input("password").props.placeholder, "settings.cloud.apiKeyPlaceholder");
    assert.equal(button(panel, "settings.cloud.test").props.disabled, true);
    input("url").props["onUpdate:modelValue"]("https://example.org");
    input("password").props["onUpdate:modelValue"]("one-time-input");
    await nextTick();
    await button(panel, "settings.cloud.test").props.onClick();
    await nextTick();
    assert.ok(!text(panel).includes("settings.cloud.protocol"));
    assert.ok(text(panel).includes("settings.cloud.workspaceoffice"));
    assert.ok(text(panel).includes("settings.cloud.localCount6"));
    assert.ok(text(panel).includes("settings.cloud.merge"));
    assert.equal(button(panel, "settings.cloud.connect").props.disabled, true);
    input("checkbox").props["onUpdate:modelValue"](true);
    await nextTick();
    assert.equal(button(panel, "settings.cloud.connect").props.disabled, false);
    await button(panel, "settings.cloud.connect").props.onClick();
    assert.deepEqual(saves, [["https://example.org", "one-time-input", "office"]]);
    assert.equal(input("password").value, "");
    assert.equal(f.reads().snapshotReads, 0);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("cloud status supports retry, editing without revealing the key, and confirmed disconnect", async () => {
  const f = fixture();
  try {
    state.store.cloud = {
      ...disconnectedCloudSettings(), enabled: true, apiAddress: "https://sync.example.org", hasApiKey: true,
      status: "retrying", error: "AUTH_FAILED", workspaceId: "team", pendingCount: 8,
    };
    let syncs = 0, disconnects = 0;
    state.store.syncCloudNow = async () => { syncs++; };
    state.store.setCloudSyncEnabled = async enabled => { state.store.cloud = { ...state.store.cloud, enabled }; };
    state.store.disconnectCloudSync = async () => { disconnects++; state.store.cloud = disconnectedCloudSettings(); };
    f.preferences.resolve();
    await f.select("dataManagement");
    await flush();
    const panel = all(f.root, el => hasClass(el, "cloud"))[0];
    assert.ok(text(panel).includes("settings.cloud.status.retrying"));
    assert.ok(!text(panel).includes("settings.cloud.workspace"));
    assert.ok(!text(panel).includes("settings.cloud.protocol"));
    assert.ok(text(panel).includes("settings.cloud.pending8"));
    assert.ok(text(panel).includes("settings.cloud.error.key"));
    assert.ok(text(panel).includes("settings.cloud.never"));
    await button(panel, "settings.retry").props.onClick();
    assert.equal(syncs, 1);
    state.store.cloud = { ...state.store.cloud, status: "syncing", error: null };
    await nextTick();
    assert.equal(button(panel, "settings.cloud.syncNow").props.disabled, true);
    state.store.cloud = { ...state.store.cloud, status: "idle", lastSyncedAt: "2026-12-01T10:00:00Z" };
    await nextTick();
    assert.ok(!text(panel).includes("settings.cloud.never"));
    button(panel, "common.edit").props.onClick();
    await nextTick();
    assert.equal(all(panel, el => el.props.type === "password")[0].value, "");
    assert.ok(text(panel).includes("settings.cloud.reuse"));
    assert.equal(all(panel, el => el.props.type === "password")[0].props.placeholder, "settings.cloud.newKeyPlaceholder");
    assert.equal(button(panel, "settings.cloud.test").props.disabled, false);
    button(panel, "common.cancel").props.onClick();
    await nextTick();
    const toggle = button(panel, "settings.cloud.toggle");
    toggle.props.onClick();
    await nextTick();
    assert.equal(toggle.props["aria-checked"], true);
    assert.ok(text(panel).includes("settings.cloud.disablePrompt"));
    button(panel, "common.cancel").props.onClick();
    await nextTick();
    assert.equal(toggle.props["aria-checked"], true);
    assert.ok(!text(panel).includes("settings.cloud.disablePrompt"));
    toggle.props.onClick();
    await nextTick();
    await button(panel, "settings.cloud.disable").props.onClick();
    await nextTick();
    assert.equal(toggle.props["aria-checked"], false);
    assert.equal(state.store.cloud.hasApiKey, true);
    assert.ok(!text(panel).includes("settings.cloud.syncNow"));
    assert.ok(text(panel).includes("https://sync.example.org"));
    button(panel, "settings.cloud.disconnect").props.onClick();
    await nextTick();
    assert.equal(disconnects, 0);
    assert.ok(text(panel).includes("settings.cloud.disconnectPrompt"));
    await button(panel, "settings.cloud.disconnect").props.onClick();
    await nextTick();
    assert.equal(disconnects, 1);
    assert.equal(toggle.props["aria-checked"], false);
    assert.ok(!text(panel).includes("https://sync.example.org"));
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});

test("privacy rules persist after navigation and failed updates keep the last saved settings", async () => {
  const f = fixture();
  let rules = {
    apiKeys: true, tokens: true, sensitive: true, credentials: true, privateKeys: true,
    randomPasswords: false, codes: false, custom: [],
  };
  let fail = false;
  state.api.privacyRules = async () => structuredClone(rules);
  state.api.updatePrivacyRules = async next => {
    if (fail) throw new Error("unavailable");
    rules = structuredClone(next);
    return rules;
  };
  const submit = async () => {
    all(f.root, el => el.tag === "form")[0].props.onSubmit({ preventDefault() {} });
    await flush();
  };
  const setKeyword = value => all(f.root, el => el.tag === "input")[0].props["onUpdate:modelValue"](value);
  const chooseMode = async mode => {
    const trigger = all(f.root, el => el.props["aria-haspopup"] === "listbox")[0];
    trigger.props.onClick();
    await nextTick();
    assert.equal(trigger.props["aria-expanded"], true);
    assert.ok(hasClass(trigger.parent, "settings-select-up"));
    const options = all(f.root, el => el.props.role === "option");
    assert.equal(options.length, 3);
    assert.equal(options.filter(el => el.props["aria-selected"]).length, 1);
    options.find(el => text(el) === `privacy.${mode}`).props.onClick();
    await nextTick();
    assert.equal(trigger.props["aria-expanded"], false);
  };
  try {
    await f.select("privacy");
    await flush();
    assert.equal(all(f.root, el => el.props.role === "switch").length, 7);
    button(f.root, "privacy.apiKeys").props.onClick();
    await flush();
    assert.equal(rules.apiKeys, false);
    fail = true;
    button(f.root, "privacy.tokens").props.onClick();
    await flush();
    assert.equal(button(f.root, "privacy.tokens").props["aria-checked"], true);
    assert.ok(text(f.root).includes("privacy.saveError"));
    fail = false;
    button(f.root, "privacy.add").props.onClick();
    await nextTick();
    setKeyword("   ");
    await submit();
    assert.equal(rules.custom.length, 0);
    setKeyword(" Team- ");
    await chooseMode("startsWith");
    await submit();
    assert.deepEqual(rules.custom, [{ mode: "startsWith", value: "Team-", enabled: true }]);
    await f.select("general");
    await f.select("privacy");
    await flush();
    button(f.root, "privacy.startsWith Team-").props.onClick();
    await flush();
    assert.equal(rules.custom[0].enabled, false);
    button(f.root, "privacy.add").props.onClick();
    await nextTick();
    setKeyword("team-");
    await chooseMode("startsWith");
    await submit();
    assert.ok(text(f.root).includes("privacy.duplicate"));
    button(f.root, "common.cancel").props.onClick();
    await nextTick();
    button(f.root, "common.edit").props.onClick();
    await nextTick();
    await chooseMode("endsWith");
    setKeyword("@site.dev");
    await submit();
    assert.deepEqual(rules.custom, [{ mode: "endsWith", value: "@site.dev", enabled: false }]);
    button(f.root, "common.delete").props.onClick();
    await nextTick();
    assert.equal(rules.custom.length, 1);
    button(f.root, "common.confirmDelete").props.onClick();
    await flush();
    assert.equal(rules.custom.length, 0);
  } finally { f.preferences.resolve(); f.autostart.resolve(false); f.app.unmount(); }
});
