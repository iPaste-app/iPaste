import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { test } from "node:test";
import { build } from "esbuild";
import { compileScript, parse } from "@vue/compiler-sfc";
import { createRenderer, h, markRaw, nextTick, reactive } from "vue";

// Mount the real App Center, recorder, layout and SVG components. Only the
// native commands, store and unrelated apps are replaced; no WebView needed.
const stubs = {
  ipasteStore: "export const useIpasteStore = () => globalThis.fixture.store;",
  ipasteApi: "export const ipasteApi = { startCapture: () => globalThis.fixture.startCapture() };",
  api: "export const docApi = { openLibrary: () => globalThis.fixture.documents++ };",
  "MfaManagerApp.vue": "export default { render() {} };",
};
const bundle = await build({
  stdin: { resolveDir: process.cwd(), contents: `
    export { default as AppCenter } from './src/components/AppCenterView.vue';
    export * from './src/capture/toolbarLayout';
    export { glyph } from './src/capture/glyphs';
    export { controlGlyph } from './src/capture/controls/glyphs';
    export { shortcutDefaults } from './src/lib/shortcuts';
    export { recordingStorage, defaultRecordingSettings, loadRecordingSettings } from './src/capture/recording/options';
    export { setLanguage, t } from './src/i18n';` },
  bundle: true, packages: "external", platform: "node", format: "cjs", write: false, loader: { ".svg": "text", ".css": "empty" },
  plugins: [{ name: "capture-settings", setup(builder) {
    builder.onResolve({ filter: /\/(ipasteStore|ipasteApi|documents\/api|MfaManagerApp\.vue)$/ }, ({ path }) =>
      ({ path: path.split("/").at(-1), namespace: "stub" }));
    builder.onLoad({ filter: /.*/, namespace: "stub" }, ({ path }) => ({ contents: stubs[path] }));
    builder.onLoad({ filter: /\.vue$/ }, async ({ path: filename }) => {
      const { descriptor } = parse(await readFile(filename, "utf8"), { filename });
      const script = compileScript(descriptor, {
        id: filename, inlineTemplate: true,
        // Render the recording preview as nodes; the custom host has no HTML parser.
        templateOptions: { compilerOptions: { hoistStatic: false } },
      });
      return { contents: script.content, loader: "ts" };
    });
  } }],
});
const storage = new Map([["ipaste.language", "zh-CN"]]);
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
  getItem: key => storage.get(key) ?? null,
  setItem: (key, value) => storage.set(key, value),
} });
globalThis.document = { documentElement: {} };
globalThis.cancelAnimationFrame = () => {};
const mod = { exports: {} };
new Function("require", "module", bundle.outputFiles[0].text)(createRequire(import.meta.url), mod);
const { AppCenter, defaultLayout, loadLayout, layoutStorage, toolbarItem, glyph, shortcutDefaults, t } = mod.exports;
const { recordingStorage, defaultRecordingSettings, loadRecordingSettings, setLanguage } = mod.exports;

class Host {
  props = {};
  style = { removeProperty(name) { delete this[name]; } };
  childNodes = [];
  get children() { return this.childNodes.filter(child => child.tag !== "text" && child.tag !== "comment"); }
  constructor(tag, text = "") { Object.assign(this, { tag, text }); markRaw(this); }
  closest(tag) { return this.tag === tag ? this : this.parent?.closest(tag); }
  has(name) { return this.props.class?.split(" ").includes(name); }
  all(match) { return [...(match(this) ? [this] : []), ...this.children.flatMap(child => child.all(match))]; }
  find(name) { return this.all(el => el.has(name))[0]; }
  label() { return this.text + this.childNodes.map(c => c.label()).join(""); }
  focus() { document.activeElement = this; }
  setPointerCapture(id) { this.pointer = id; }
  hasPointerCapture(id) { return id === this.pointer; }
  releasePointerCapture() { delete this.pointer; }
  async click() {
    assert.ok(!this.props.disabled, `disabled: ${this.label()}`);
    await this.props.onClick();
    await nextTick();
  }
}
const renderer = createRenderer({
  createElement: tag => new Host(tag), createText: text => new Host("text", text), createComment: () => new Host("comment"),
  patchProp(el, key, _, value) { el.props[key] = value; },
  setText(el, text) { el.text = text; }, setElementText(el, text) { el.childNodes = []; el.text = text; },
  insert(el, parent, anchor) {
    if (el.parent) el.parent.childNodes.splice(el.parent.childNodes.indexOf(el), 1);
    el.parent = parent;
    parent.childNodes.splice(anchor ? parent.childNodes.indexOf(anchor) : parent.childNodes.length, 0, el);
  },
  remove(el) { if (el.parent) el.parent.childNodes.splice(el.parent.childNodes.indexOf(el), 1); el.parent = null; },
  parentNode: el => el.parent, nextSibling: el => el.parent?.childNodes[el.parent.childNodes.indexOf(el) + 1],
});
const flush = () => new Promise(resolve => setImmediate(resolve));
function mount(context, platform = { os: "macos" }) {
  storage.delete(layoutStorage);
  storage.delete(recordingStorage);
  globalThis.window = Object.assign(new EventTarget(), {
    __IPASTE_DESKTOP__: platform, matchMedia: () => Object.assign(new EventTarget(), { matches: true }),
  });
  const toggles = [], writes = [];
  const store = reactive({
    shortcut: shortcutDefaults.panel, appCenterShortcut: shortcutDefaults.appCenter,
    authenticatorShortcut: shortcutDefaults.authenticator, documentShortcut: shortcutDefaults.document,
    captureShortcut: shortcutDefaults.capture, error: null,
    async setAppShortcutEnabled(value) { toggles.push(value); },
    async updateCaptureShortcut(value) { writes.push(value); this.captureShortcut = value; },
  });
  const root = new Host("root");
  const app = renderer.createApp(AppCenter);
  const state = globalThis.fixture = {
    root, store, toggles, writes, starts: 0, documents: 0,
    async startCapture() { this.starts++; },
    open: () => root.all(el => el.props["aria-labelledby"] === "app-title-capture")[0].click(),
    rows: group => root.all(el => el.props["aria-labelledby"] === `capture-${group}`)[0].children.filter(el => el.tag === "li"),
  };
  state.page = app.mount(root);
  context.after(async () => { app.unmount(); await flush(); });
  return state;
}
function key(name, code, modifiers = {}) {
  const event = Object.assign(new Event("keydown", { cancelable: true }), { key: name, code }, modifiers);
  window.dispatchEvent(event);
  assert.ok(event.defaultPrevented, "main panel must not act on a recorded key");
}
const iconPaths = el => el.all(node => node.tag === "path").map(path => path.props.d);
function checkPreview(root, layout) {
  const visible = group => layout[group].filter(e => e.visible && mod.exports.isSupported(e.key)).map(e => toolbarItem(e.key).icon);
  const markup = visible("markup");
  const hidden = layout.actions.some(e => !e.visible && mod.exports.isSupported(e.key));
  const moreTools = markup.length === layout.markup.length ? [] : [markup.length ? glyph.down : glyph.pen];
  const icons = [glyph.grip, ...markup, ...moreTools, glyph.undo, glyph.redo,
    ...visible("actions"), ...(hidden ? [glyph.more] : []), glyph.close, glyph.check];
  const expected = new Host("root");
  renderer.render(h("div", icons.map(icon => h(icon))), expected);
  const preview = root.find("dock-preview");
  assert.deepEqual(iconPaths(preview), iconPaths(expected));
  assert.equal(preview.all(el => el.tag === "button").length, 0);
}

test("the card only navigates; only Start launches, with pending and late failure handling", async context => {
  const state = mount(context);
  const { root, page, store } = state;
  await page.selectApp("documents");
  assert.equal(state.documents, 1);
  await state.open();
  assert.equal(state.starts, 0);
  assert.equal(root.all(el => el.has("record")).length, 1);
  assert.equal(page.handleNativePanelKey("Enter"), true);
  assert.equal(state.starts, 0);
  const button = root.find("start-capture");
  const pending = Promise.withResolvers();
  state.startCapture = () => { state.starts++; return pending.promise; };
  const launch = button.props.onClick();
  await button.props.onClick();
  assert.equal(state.starts, 1);
  pending.reject(new Error("native details"));
  await launch;
  await nextTick();
  assert.ok(root.label().includes(t("apps.capture.startFailed")));
  const late = Promise.withResolvers();
  state.startCapture = () => late.promise;
  const next = button.props.onClick();
  await root.find("app-center-back-button").click();
  late.reject(new Error("native details"));
  await next;
  assert.equal(store.error, t("apps.capture.startFailed"));
});

test("the single recorder owns panel keys, rejects conflicts, saves and restores only capture", async context => {
  const { open, root, page, writes, toggles } = mount(context);
  await open();
  const record = root.find("record");
  await record.click();
  assert.equal(page.handleNativePanelKey("Escape"), true);
  await flush();
  assert.equal(record.props["aria-pressed"], false);
  await record.click();
  key("v", "KeyV", { metaKey: true, shiftKey: true });
  await flush();
  assert.equal(root.find("save").props.disabled, true);
  assert.ok(root.all(el => el.props.role === "alert").length);
  await record.click();
  key("f", "KeyF", { metaKey: true });
  await nextTick();
  assert.deepEqual(writes, []);
  await root.find("save").click();
  await root.find("restore").click();
  await root.find("save").click();
  assert.deepEqual(writes, ["Command+F", shortcutDefaults.capture]);
  assert.deepEqual(toggles, [false, true, false, true, false, true]);
  assert.ok(page.handleNativePanelKey("Escape"));
  await nextTick();
  assert.ok(root.find("app-card"));
});

test("Esc is consumed during native suspension; leaving while recording always releases shortcuts", async context => {
  const { open, root, store, toggles, writes } = mount(context);
  await open();
  const wait = Promise.withResolvers();
  store.setAppShortcutEnabled = async enabled => { toggles.push(enabled); if (!enabled) await wait.promise; };
  const starting = root.find("record").props.onClick();
  key("Escape", "Escape");
  wait.resolve();
  await starting;
  await flush();
  await root.find("record").click();
  await root.find("app-center-back-button").click();
  await flush();
  assert.deepEqual(toggles, [false, true, false, true]);
  assert.deepEqual(writes, []);
  assert.equal(window.dispatchEvent(new Event("keydown", { cancelable: true })), true);
});

async function openRecording(root) {
  await root.find("recording-entry").click();
  await flush(); // Resolve the lazy preferences component and release any shortcut lock.
  const panel = root.find("recording-preferences");
  assert.ok(panel?.find("recording-controls"));
  return panel;
}

function radio(panel, label) {
  const input = panel.all(el => el.props.type === "radio" && el.props["aria-label"] === label)[0];
  assert.ok(input, `missing option: ${label}`);
  return input;
}

async function choose(panel, label) {
  radio(panel, label).props.onChange();
  await nextTick();
}

test("recording preferences release the shortcut lock and both back paths preserve the toolbar", async context => {
  const state = mount(context);
  const { root, page, rows, toggles } = state;
  await state.open();
  await rows("markup")[0].find("visibility").click();
  const saved = loadLayout();
  const body = root.find("settings-body");
  body.scrollTop = 42;
  await root.find("record").click();
  await openRecording(root);
  assert.deepEqual(toggles, [false, true]);
  assert.equal(body.props.hidden, true);
  assert.equal(root.find("start-capture"), undefined);
  assert.equal(root.find("app-center-back-button").props["aria-label"], "返回截图设置");
  await root.find("app-center-back-button").click();
  assert.equal(root.find("recording-preferences"), undefined);
  assert.equal(root.find("settings-body"), body);
  assert.equal(body.props.hidden, false);
  assert.equal(body.scrollTop, 42);
  assert.equal(document.activeElement, root.find("recording-entry"));
  assert.equal(root.find("app-center-back-button").props["aria-label"], t("appCenter.back"));
  checkPreview(root, saved);

  await openRecording(root);
  assert.ok(page.handleNativePanelKey("Escape"));
  await nextTick();
  assert.ok(root.find("start-capture"));
  assert.deepEqual(loadLayout(), saved);
  assert.equal(state.starts, 0);
  assert.ok(page.handleNativePanelKey("Escape"));
  await nextTick();
  assert.ok(root.find("app-card"));
});

test("GIF and video edits save immediately, share effects and countdown, and reset independently of the toolbar", async context => {
  const { open, root } = mount(context);
  await open();
  const panel = await openRecording(root);
  const [gif, video] = panel.find("recording-modes").children;
  assert.equal(gif.props["aria-pressed"], true);
  assert.equal(storage.has(recordingStorage), false);
  await panel.find("disclosure").click();
  await choose(panel, "15 fps");
  assert.equal(loadRecordingSettings().gif.fps, 15);
  await choose(panel, "5 s");
  await choose(panel.find("presets"), "教程");
  await video.click();
  assert.equal(video.props["aria-pressed"], true);
  assert.equal(radio(panel, "30 fps").props.checked, true);
  assert.equal(radio(panel, "5 s").props.checked, true);
  assert.equal(radio(panel.find("presets"), "教程").props.checked, true);
  await choose(panel, "60 fps");
  const saved = loadRecordingSettings();
  assert.deepEqual([saved.gif.fps, saved.video.fps, saved.countdown], [15, 60, 5]);
  assert.equal(saved.effects.zoom, true);
  await gif.click();
  assert.equal(radio(panel, "15 fps").props.checked, true);
  await root.find("recording-reset").click();
  assert.deepEqual(JSON.parse(storage.get(recordingStorage)), defaultRecordingSettings());
  assert.equal(storage.has(layoutStorage), false);
});

test("recording preferences follow other windows without echoing writes and handle Escape from controls", async context => {
  const { open, root } = mount(context);
  setLanguage("en", { persist: false });
  context.after(() => setLanguage("zh-CN", { persist: false }));
  await open();
  assert.equal(root.find("recording-entry").label().trim(), "Recording settings");
  const panel = await openRecording(root);
  assert.equal(root.find("recording-reset").props["aria-label"], "Restore defaults");
  assert.equal(panel.find("recording-modes").children[1].label(), "Video");
  const writes = context.mock.method(localStorage, "setItem");
  const sync = key => window.dispatchEvent(Object.assign(new Event("storage"), { key, storageArea: localStorage }));
  const remote = defaultRecordingSettings();
  remote.gif.fps = 20;
  remote.video.fps = 24;
  storage.set(recordingStorage, JSON.stringify(remote));
  sync(layoutStorage);
  await nextTick();
  assert.equal(radio(panel, "10 fps").props.checked, true);
  sync(recordingStorage);
  await nextTick();
  assert.equal(radio(panel, "20 fps").props.checked, true);
  assert.equal(writes.mock.callCount(), 0);
  await choose(panel, "8 fps");
  assert.equal(loadRecordingSettings().video.fps, 24);
  storage.delete(recordingStorage);
  sync(null);
  await nextTick();
  assert.equal(radio(panel, "10 fps").props.checked, true);
  assert.equal(writes.mock.callCount(), 1);

  const escape = Object.assign(new Event("keydown", { cancelable: true }), { key: "Escape" });
  panel.props.onKeydown(escape);
  await nextTick();
  assert.ok(escape.defaultPrevented);
  assert.ok(root.find("start-capture"));
  const reads = context.mock.method(localStorage, "getItem");
  sync(recordingStorage);
  assert.equal(reads.mock.callCount(), 0);
});

test("visibility, step moves and reset persist; every preview glyph matches the real dock in order", async context => {
  const { open, root, rows } = mount(context);
  await open();
  assert.equal(storage.has(layoutStorage), false);
  const expected = defaultLayout();
  checkPreview(root, expected);
  await rows("markup")[0].find("visibility").click();
  expected.markup[0].visible = false;
  await rows("actions")[1].all(el => el.has("step"))[0].click();
  expected.actions.unshift(...expected.actions.splice(1, 1));
  assert.deepEqual(loadLayout(), expected);
  checkPreview(root, expected);
  await root.find("app-center-back-button").click();
  await open();
  checkPreview(root, expected);
  await root.find("reset").click();
  assert.deepEqual(loadLayout(), defaultLayout());
  checkPreview(root, defaultLayout());
});

test("the pointer preview is provisional; Esc and cross-group drops abort, a valid drop commits once", async context => {
  const { open, root, rows, page } = mount(context);
  await open();
  const items = rows("markup");
  const list = items[0].parent;
  root.find("settings-body").getBoundingClientRect = () => ({ bottom: 500 });
  root.find("preview").getBoundingClientRect = () => ({ bottom: 190 });
  list.getBoundingClientRect = () => ({ top: 210, bottom: 750, left: 10, right: 260 });
  items.forEach((row, i) => { row.getBoundingClientRect = () => ({ bottom: 210 + 36 * (i + 1) }); });
  const handle = items[0].find("handle");
  const down = () => handle.props.onPointerdown({ currentTarget: handle, pointerId: 1, button: 0, preventDefault() {} });
  const overThird = { pointerId: 1, clientX: 80, clientY: 300 };
  const expected = defaultLayout();
  expected.markup.splice(2, 0, expected.markup.shift());
  down();
  list.props.onPointermove(overThird);
  await nextTick();
  checkPreview(root, expected);
  assert.equal(storage.has(layoutStorage), false);
  assert.equal(page.handleNativePanelKey("Escape"), true);
  await nextTick();
  checkPreview(root, defaultLayout());
  down();
  list.props.onPointerup({ ...overThird, clientX: 300 });
  assert.equal(storage.has(layoutStorage), false);
  down();
  list.props.onPointerup(overThird);
  await nextTick();
  assert.deepEqual(loadLayout(), expected);
  checkPreview(root, expected);
});

test("failed writes preserve the last saved preview and offer an explicit retry", async context => {
  const { open, root, rows } = mount(context);
  await open();
  context.mock.method(localStorage, "setItem", () => { throw new Error("QuotaExceededError"); }, { times: 1 });
  const toggle = rows("actions")[0].find("visibility");
  await toggle.click();
  checkPreview(root, defaultLayout());
  assert.ok(root.label().includes(t("apps.capture.saveFailed")));
  assert.ok(!root.label().includes("QuotaExceededError"));
  await root.find("storage-error").all(el => el.tag === "button")[0].click();
  assert.ok(!root.find("storage-error"));
  assert.equal(loadLayout().actions[0].visible, false);
  checkPreview(root, loadLayout());
});

test("Wayland hides global recording and unsupported items without losing their stored positions", async context => {
  const { open, root, rows } = mount(context, { os: "linux", wayland: true });
  await open();
  assert.equal(root.find("record"), undefined);
  const before = defaultLayout().actions;
  const unavailable = before.filter(e => !mod.exports.isSupported(e.key));
  for (const { key } of unavailable) assert.ok(!root.label().includes(toolbarItem(key).name));
  await rows("actions")[0].all(el => el.has("step"))[1].click();
  for (const entry of unavailable) assert.deepEqual(loadLayout().actions[before.indexOf(entry)], entry);
  checkPreview(root, loadLayout());
});

test("collapsed markup and expanded actions use the exact overflow controls from the editor", async context => {
  const { root, open } = mount(context);
  const layout = defaultLayout();
  layout.markup.forEach(e => { e.visible = false; });
  layout.actions.forEach(e => { e.visible = true; });
  storage.set(layoutStorage, JSON.stringify(layout));
  await open();
  checkPreview(root, layout);
  const { shown, buttons, more } = mod.exports.fitToolbar(layout, 1920, true);
  assert.equal(shown.length, 0);
  assert.ok(!buttons.includes("video") && !buttons.includes("scroll") && !buttons.includes("gif"));
  assert.equal(more.length, 0);
});

test("legacy layout migration retains the old order and hides old unpinned tools; invalid keys are ignored", async context => {
  mount(context);
  storage.set("ipaste.capture.tools", JSON.stringify(["number", "pin", "number", "pen", null, "unknown"]));
  context.after(() => storage.delete("ipaste.capture.tools"));
  const layout = loadLayout();
  assert.deepEqual(layout.markup.filter(e => e.visible).map(e => e.key), ["number", "pen"]);
  assert.deepEqual(layout.actions, defaultLayout().actions);
  storage.set(layoutStorage, JSON.stringify({ markup: [{key: "save", visible: true}], actions: [{key: "rect", visible: true}] }));
  assert.deepEqual(loadLayout(), defaultLayout());
});

test("removed actions disappear from stored layouts without changing pin order or visibility", async context => {
  const { root, open } = mount(context);
  const actions = [
    { key: "insert", visible: true }, { key: "join", visible: true },
    { key: "redact", visible: true }, { key: "pin", visible: false },
    { key: "paste", visible: true },
  ];
  storage.set(layoutStorage, JSON.stringify({ actions }));
  const layout = loadLayout();
  assert.deepEqual(layout.actions.slice(0, 2), [actions[1], actions[3]]);
  assert.ok(!layout.actions.some(item => ["insert", "redact", "paste"].includes(item.key)));
  await open();
  assert.equal(toolbarItem("pin").name, "钉图");
  assert.equal(t("context.pinImage"), "钉图");
  assert.doesNotMatch(root.label(), /智能遮挡|插入剪贴板图片|贴到桌面|直接粘贴/);
  checkPreview(root, layout);
});

test("at every dock width overflow items appear once, and pinning everything removes both menus", async context => {
  const { root, open } = mount(context, { os: "windows" });
  const layout = defaultLayout();
  for (const item of [...layout.markup, ...layout.actions]) item.visible = true;
  storage.set(layoutStorage, JSON.stringify(layout));
  await open();
  checkPreview(root, layout);
  for (let width = 305; width <= 1600; width++) {
    const { shown, buttons, extraTools, more } = mod.exports.fitToolbar(layout, width, false);
    assert.deepEqual([...shown, ...extraTools], layout.markup.map(t => t.key));
    assert.deepEqual([...buttons, ...more], layout.actions.map(t => t.key));
    assert.ok(283 + 36 * (shown.length + buttons.length) <= width - 22);
    if (width === 1600) assert.equal(extraTools.length + more.length, 0);
  }
});

test("all configured tools and inspector icons use the same scalable, theme-aware SVG family", () => {
  const icons = new Set(Object.values(glyph));
  const layout = defaultLayout();
  for (const { key } of [...layout.markup, ...layout.actions]) {
    assert.ok(icons.has(toolbarItem(key).icon), key);
  }
  const shapes = new Set();
  for (const [name, icon] of Object.entries({ ...glyph, ...mod.exports.controlGlyph })) {
    const root = new Host("root");
    renderer.render(h(icon, { size: 16 }), root);
    const [svg] = root.children;
    assert.equal(svg.tag, "svg", name);
    assert.equal(svg.props.viewBox, "0 0 20 20", name);
    assert.equal(svg.props.width, 16, name);
    assert.equal(svg.props.height, 16, name);
    assert.equal(svg.props.stroke, "currentColor", name);
    assert.equal(svg.props["aria-hidden"], "true", name);
    const paths = iconPaths(svg);
    assert.ok(paths.length && paths.every(d => /^M/.test(d) && !/NaN|undefined/.test(d)), name);
    const shape = JSON.stringify([paths, svg.all(el => el.tag === "g").map(group => group.props.transform)]);
    assert.ok(!shapes.has(shape), `duplicate: ${name}`);
    shapes.add(shape);
    renderer.render(null, root);
  }
});
