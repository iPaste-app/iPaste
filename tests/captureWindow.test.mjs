import test from "node:test";
import { webcrypto } from "node:crypto";
import { emit } from "@tauri-apps/api/event";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { existsSync, readFileSync } from "node:fs";
import { build } from "esbuild";
import { compileScript, parse } from "@vue/compiler-sfc";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";

// Mount the real window and toolbar through Vue's renderer, without a WebView or real pixels.
const require = createRequire(import.meta.url);
const { createRenderer, markRaw, nextTick } = require("vue");
const compiled = await build({
  entryPoints: ["src/capture/CaptureHost.vue"], platform: "node", packages: "external", format: "cjs",
  bundle: true, write: false, loader: { ".css": "empty" },
  plugins: [{ name: "capture-window", setup(builder) {
    builder.onResolve({ filter: /\/i18n\/language$/ }, () => ({ path: "language", namespace: "test" }));
    builder.onLoad({ filter: /.*/, namespace: "test" }, () => ({ contents: `
      export const currentLanguage = { value: "zh-CN" };
      export const cleanLanguage = value => value || "zh-CN";
      export function setLanguage(value) { currentLanguage.value = value; }
    ` }));
    builder.onLoad({ filter: /\.vue$/ }, async ({ path: filename }) => {
      const { descriptor } = parse(await readFile(filename, "utf8"), { filename });
      const { content } = compileScript(descriptor, {
        id: filename, inlineTemplate: true,
        // Our renderer has no DOM parser for hoisted SVG fragments in the preview.
        templateOptions: { compilerOptions: { hoistStatic: false } },
        fs: { fileExists: existsSync, readFile: f => readFileSync(f, "utf8") },
      });
      // Bundled CommonJS lacks the module namespace marker Vue uses to unwrap
      // async component defaults from native import(). Match Vite here.
      return { contents: content + "\nexport const __esModule = true;", loader: "ts", resolveDir: path.dirname(filename) };
    });
  } }],
});
const module = { exports: {} };
new Function("require", "module", compiled.outputFiles[0].text)(require, module);
const CaptureHost = module.exports.default;
const flush = () => new Promise(resolve => setImmediate(resolve));

class Element {
  style = {};
  dataset = {};
  props = {};
  children = [];
  constructor(tag) { this.tag = tag; markRaw(this); }
  getContext() { return {
    canvas: this, putImageData() {}, drawImage: (...args) => { this.lastDraw = args; }, clearRect() {},
    save() {}, restore() {}, translate() {}, setTransform() {},
    getImageData() { return { data: new Uint8ClampedArray(4) }; },
  }; }
  focus() { document.activeElement = this; }
  scrollIntoView() {}
  closest(selector) {
    if (selector === ".dialog-screen" && this.props.class === "dialog-screen") return this;
    if (selector === "[data-capture-hud]" && "data-capture-hud" in this.props) return this;
    return this.parent?.closest(selector) ?? null;
  }
  addEventListener() {}
  removeEventListener() {}
  replaceChildren(el) { this.firstChild = el; }
  getBoundingClientRect() { return { left: 0, top: 0 }; }
  setPointerCapture() {}
  hasPointerCapture() { return false; }
  find(match) {
    if (match(this)) return this;
    for (const child of this.children) {
      const hit = child.find(match);
      if (hit) return hit;
    }
  }
}
const renderer = createRenderer({
  createElement: tag => new Element(tag), createText: () => new Element(), createComment: () => new Element(),
  setText() {}, setElementText() {}, patchProp(el, key, _, value) {
    el.props[key] = value;
    if (key === "data-id") el.dataset.id = value;
    if (key === "value") el.value = value;
  },
  insert(el, parent, anchor) {
    if (el.parent) el.parent.children.splice(el.parent.children.indexOf(el), 1);
    el.parent = parent;
    const index = parent.children.indexOf(anchor);
    parent.children.splice(index < 0 ? parent.children.length : index, 0, el);
  },
  remove(el) { if (el.parent) el.parent.children.splice(el.parent.children.indexOf(el), 1); },
  parentNode: el => el.parent, nextSibling: el => el.parent?.children[el.parent.children.indexOf(el) + 1],
});

async function mount(t, width, origin = 0, settings = {}, frame, ratio = 1) {
  const globals = {
    innerWidth: width, innerHeight: frame?.bounds.height ?? 500, devicePixelRatio: ratio,
    window: Object.assign(new EventTarget(), { crypto: webcrypto, devicePixelRatio: ratio, __IPASTE_DESKTOP__: { os: "windows" }, setTimeout }),
    document: { createElement: tag => new Element(tag), hasFocus: () => false }, localStorage: { getItem: key => settings[key] ?? null, setItem() {} },
    HTMLElement: Element, ImageData: class {}, ResizeObserver: class { observe() {} disconnect() {} },
    requestAnimationFrame() { return 1; }, cancelAnimationFrame() {}, getComputedStyle: () => ({ getPropertyValue: () => "" }),
  };
  for (const [key, value] of Object.entries(globals)) Object.defineProperty(globalThis, key, { value, configurable: true });
  const bounds = { x: origin, y: 0, width, height: 500 };
  mockWindows("capture");
  const calls = [], commands = new Map();
  const info = frame ?? { bounds, cursor: [origin + 10, 10], monitors: [bounds], windows: [], includeCursor: false };
  let pending = frame === null ? null : { ticket: 1, info };
  let broken;
  async function publish(ticket, fail = false, next = info) {
    pending = { ticket, info: next };
    broken = fail ? ticket : undefined;
    await Promise.all([emit("capture-available"), emit("capture-available")]);
    await flush();
  }
  mockIPC(async (cmd, args) => {
    calls.push([cmd, args]);
    if (commands.has(cmd)) return commands.get(cmd)(args);
    if (cmd === "capture_info") {
      const request = pending;
      pending = null;
      return request;
    }
    if (cmd === "capture_pixels") {
      if (args.ticket === broken) throw new Error("Transfer failed");
      return new ArrayBuffer(4);
    }
  }, { shouldMockEvents: true });
  const root = new Element("root");
  const app = renderer.createApp(CaptureHost);
  app.mount(root);
  t.after(() => {
    app.unmount(); clearMocks();
    for (const key of Object.keys(globals)) delete globalThis[key];
  });
  await new Promise(resolve => setImmediate(resolve));
  const find = name => root.find(el => el.props["aria-label"] === name);
  const surface = root.find(el => el.props.class?.split(" ").includes("surface"));
  async function draw(target) {
    const event = (x, y) => ({ target, currentTarget: target, button: 0, pointerId: 1, clientX: x, clientY: y, preventDefault() {} });
    target.props.onPointerdown(event(30, 40));
    target.props.onPointermove(event(210, 180));
    await nextTick();
    target.props.onPointerup(event(210, 180));
    await nextTick();
  }
  async function click(name) {
    const button = find(name);
    assert.ok(button, `missing ${name}`);
    button.props.onClick({ target: button, currentTarget: button });
    await nextTick();
  }
  return { find, draw, surface, click, calls, root, publish, commands };
}

test("annotating, reselecting, undoing and redoing share the same editor", async t => {
  const { find, draw, surface, click, calls } = await mount(t, 1280);
  assert.ok(find("区域截图"));
  await draw(surface);
  assert.equal(find("撤销").props.disabled, true);
  await click("矩形");
  assert.ok(find("标注选项"));
  await draw(find("截图标注"));
  assert.equal(find("撤销").props.disabled, false);
  await click("更多操作");
  await click("重新框选");
  await draw(surface);
  await click("撤销");
  assert.equal(find("重做").props.disabled, false);
  await click("重做");
  await click("取消");
  await flush();
  assert.deepEqual(calls.slice(-2).map(([cmd]) => cmd), ["plugin:window|hide", "release_capture"]);
});

test("full-screen presets open on tool changes and fold on the first stroke without swallowing it", async t => {
  const { root, find, click, draw } = await mount(t, 1280);
  await click("全屏截图");
  await click("矩形");
  assert.equal(find("调整尺寸和位置"), undefined);
  assert.equal(find("收起标注选项").props["aria-expanded"], true);
  await click("蓝色");
  await click("粗细 8px");
  assert.equal(find("蓝色").props["aria-pressed"], true);
  assert.equal(find("粗细 8px").props["aria-pressed"], true);
  const selection = root.find(el => el.props.class === "selection");
  selection.props.onPointerdownCapture({ button: 0 });
  await draw(find("截图标注"));
  assert.ok(find("展开标注选项"));
  assert.equal(find("矩形").props["aria-pressed"], true);
  assert.equal(find("撤销").props.disabled, false);
  await click("画笔");
  assert.equal(find("收起标注选项").props["aria-expanded"], true);
  assert.ok(find("颜色") && find("粗细"));
});

test("compact toolbar keeps completion visible and moves secondary tools and output actions into menus", async t => {
  const { find, draw, surface, click } = await mount(t, 320);
  await draw(surface);
  assert.ok(find("复制并完成"));
  await click("全部标注工具");
  await click("马赛克");
  assert.ok(find("标注选项"));
  await click("更多操作");
  for (const label of ["提取文字", "录制 GIF", "屏幕录制", "滚动长截图", "钉图", "精确调整", "拼图", "美化"]) assert.ok(find(label), label);
  for (const label of ["智能遮挡", "插入剪贴板图片", "贴到桌面", "直接粘贴"]) assert.equal(find(label), undefined);
  await click("精确调整");
  assert.ok(find("X +1 px"));
});

function keydown(key, modifiers = {}) {
  const event = Object.assign(new Event("keydown", { cancelable: true }), { key }, modifiers);
  window.dispatchEvent(event);
  return event.defaultPrevented;
}

test("editor undo and redo shortcuts share the toolbar history, even after switching tools", async t => {
  const { click, draw, surface, find } = await mount(t, 1440);
  const ctrl = { ctrlKey: true }, cmd = { metaKey: true };
  await draw(surface);
  assert.equal(keydown("z", ctrl), false);
  await click("矩形");
  await draw(find("截图标注"));
  assert.equal(keydown("z", ctrl), true);
  await nextTick();
  assert.equal(find("撤销").props.disabled, true);
  assert.equal(find("重做").props.disabled, false);
  assert.equal(keydown("y", ctrl), true);
  await nextTick();
  await click("调整选区");
  await click("撤销");
  assert.equal(keydown("Z", { ...ctrl, shiftKey: true }), true);
  await nextTick();
  assert.equal(keydown("z", cmd), true);
  await nextTick();
  assert.equal(keydown("Z", { ...cmd, shiftKey: true }), true);
  await nextTick();
  assert.equal(find("重做").props.disabled, true);
  assert.equal(find("撤销").props.disabled, false);
});

test("history shortcuts leave text input, composition and open panels alone", async t => {
  const { click, draw, surface, find } = await mount(t, 1440);
  await draw(surface);
  await click("矩形");
  await draw(find("截图标注"));
  const undo = (mods = {}) => keydown("z", { ctrlKey: true, ...mods });
  for (const key of ["altKey", "metaKey", "isComposing"]) assert.equal(undo({ [key]: true }), false);
  // The renderer dispatches on window, so model an editable event target there.
  window.closest = selector => selector.includes("textarea") ? {} : null;
  assert.equal(undo(), false);
  delete window.closest;
  await click("更多操作");
  assert.equal(undo(), false);
  await click("精确调整");
  assert.equal(undo(), false);
  await click("完成");
  keydown("Escape");
  await nextTick();
  assert.ok(find("放弃这次截图？"));
  assert.equal(undo(), false);
  assert.equal(find("重做").props.disabled, true);
});

test("removing a region via the icon or keyboard can be redone until the next region is drawn", async t => {
  const { click, draw, surface, find } = await mount(t, 1440);
  const ctrl = { ctrlKey: true };
  await click("多区域截图");
  await draw(surface);
  await draw(surface);
  await click("移除最后一个区域");
  assert.equal(keydown("z", ctrl), true);
  await nextTick();
  assert.ok(find("多区域截图"));
  assert.equal(keydown("y", ctrl), true);
  await nextTick();
  assert.ok(find("已选 1 个区域"));
  await draw(surface);
  assert.ok(find("已选 2 个区域"));
  assert.equal(keydown("y", ctrl), false);
});

test("Escape discards an unmarked selection directly, but never during composition or key repeat", async t => {
  const { draw, surface, calls } = await mount(t, 1440);
  await draw(surface);
  assert.equal(keydown("Escape", { isComposing: true }), false);
  keydown("Escape", { repeat: true });
  assert.ok(!calls.some(([cmd]) => cmd === "release_capture"));
  assert.equal(keydown("Escape"), true);
  await flush();
  assert.equal(calls.at(-1)[0], "release_capture");
});

test("the first Escape can still have the shortcut modifier down", async t => {
  const { calls } = await mount(t, 1280);
  assert.equal(keydown("Escape", { altKey: true }), true);
  await flush();
  assert.deepEqual(calls.filter(([cmd]) => cmd === "release_capture"), [["release_capture", { ticket: 1 }]]);
});

test("Esc during native startup retires the hidden frame before accepting another hotkey", async t => {
  const { publish, commands, calls, find } = await mount(t, 800, 0, {}, null);
  const bounds = { x: -800, y: 0, width: 800, height: 500 };
  const info = { bounds, monitors: [bounds], windows: [], cursor: [-50, 25], frameId: 10 };
  const retired = Promise.withResolvers();
  commands.set("present_capture", ({ ticket }) => ticket !== 1);
  commands.set("release_capture", () => retired.promise);
  await publish(1, false, info);
  assert.deepEqual(calls.at(-1), ["release_capture", { ticket: 1 }]);
  assert.deepEqual(calls.at(-2), ["park_capture", { ticket: 1 }]);
  await publish(2, false, { ...info, frameId: 11 });
  assert.equal(calls.filter(([cmd]) => cmd === "present_capture").length, 1);
  retired.resolve();
  await flush();
  assert.ok(find("区域截图"));
  assert.deepEqual(calls.filter(([cmd]) => cmd === "present_capture").map(([, args]) => args.ticket), [1, 2]);
});

test("Windows preview needs consecutive drawable, focused frames before it can take input", async t => {
  const { publish, commands, calls, root } = await mount(t, 1440, 0, {}, null);
  const frames = [];
  Object.defineProperty(globalThis, "requestAnimationFrame", { configurable: true, value: fn => frames.push(fn) });
  const tick = async () => { for (const f of frames.splice(0)) await f(); };
  const bounds = { x: -1440, y: 0, width: 1440, height: 500 };
  commands.set("capture_painted", () => true);
  await publish(1, false, { bounds, monitors: [bounds], windows: [], cursor: [-80, 10], frameId: 1 });
  const canvas = root.find(el => el.props.class === "bitmap").firstChild;
  document.visibilityState = "visible";
  document.hasFocus = () => true;
  canvas.getBoundingClientRect = () => bounds;
  canvas.closest = () => ({ querySelector: () => ({ getBoundingClientRect: () => bounds }) });
  await tick(); // detached
  canvas.isConnected = true;
  await tick();
  document.hasFocus = () => false;
  await tick(); // lost focus must reset the frame count
  document.hasFocus = () => true;
  await tick();
  assert.ok(!calls.some(([cmd]) => cmd === "capture_painted"));
  await tick();
  assert.deepEqual(calls.at(-1), ["capture_painted", { ticket: 1 }]);
  keydown("s", { altKey: true, repeat: true });
  assert.ok(!calls.some(([cmd]) => cmd === "capture_responsive"));
  window.dispatchEvent(new Event("pointerdown"));
  assert.deepEqual(calls.at(-1), ["capture_responsive", { ticket: 1, interacted: true }]);
});

test("a preview without animation frames reports focus once but cannot enable input on a timer", async t => {
  const { publish, calls } = await mount(t, 1440, 0, {}, null);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  window.setTimeout = setTimeout;
  const bounds = { x: 0, y: 0, width: 1440, height: 500 };
  document.visibilityState = "visible";
  await publish(1, false, { bounds, monitors: [bounds], windows: [], cursor: [10, 10], frameId: 10 });
  t.mock.timers.tick(750);
  assert.deepEqual(calls.filter(([cmd]) => cmd === "capture_preview_status"), [["capture_preview_status", {
    ticket: 1, frames: 0, focused: false, visible: true, layout: false,
  }]]);
  assert.ok(!calls.some(([cmd]) => cmd === "capture_painted" || cmd === "capture_responsive"));
  keydown("Escape");
  await flush();
  assert.deepEqual(calls.at(-1), ["release_capture", { ticket: 1 }]);
});

for (const native of [true, false]) test(`pinning parks before teardown and reuses the host (native handoff=${native})`, async t => {
  const { publish, commands, calls, root, draw, click, find } = await mount(t, 1440, 0, {}, null);
  const bounds = { x: 0, y: 0, width: 1440, height: 500 };
  const info = { bounds, monitors: [bounds], windows: [], cursor: [10, 10], frameId: 10 };
  const hidden = Promise.withResolvers();
  commands.set("pin_capture_pixels", () => native ? hidden.promise : false);
  commands.set("park_capture", () => hidden.promise);
  await publish(1, false, info);
  const canvas = root.find(el => el.props.class === "bitmap").firstChild;
  await draw(root.find(el => el.props.class?.split(" ").includes("surface")));
  await click("钉图");
  await flush();
  assert.equal(calls.at(-1)[0], native ? "pin_capture_pixels" : "park_capture");
  assert.equal(canvas.width, 1440);
  hidden.resolve(native);
  await flush();
  assert.equal(canvas.width, 0);
  assert.equal(calls.filter(([cmd]) => cmd === "park_capture").length, native ? 0 : 1);
  assert.deepEqual(calls.at(-1), ["release_capture", { ticket: 1 }]);
  assert.ok(!calls.some(([cmd]) => cmd === "plugin:window|close"));
  await publish(2, false, { ...info, frameId: 11 });
  assert.notEqual(root.find(el => el.props.class === "bitmap").firstChild, canvas);
  assert.ok(find("区域截图"));
  assert.equal(keydown("Escape"), true);
  await flush();
  assert.deepEqual(calls.at(-1), ["release_capture", { ticket: 2 }]);
});

test("Escape protects the current annotation scene, not an empty undo history", async t => {
  const { click, draw, surface, find, calls } = await mount(t, 1440);
  await draw(surface);
  await click("矩形");
  await draw(find("截图标注"));
  keydown("Escape");
  await nextTick();
  assert.ok(find("放弃这次截图？"));
  keydown("Escape", { repeat: true });
  await nextTick();
  assert.ok(find("放弃截图"));
  keydown("Escape");
  await nextTick();
  assert.equal(find("放弃截图"), undefined);
  assert.equal(find("撤销").props.disabled, false);
  await click("撤销");
  keydown("Escape");
  await flush();
  assert.equal(calls.at(-1)[0], "release_capture");
});

test("arrow keys only move an idle selection, never an annotation or an open panel", async t => {
  const { find, draw, surface, click, root } = await mount(t, 1440);
  assert.equal(keydown("ArrowRight"), false);
  await draw(surface);
  const selection = root.find(el => el.props.class === "selection");
  for (const name of ["ctrlKey", "altKey", "metaKey", "shiftKey", "isComposing"]) {
    assert.equal(keydown("ArrowRight", { [name]: true }), false);
  }
  assert.equal(keydown("ArrowRight"), true);
  assert.equal(keydown("ArrowRight", { repeat: true }), true);
  assert.equal(keydown("ArrowUp"), true);
  await nextTick();
  assert.deepEqual(selection.props.style, { left: "32px", top: "39px", width: "180px", height: "140px" });
  await click("矩形");
  await draw(find("截图标注"));
  assert.equal(keydown("ArrowDown"), false);
  await click("调整选区");
  assert.equal(keydown("ArrowLeft"), true);
  assert.equal(keydown("ArrowDown"), true);
  await nextTick();
  assert.equal(find("撤销").props.disabled, false);
  await click("更多操作");
  assert.equal(keydown("ArrowRight"), false);
  await click("精确调整");
  assert.equal(keydown("ArrowRight"), false);
  assert.equal(find("X").props.value, 31);
  assert.equal(find("Y").props.value, 40);
  await click("完成");
  await click("取消");
  await flush();
  assert.equal(keydown("ArrowRight"), false);
});

test("bounds panel uses the same signed X positions as the loupe on a left display", async t => {
  const { find, draw, surface, click } = await mount(t, 1280, -1280);
  await draw(surface);
  await click("调整尺寸和位置");
  assert.equal(find("X").props.value, -1250);
  await click("X +1 px");
  assert.equal(find("X").props.value, -1249);
  find("X").props.onChange({ target: { valueAsNumber: -1200 } });
  await nextTick();
  assert.equal(find("X").props.value, -1200);
  assert.equal(find("宽").props.value, 180);
});

test("capture toolbar actions have icons and tooltip names, without trailing text buttons", async t => {
  const { find, draw, surface, click } = await mount(t, 1920);
  for (const key of ["区域截图", "取色", "全屏截图", "取消截图"]) assert.equal(find(key).props["data-tooltip"], key);
  await draw(surface);
  for (const key of ["矩形", "荧光笔", "撤销", "滚动长截图", "另存为", "取消", "复制并完成"]) {
    const button = find(key);
    assert.equal(button.props["data-tooltip"], key);
    assert.ok(button.find(el => el.tag === "svg"), key);
  }
  await click("荧光笔");
  for (const [style, color] of [["清透方头", "柠檬黄"], ["柔边圆头", "薄荷绿"], ["手绘刷痕", "樱花粉"],
    ["扁锋宽笔", "杏子橙"], ["水彩晕染", "藤萝紫"], ["绒面毡笔", "晴空蓝"]]) {
    await click(style);
    assert.equal(find(style).props["aria-pressed"], true);
    assert.equal(find(color).props["aria-pressed"], true);
    assert.equal(find("自定义颜色"), undefined);
  }
  await click("樱花粉");
  assert.equal(find("绒面毡笔").props["aria-pressed"], true);
  assert.equal(find("樱花粉").props["aria-pressed"], true);
  await click("粗细 36px");
  assert.equal(find("粗细 36px").props["aria-pressed"], true);
  assert.equal(find("不透明度 38%").props["aria-pressed"], true);
  assert.equal(find("十六进制颜色"), undefined);
});

test("the live dock reads both groups in app-center order and keeps hidden items in the menus", async t => {
  const settings = { "ipaste.capture.toolbar.v2": JSON.stringify({
    markup: [{ key: "highlight", visible: true }, { key: "arrow", visible: false }, { key: "pen", visible: true }],
    actions: [{ key: "gif", visible: true }, { key: "save", visible: false }],
  }) };
  const { find, draw, surface, click } = await mount(t, 1440, 0, settings);
  await draw(surface);
  function labels(group) { return find(group).children.map(el => el.props["aria-label"]).filter(Boolean); }
  assert.deepEqual(labels("标注工具").slice(0, 2), ["荧光笔", "画笔"]);
  assert.equal(labels("快捷操作")[0], "录制 GIF");
  assert.equal(find("箭头"), undefined);
  assert.equal(find("另存为"), undefined);
  await click("更多标注工具");
  assert.ok(find("箭头"));
  assert.ok(!find("箭头").parent.find(el => el.props["aria-label"] === "荧光笔"));
  await click("更多操作");
  assert.ok(find("另存为"));
  settings["ipaste.capture.toolbar.v2"] = null;
  window.dispatchEvent(new Event("storage"));
  await nextTick();
  assert.ok(labels("标注工具").includes("箭头"));
  assert.ok(labels("快捷操作").includes("另存为"));
});

test("OCR receives the adjusted crop; only an explicit text copy publishes and releases the editor", async t => {
  const { draw, surface, click, find, commands, calls } = await mount(t, 1440);
  let encoded;
  Element.prototype.toBlob = function (callback, type) {
    encoded = [this.width, this.height, ...this.lastDraw.slice(1)];
    callback(new Blob(["crop"], { type }));
  };
  t.after(() => { delete Element.prototype.toBlob; });
  commands.set("recognize_capture_text", () => ({ text: "春水\nApril", words: [] }));
  await draw(surface);
  keydown("ArrowLeft");
  keydown("ArrowDown");
  await nextTick();
  await click("提取文字");
  await flush();
  assert.deepEqual(encoded, [180, 140, -29, -41]);
  assert.equal(keydown("ArrowDown"), false);
  assert.equal(calls.at(-1)[0], "recognize_capture_text");
  const field = find("识别结果");
  assert.equal(field.value, "春水\nApril");
  field.selectionStart = 3;
  field.selectionEnd = 8;
  field.props.onCopy({ preventDefault() {} });
  await flush();
  assert.deepEqual(calls.slice(-3).map(([cmd]) => cmd), ["copy_clip", "plugin:window|hide", "release_capture"]);
  assert.deepEqual(calls.at(-3)[1], { clipType: "text", text: "April" });
  assert.equal(find("识别结果"), undefined);
});

test("a clipboard pick from the live toolbar becomes part of the editable result, never the system clipboard", async t => {
  const { draw, surface, click, find, commands, root, calls } = await mount(t, 1440);
  let closed = 0;
  globalThis.IntersectionObserver = class {
    constructor(cb) { this.cb = cb; }
    observe(target) { this.cb([{ target, isIntersecting: true }]); }
    takeRecords() { return []; }
    disconnect() {}
    unobserve() {}
  };
  globalThis.createImageBitmap = async blob => {
    assert.equal(blob.type, "image/png");
    return { width: 120, height: 75, close() { closed++; } };
  };
  t.after(() => { delete globalThis.IntersectionObserver; delete globalThis.createImageBitmap; });
  commands.set("capture_clipboard_images", () => ["photo"]);
  commands.set("capture_clipboard_image", () => Uint8Array.of(0x89, 0x50, 0x4e, 0x47).buffer);
  await draw(surface);
  await click("更多操作");
  await click("拼图");
  await flush();
  const history = () => calls.filter(([cmd]) => cmd.startsWith("capture_clipboard"));
  assert.equal(history().length, 0);
  assert.equal(keydown("ArrowRight"), false);
  assert.equal(find("合并并继续编辑").props.disabled, true);
  await click("从剪贴板选择图片");
  await flush();
  assert.equal(root.find(el => el.props.class === "clipboard-layer").parent.props.class, "dialog-screen");
  assert.equal(find("图片 1").props["aria-busy"], false);
  await click("图片 1");
  assert.deepEqual(history().map(([, args]) => [args.limit, args.thumbnail]), [[20, undefined], [20, true]]);
  await click("添加");
  await flush();
  assert.equal(history().at(-1)[1].thumbnail, false);
  assert.equal(find("合并并继续编辑").props.disabled, false);
  await click("合并并继续编辑");
  await flush();
  assert.equal(closed, 1);
  assert.equal(find("画布预览"), undefined);
  const canvas = root.find(el => el.props.class === "bitmap sheet").firstChild;
  assert.deepEqual([canvas.width, canvas.height], [180, 215]);
  assert.ok(find("复制并完成"));
  assert.ok(!calls.some(([cmd]) => ["copy_clip", "apply_clip", "release_capture"].includes(cmd)));
});

test("mixed DPI: canvas matches physical pixels while controls follow the display under the pointer", async t => {
  const frame = {
    bounds: { x: -1920, y: 0, width: 5760, height: 2160 },
    monitors: [{ x: 0, y: 0, width: 3840, height: 2160 }, { x: -1920, y: 0, width: 1920, height: 1080 }],
    monitorScales: [2, 1], cursor: [-300, 180], windows: [], includeCursor: false,
  };
  const { root, surface, draw, find } = await mount(t, 5760, -1920, {}, frame, 2);
  const bitmap = root.find(el => el.props.class === "bitmap");
  const hud = root.find(el => "data-capture-hud" in el.props);
  const checkImage = () => {
    assert.equal(bitmap.firstChild.width, 5760);
    assert.equal(bitmap.firstChild.height, 2160);
    assert.deepEqual(bitmap.props.style, { left: "0px", top: "0px", width: "2880px", height: "1080px" });
  };
  checkImage();
  assert.equal(hud.props.style.transform, "scale(0.5)");
  surface.props.onPointermove({ clientX: 960, clientY: 360 });
  await nextTick();
  assert.equal(hud.props.style.transform, "scale(1)");
  checkImage();
  await draw(surface);
  assert.equal(hud.props.style.transform, "scale(0.5)");
  assert.ok(find("复制并完成"));
  const selection = root.find(el => el.props.class === "selection");
  assert.deepEqual(selection.props.style, { left: "30px", top: "40px", width: "180px", height: "140px" });
  assert.equal(find("截图标注").props.width, 360);
  assert.equal(find("截图标注").props.height, 280);
  assert.equal(keydown("ArrowRight"), true);
  assert.equal(keydown("ArrowDown"), true);
  await nextTick();
  assert.deepEqual(selection.props.style, { left: "30.5px", top: "40.5px", width: "180px", height: "140px" });
  checkImage();
});

test("prewarming is idle; duplicate wakeups, close and a second hotkey never reuse canvas or tool state", async t => {
  const settings = {};
  const { root, find, publish, calls, click, draw } = await mount(t, 1440, 0, settings, null);
  assert.deepEqual(calls, [["capture_info", { initial: true }]]);
  assert.equal(root.find(el => el.tag === "canvas"), undefined);
  await publish(1);
  const old = root.find(el => el.props.class === "bitmap").firstChild;
  const surface = root.find(el => el.props.class?.split(" ").includes("surface"));
  await draw(surface);
  await click("荧光笔");
  await click("薄荷绿");
  assert.equal(find("薄荷绿").props["aria-pressed"], true);
  await click("取消");
  await flush();
  assert.equal(old.width, 0);
  assert.equal(root.find(el => el.tag === "canvas"), undefined);
  assert.deepEqual(calls.at(-1), ["release_capture", { ticket: 1 }]);
  settings["ipaste.language"] = "en";
  await publish(2);
  assert.notEqual(root.find(el => el.props.class === "bitmap").firstChild, old);
  assert.equal(find("Mint"), undefined);
  assert.ok(find("Cancel capture"));
  assert.deepEqual(calls.filter(([cmd]) => cmd === "capture_pixels" || cmd === "present_capture"), [
    ["capture_pixels", { ticket: 1 }], ["present_capture", { ticket: 1 }],
    ["capture_pixels", { ticket: 2 }], ["present_capture", { ticket: 2 }],
  ]);
  assert.ok(!calls.some(([cmd]) => cmd === "plugin:window|close" || cmd === "retake_capture"));
});

test("shared pixels are released after a write, stale mappings are ignored, and a malformed delivery falls back once", async t => {
  const { publish, commands, calls, click } = await mount(t, 800, 0, {}, null);
  const bounds = { x: 0, y: 0, width: 800, height: 500 };
  const info = { bounds, monitors: [bounds], windows: [], cursor: [5, 5], frameId: 11 };
  let receive;
  const released = [];
  window.chrome = { webview: {
    addEventListener(name, fn) { assert.equal(name, "sharedbufferreceived"); receive = fn; },
    releaseBuffer(bytes) { released.push(bytes.byteLength); },
  } };
  const deliver = (additionalData, size) => receive({ additionalData, getBuffer: () => new ArrayBuffer(size) });
  commands.set("share_capture_pixels", meta => {
    deliver({ ...meta, frameId: meta.frameId - 1 }, 8);
    deliver(meta, meta.frameId === 11 ? 800 * 500 * 4 : 12);
  });
  await publish(1, false, info);
  assert.equal(calls.at(-1)[1].timing.shared, true);
  assert.equal(calls.at(-1)[1].sharedFrameId, 11);
  assert.ok(!calls.some(([key]) => key === "accept_capture_pixels"));
  assert.ok(!calls.some(([key]) => key === "capture_pixels"));
  await click("取消截图");
  await flush();
  await publish(2, false, { ...info, frameId: 12 });
  assert.equal(calls.at(-1)[1].timing.shared, false);
  assert.equal(calls.at(-1)[1].sharedFrameId, undefined);
  assert.deepEqual(calls.filter(([key]) => key === "capture_pixels"), [["capture_pixels", { ticket: 2, frameId: 12 }]]);
  deliver({ ticket: 2, frameId: 12 }, 16);
  assert.deepEqual(released, [8, 800 * 500 * 4, 8, 12, 16]);
});

test("a failed pixel transfer releases the session without exposing a blank window, then allows retry", async t => {
  const errors = t.mock.method(console, "error", () => {});
  const { calls, publish, find } = await mount(t, 1280, 0, {}, null);
  await publish(4, true);
  assert.equal(errors.mock.callCount(), 1);
  assert.equal(calls.some(([cmd]) => cmd === "present_capture" || cmd === "plugin:window|show"), false);
  assert.deepEqual(calls.at(-1), ["release_capture", { ticket: 4 }]);
  await publish(5);
  assert.ok(find("区域截图"));
  assert.deepEqual(calls.at(-1), ["present_capture", { ticket: 5 }]);
});

test("ink subsets load on text activation only, then both the text and callout pickers use real typefaces", async t => {
  const { click, find, draw, surface } = await mount(t, 1600);
  const fonts = [];
  document.fonts = { load(font, sample) { fonts.push([font, sample]); return Promise.resolve([]); } };
  await draw(surface);
  await click("矩形");
  assert.equal(fonts.length, 0);
  await click("文字");
  await flush();
  for (const size of ["小", "中", "大", "超大"]) assert.ok(find(`字号 ${size}`));
  assert.equal(fonts.length, 3);
  assert.ok(fonts.some(([font, sample]) => font.includes("InkNote") && sample === "手绘"));
  for (const name of ["系统字体", "衬线体", "等宽体", "手绘体", "速写体", "墨笔体"]) {
    await click(name);
    assert.equal(find(name).props["aria-pressed"], true);
  }
  await click("更多标注工具");
  await click("气泡");
  await flush();
  await click("手绘体");
  assert.equal(find("手绘体").props["aria-pressed"], true);
  assert.equal(fonts.length, 3, "a reused WebView should not reload the fonts");
});

test("recording setup leaves the crop intact until Start and never silently substitutes AVI", async t => {
  const { click, find, draw, surface, commands, calls } = await mount(t, 1600, -1920);
  window.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {} });
  t.mock.timers.enable({ apis: ["setTimeout"] });
  commands.set("live_start", () => 21);
  commands.set("live_probe", () => { throw "encoder"; });
  await draw(surface);
  await click("更多操作");
  await click("录制 GIF");
  await flush();
  assert.ok(find("开始录制"));
  assert.ok(!calls.some(([key]) => key === "live_start" || key === "live_probe"));
  assert.equal(keydown("Escape"), true);
  await nextTick();
  assert.ok(!calls.some(([key]) => key === "release_capture"));
  await click("更多操作");
  await click("屏幕录制");
  await flush();
  assert.equal(find("开始录制").props.disabled, true);
  t.mock.timers.tick(200);
  await flush();
  assert.equal(calls.find(([key]) => key === "live_probe")[1].recording.format, "mp4");
  assert.equal(find("开始录制").props.disabled, true);
  await click("改用 AVI");
  assert.equal(find("开始录制").props.disabled, false);
  await click("开始录制");
  await flush();
  const { recording, area } = calls.find(([key]) => key === "live_start")[1];
  assert.deepEqual(area, { x: -1890, y: 40, width: 180, height: 140 });
  assert.equal(recording.format, "avi");
  assert.equal(recording.fps, 30);
  assert.equal(recording.effects.keys, false);
  assert.ok(!calls.some(([key]) => key === "live_step"));
});

test("scroll mode separates the full preview from the four primary actions and secondary controls", async t => {
  const { click, find, draw, surface, commands, calls } = await mount(t, 1600, -1920);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  commands.set("live_start", () => 5);
  commands.set("live_step", ({ action }) => ({
    paused: action === "pause", height: 560, viewportTop: action === "sample" ? 210 : 0,
    canUndo: true, preview: action === "sample" ? "scroll.jpg" : null,
  }));
  await draw(surface);
  await click("滚动长截图");
  await flush();
  assert.deepEqual(calls.find(([key]) => key === "live_start")[1].area, { x: -1890, y: 40, width: 180, height: 140 });
  t.mock.timers.tick(95);
  await flush();
  const preview = find("长截图预览");
  assert.equal(preview.find(el => el.tag === "image").props.href, "scroll.jpg");
  assert.equal(preview.find(el => el.tag === "svg").props.viewBox, "0 0 180 560");
  const viewport = preview.find(el => el.tag === "rect").props;
  assert.deepEqual([viewport.y, viewport.height, viewport.fill], [210, 140, "#808080"]);
  assert.equal(viewport.stroke, undefined);
  assert.equal(Number(viewport["fill-opacity"]), 0.375);
  const toolbar = find("长截图操作");
  const actions = ["完成并编辑", "另存为", "取消", "复制并完成"];
  assert.deepEqual(toolbar.children.filter(el => el.tag === "button").map(el => el.props["aria-label"]), actions);
  assert.equal(calls.find(([key]) => key === "live_start")[1].hints.scroll, "向上或向下滚动页面");
  for (const name of actions) {
    const button = find(name);
    assert.ok(!button.props.disabled, name);
    assert.equal(button.props["data-tooltip"], name);
    assert.equal(button.props.title, undefined);
  }
  assert.equal(find("暂停"), undefined);
  await emit("capture-scroll-escape");
  await flush();
  assert.ok(find("放弃长截图？"));
  assert.equal(calls.filter(([cmd]) => cmd === "live_step").at(-1)[1].action, "pause");
  assert.ok(!calls.some(([cmd]) => cmd === "live_cancel"));
  await emit("capture-scroll-escape");
  await flush();
  assert.equal(find("放弃长截图？"), undefined);
  assert.equal(calls.filter(([cmd]) => cmd === "live_step").at(-1)[1].action, "resume");
  find("长截图").props.onContextmenu({ preventDefault() {} });
  await nextTick();
  assert.ok(find("撤回上次拼接"));
  await click("暂停");
  await flush();
  assert.equal(find("继续").props["data-tooltip"], "继续");
  await click("返回");
  await click("取消");
  await flush();
  assert.ok(calls.some(([key]) => key === "live_cancel"));
});
