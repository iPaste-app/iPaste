import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import test from "node:test";
import { build } from "esbuild";
import { compileScript, compileStyle, parse } from "@vue/compiler-sfc";
import { createRenderer, h, markRaw, nextTick, shallowRef } from "vue";

// Compile both dialog hosts in memory. The bundle cannot open a
// native window, read pixels or reach a clipboard: Tauri never gets loaded.
const stubs = {
  "@tauri-apps/api/core": "export const invoke = (...args) => globalThis.ipc(...args)",
  "@tauri-apps/api/window": `
    export function getCurrentWindow() {
      if (!globalThis.pinWindow) throw Error('unexpected window access');
      return globalThis.pinWindow;
    }
    export const getAllWindows = () => [getCurrentWindow()];
    export const currentMonitor = () => getCurrentWindow().monitor;
    export const cursorPosition = async () => null, monitorFromPoint = currentMonitor, primaryMonitor = currentMonitor;
    export class PhysicalPosition { constructor(x, y) { this.x = x; this.y = y; } }
    export class PhysicalSize { constructor(width, height) { this.width = width; this.height = height; } }`,
  "../i18n/language": "export const currentLanguage = { value: 'zh-CN' }",
};
const bundle = await build({
  stdin: { resolveDir: process.cwd(), contents: `
    export { default as Dialog } from "./src/capture/outputs/OutputDialog.vue";
    export { default as PinWindow } from "./src/capture/pins/PinWindow.vue";` },
  write: false, bundle: true, platform: "node",
  format: "cjs", packages: "external", loader: { ".css": "empty" },
  plugins: [{ name: "offline", setup(builder) {
    builder.onResolve({ filter: /.*/ }, ({ path }) => stubs[path] && { path, namespace: "stub" });
    builder.onLoad({ filter: /.*/, namespace: "stub" }, ({ path }) => ({ contents: stubs[path] }));
    builder.onLoad({ filter: /\.vue$/ }, async ({ path: filename }) => {
      const { descriptor } = parse(await readFile(filename, "utf8"), { filename });
      const { content } = compileScript(descriptor, { id: filename, inlineTemplate: true });
      // Match Vite's ESM namespace when Vue unwraps the lazy OCR dialog.
      return { contents: content + "\nexport const __esModule = true;", loader: "ts", resolveDir: path.dirname(filename) };
    });
  } }],
});
const mod = { exports: {} };
new Function("require", "module", bundle.outputFiles[0].text)(createRequire(import.meta.url), mod);
const { Dialog, PinWindow } = mod.exports;
const flush = () => new Promise(resolve => setImmediate(resolve));

class Host extends EventTarget {
  props = {};
  children = [];
  style = {};
  draws = [];
  clientWidth = 436;
  clientHeight = 236;
  scrollHeight = 236;
  selectionStart = 0;
  selectionEnd = 0;
  constructor(tag, text = "") { super(); this.tag = tag; this.text = text; markRaw(this); }
  label() { return this.text + this.children.map(c => c.label()).join(""); }
  all(accept) { return [...(accept(this) ? [this] : []), ...this.children.flatMap(c => c.all(accept))]; }
  has(cls) { return this.props.class?.split(" ").includes(cls); }
  closest(selector) { return this.has(selector.slice(1)) ? this : this.parent?.closest(selector); }
  querySelectorAll() { return this.all(n => !n.props.disabled && (n.tag === "button" || n.tag === "textarea" || n.props.tabindex === "0")); }
  focus() { document.activeElement = this; }
  setPointerCapture(id) { this.captured = id; }
  setSelectionRange(start, end, direction) { this.selectionStart = start; this.selectionEnd = end; this.selectionDirection = direction; }
  getBoundingClientRect() { return { left: -234, top: 55, width: this.clientWidth * 1.25, height: this.clientHeight * 1.5 }; }
  getContext() { return { setTransform() {}, clearRect() {}, drawImage: (...args) => this.draws.push(args) }; }
  async click() {
    assert.ok(!this.props.disabled, `disabled: ${this.label()}`);
    this.props.onClick();
    await flush();
  }
}

const renderer = createRenderer({
  createElement: tag => new Host(tag), createText: text => new Host("text", text), createComment: () => new Host("comment"),
  setText(el, text) { el.text = text; }, setElementText(el, text) { el.text = text; el.children = []; },
  patchProp(el, key, _, value) { el.props[key] = value; if (key === "value") el.value = value; },
  insert(el, parent, anchor) {
    if (el.parent) el.parent.children.splice(el.parent.children.indexOf(el), 1);
    el.parent = parent;
    parent.children.splice(anchor ? parent.children.indexOf(anchor) : parent.children.length, 0, el);
  },
  remove(el) { el.parent.children.splice(el.parent.children.indexOf(el), 1); el.parent = null; },
  parentNode: el => el.parent, nextSibling: el => el.parent?.children[el.parent.children.indexOf(el) + 1],
});
const word = (text, left, top, width = 20) => ({ text, left, top, width, height: 20, confidence: 90 });
const result = { text: "你好  World!\nNext 行", words: [word("你", 10, 20), word("好", 30, 20),
  word("World!", 70, 20, 120), word("Next", 10, 90, 80), word("行", 105, 90)] };
const source = (width = 400, height = 200) => Object.freeze({ width, height,
  toBlob: callback => callback(new Blob([new Uint8Array([1, 2, 3])], { type: "image/png" })) });

async function mount(t, respond = () => result, mode = "ocr", image = source()) {
  const previous = new Host("button"), root = new Host("root"), frames = new Map();
  const events = [], calls = [];
  let id = 0;
  Object.assign(globalThis, {
    window: Object.assign(new EventTarget(), { devicePixelRatio: 1.6, __IPASTE_DESKTOP__: { os: "windows" }, setTimeout, clearTimeout }),
    document: { activeElement: previous }, HTMLElement: Host,
    ResizeObserver: class { observe() {} disconnect() {} },
    requestAnimationFrame(fn) { frames.set(++id, fn); return id; }, cancelAnimationFrame(id) { frames.delete(id); },
    ipc(cmd, ...args) { calls.push([cmd, ...args]); return respond(cmd, ...args); },
  });
  const current = shallowRef(image);
  const app = renderer.createApp(mode === "pin" ? PinWindow : { render: () => h(Dialog, { mode, image: current.value,
    onClose: () => events.push("close"), onDone: () => events.push("done") }) });
  app.mount(root);
  t.after(() => { app.unmount(); assert.equal(document.activeElement, previous); assert.equal(frames.size, 0); });
  await flush();
  const frame = () => { for (const [id, fn] of [...frames]) { frames.delete(id); fn(); } };
  frame();
  const byClass = cls => root.all(n => n.has(cls))[0];
  const byTag = tag => root.all(n => n.tag === tag)[0];
  const button = label => root.all(n => n.tag === "button" && (n.props["aria-label"] === label || n.label().trim() === label))[0];
  const stage = byClass("ocr-stage");
  // Deliberately non-unit, asymmetric CSS transform on a negative-origin display.
  function pointer(type, x, y, extra = {}) {
    stage.props[`onPointer${type}`]({ type: `pointer${type}`, currentTarget: stage, button: 0, pointerId: 7, isPrimary: true,
      clientX: -234 + (18 + x) * 1.25, clientY: 55 + (18 + y) * 1.5, preventDefault() {}, ...extra });
  }
  return { root, byClass, byTag, button, events, calls, stage, pointer, current, frame };
}

function clickBackdrop(layer) {
  layer.props.onClick({ currentTarget: layer, target: layer, stopPropagation() {} });
}

// The Node renderer has no CSS layout or UA focus ring. Check the actual style
// rules separately from the mounted components and their selection behaviour.
async function styles(filename) {
  const css = compileStyle({ filename, id: "ocr", source: await readFile(filename, "utf8"), scoped: false });
  assert.deepEqual(css.errors, []);
  return css.rawResult.root;
}
function rule(sheet, selector) {
  const blocks = sheet.nodes.filter(node => node.selectors?.includes(selector));
  assert.ok(blocks.length, `Missing ${selector}`);
  return Object.fromEntries(blocks.flatMap(block => block.nodes.map(({ prop, value }) => [prop, value])));
}

const output = await styles("src/capture/outputs/output.css");
const ocr = await styles("src/capture/outputs/ocr.css");

test("only the editor has a gutter and scrim; the standalone panel fills the client area in both themes", () => {
  const overlay = rule(output, ".capture-output");
  assert.equal(overlay.padding, "12px");
  assert.match(overlay.background, /\/ 38%/);
  const host = rule(output, ".capture-output.co-standalone");
  assert.equal(host.padding, "0");
  assert.equal(host.background, "var(--co-panel)");
  const dark = output.nodes.find(node => node.params === "(prefers-color-scheme: dark)");
  assert.match(rule(dark, ".capture-output")["--co-panel"], /--shot-panel/);
  const panel = rule(output, ".capture-output.co-standalone > .co-panel");
  assert.deepEqual([panel.width, panel.height, panel["border-radius"], panel["box-shadow"]], ["100%", "100%", "0", "none"]);
  const shared = rule(ocr, ".co-panel.co-ocr");
  assert.deepEqual([shared.width, shared.height], ["min(980px, 100%)", "min(640px, 100%)"]);
  assert.equal(shared.container, "ocr / size");
});

test("the stacked OCR workspace fits a short high-DPI work area and still permits scrolling below its minimum", () => {
  assert.equal(rule(output, ".co-panel").overflow, "auto");
  const narrow = ocr.nodes.find(node => node.params === "ocr (width < 560px)");
  const workspace = rule(narrow, ".ocr-workspace");
  assert.match(workspace["grid-template"], /\/ minmax\(0, 1fr\)$/);
  const header = parseFloat(rule(output, ".co-icon").height) + 2 * parseFloat(rule(output, ".co-panel header").padding) + 1;
  assert.ok(header + parseFloat(workspace["min-height"]) <= 570 / 1.75);
  const tiny = ocr.nodes.find(node => node.params === "ocr (max-width: 290px)");
  assert.equal(rule(tiny, ".co-ocr footer")["flex-wrap"], "wrap");
});

test("read-only, editing and focused OCR text have no ring but retain selection and image focus", () => {
  const field = rule(ocr, ".ocr-content");
  assert.equal(field["user-select"], "text");
  assert.deepEqual([field.border, field.outline, field["box-shadow"]], ["none", "none", "none"]);
  ocr.walkRules(block => {
    if (!block.selector.includes(".ocr-content")) return;
    block.walkDecls(/^(border|outline|box-shadow)/, decl => assert.match(decl.value, /^(0|none)$/, block.selector));
  });
  const selection = rule(ocr, ".co-ocr .ocr-content::selection");
  assert.ok(selection.background && selection.background !== "transparent");
  assert.equal(selection.color, "var(--co-text)");
  assert.match(rule(ocr, ".ocr-stage:focus-visible").outline, /solid/);
});

test("direct OCR keeps a dismissible outer backdrop", async t => {
  const { byClass, events } = await mount(t);
  assert.ok(!byClass("co-standalone"));
  clickBackdrop(byClass("capture-output"));
  assert.deepEqual(events, ["close"]);
});

test("pin OCR replaces the pin while resizing, reuses its pixels and restores it on close or copy", async t => {
  let position, size;
  const workArea = { position: { x: -2048, y: 0 }, size: { width: 2048, height: 1440 } };
  globalThis.pinWindow = {
    label: "capture-pin-1", monitor: { workArea, scaleFactor: 1.6 }, listen: () => () => {},
    outerPosition: () => position, innerSize: () => size,
    setPosition(value) { position = value; }, setSize(value) { size = value; },
  };
  globalThis.createImageBitmap = async () => ({ ...source(), close() {} });
  t.after(() => { delete globalThis.pinWindow; delete globalThis.createImageBitmap; });
  const { byClass, byTag, button, frame, calls } = await mount(t, async (cmd, args) => {
    if (cmd === "place_capture_pin") {
      const [x, y] = args.anchor.position;
      await pinWindow.setPosition({ x, y });
      return pinWindow.setSize({ width: args.width, height: args.height });
    }
    if (cmd === "capture_pin_info") return { index: 0, rgba: null };
    if (cmd === "take_capture_pin") return Uint8Array.of(1, 2, 3).buffer;
    if (cmd === "recognize_capture_text") return result;
    assert.ok(["capture_pin_action", "copy_clip"].includes(cmd));
  }, "pin");
  const pin = byTag("canvas"), original = { position, size };
  pin.toBlob = source().toBlob;
  const resizing = Promise.withResolvers();
  const resizes = [];
  globalThis.pinWindow.setSize = async value => {
    await resizing.promise;
    size = value;
    resizes.push({ position, size });
  };
  await button("提取文字").click();
  assert.ok(byClass("ocr-window"));
  assert.equal(pin.style.display, "none");
  assert.equal(byClass("pin-tools"), undefined);
  assert.equal(byClass("ocr-workspace"), undefined);
  resizing.resolve();
  await flush();
  frame();
  const ocrFrame = { position, size };
  assert.equal(byClass("co-standalone"), byClass("capture-output"));
  assert.equal(byClass("ocr-source").all(n => n.tag === "canvas")[0].draws[0][0], pin);
  assert.equal(byTag("textarea").value, result.text);
  clickBackdrop(byClass("capture-output"));
  await flush();
  await button("关闭").click();
  assert.deepEqual({ position, size }, original);
  assert.notEqual(pin.style.display, "none");

  await button("更多操作").click();
  byTag("input").props.onInput({ target: { valueAsNumber: 35 } });
  resizes.length = 0;
  await button("提取文字").click();
  assert.deepEqual(resizes, [ocrFrame], "the menu should switch directly to the same centered OCR window");
  const field = byTag("textarea");
  field.setSelectionRange(4, 10, "forward");
  field.props.onSelect();
  await nextTick();
  assert.ok(byClass("ocr-mark"));
  await button("复制所选").click();
  assert.deepEqual(calls.filter(([cmd]) => cmd === "copy_clip"), [["copy_clip", { clipType: "text", text: "World!" }]]);
  assert.deepEqual({ position, size }, original);
  assert.equal(byClass("capture-output"), undefined);
  assert.ok(byClass("pin-tools"));
  assert.equal(byTag("canvas"), pin);
  assert.equal(pin.props.style.opacity, 0.35);
  assert.deepEqual([pin.width, pin.height], [400, 200]);
});

test("click, partial forwards/reverse drag, grips and native text selection stay linked under HUD zoom", async t => {
  const { byTag, byClass, button, stage, pointer, calls, current } = await mount(t);
  const field = byTag("textarea"), canvas = byTag("canvas");
  assert.equal(document.activeElement, field);
  assert.equal(field.props.readonly, true);
  assert.equal(calls[0][0], "recognize_capture_text");
  assert.deepEqual([...new Uint8Array(calls[0][1])], [1, 2, 3]);
  assert.deepEqual(canvas.draws[0], [current.value, 0, 0, 400, 200, 18, 18, 400, 200]);
  const selected = () => field.value.slice(field.selectionStart, field.selectionEnd);
  pointer("down", 112, 30); pointer("up", 112, 30);
  await nextTick();
  assert.equal(stage.captured, 7);
  assert.equal(selected(), "World!");
  assert.match(byClass("ocr-mark").props.d, /^M88 38h120/);
  assert.ok(button("复制所选") && button("复制全部"));
  pointer("down", 190, 44); pointer("move", 119, 30); pointer("up", 119, 30);
  assert.equal(selected(), "Wor");
  pointer("down", 76, 30); pointer("move", 45, 99); pointer("up", 45, 99);
  assert.equal(selected(), "World!\nNe");
  pointer("down", 123, 30); pointer("up", 33, 30);
  assert.equal(selected(), "好  Wor");
  assert.equal(field.selectionDirection, "backward");
  field.setSelectionRange(5, 7, "forward");
  field.props.onSelectionchange();
  await nextTick();
  assert.match(byClass("ocr-mark").props.d, /^M108 38h40/);
  assert.equal(canvas.draws.length, 1);
  await button("全选").click();
  assert.equal(selected(), result.text);
  assert.equal(button("复制所选"), undefined);
  pointer("down", 275, 160); pointer("up", 275, 160);
  await nextTick();
  assert.equal(byClass("ocr-mark"), undefined);
});

test("copy uses the native text command once, retains selection on failure and permits explicit copy all", async t => {
  const pending = Promise.withResolvers();
  let copies = 0;
  const { byTag, root, events, calls, button } = await mount(t, cmd => cmd === "recognize_capture_text" ? result : ++copies === 1 ? pending.promise : undefined);
  const field = byTag("textarea");
  field.setSelectionRange(1, 13, "forward");
  field.props.onSelect();
  await nextTick();
  let prevented = false;
  field.props.onCopy({ preventDefault() { prevented = true; } });
  field.props.onCopy({ preventDefault() {} });
  await nextTick();
  assert.equal(prevented, true);
  assert.equal(copies, 1);
  assert.equal(button("关闭").props.disabled, true);
  assert.deepEqual(calls[1], ["copy_clip", { clipType: "text", text: "好  World!\nNe" }]);
  pending.reject("WRITE_FAILED");
  await flush();
  assert.match(root.label(), /复制失败/);
  assert.ok(button("复制所选"));
  assert.deepEqual(events, []);
  await button("复制全部").click();
  assert.deepEqual(calls[2], ["copy_clip", { clipType: "text", text: result.text }]);
  assert.deepEqual(events, ["done"]);
});

test("proofreading and restore do not rerun OCR; copy reflects the corrected field", async t => {
  const { byTag, byClass, calls, button, pointer } = await mount(t);
  const field = byTag("textarea");
  field.setSelectionRange(4, 10, "forward");
  field.props.onSelect();
  await button("校对").click();
  assert.equal(field.props.readonly, false);
  assert.equal(document.activeElement, field);
  assert.equal(field.value.slice(field.selectionStart, field.selectionEnd), "World!");
  assert.ok(byClass("ocr-mark"));
  const edit = async (value, caret) => {
    field.value = value;
    field.setSelectionRange(caret, caret, "none");
    field.props.onInput();
    await nextTick();
  };
  await edit("", 0);
  assert.equal(button("复制全部").props.disabled, true);
  await button("还原识别结果").click();
  assert.equal(field.value, result.text);
  await edit(result.text.replace("World!", "Everyone"), 12);
  await button("完成校对").click();
  assert.equal(field.props.readonly, true);
  assert.equal(document.activeElement, field);
  pointer("down", 110, 30); pointer("up", 110, 30);
  await nextTick();
  await button("复制所选").click();
  assert.equal(calls.length, 2);
  assert.equal(calls[1][1].text, "Everyone");
});

test("loading, native errors and empty results support retry; no positions still allows editing and copying", async t => {
  const pending = Promise.withResolvers();
  const outcomes = [pending.promise, { code: "models_missing" }, { code: "models_incomplete" },
    { message: "OCR_UNSUPPORTED" }, "unknown", { text: " \n\t" }, { text: "甲\r\n乙" }];
  const { root, byTag, byClass, button, calls, events } = await mount(t, cmd => {
    if (cmd !== "recognize_capture_text") return;
    const outcome = outcomes.shift();
    if (outcome instanceof Promise || outcome.text) return outcome;
    throw outcome;
  });
  assert.match(root.label(), /正在识别/);
  assert.ok(byTag("canvas"));
  assert.equal(button("重试"), undefined);
  pending.reject("failure");
  await flush();
  for (const message of [/识别失败/, /下载离线/, /修复离线/, /不支持/, /识别失败/, /未识别到文字/]) {
    assert.match(root.label(), message);
    assert.equal(byTag("textarea"), undefined);
    await button("重试").click();
  }
  const field = byTag("textarea");
  assert.equal(field.value, "甲\n乙");
  await button("全选").click();
  assert.equal(byClass("ocr-mark"), undefined);
  await button("校对").click();
  assert.equal(field.props.readonly, false);
  await button("复制全部").click();
  assert.deepEqual(calls.at(-1), ["copy_clip", { clipType: "text", text: "甲\n乙" }]);
  assert.deepEqual(events, ["done"]);
});

test("late results cannot overwrite a new capture; Tab and Escape stay in the modal", async t => {
  const pending = Promise.withResolvers();
  let scans = 0;
  const { current, byClass, byTag, button, events } = await mount(t, () => ++scans === 1 ? pending.promise : result);
  current.value = source(200, 200);
  await flush();
  pending.resolve({ text: "stale", words: [] });
  await flush();
  assert.equal(byTag("textarea").value, result.text);
  const key = (key, isComposing = false) => byClass("capture-output").props.onKeydown({ key, isComposing, stopPropagation() {}, preventDefault() {} });
  button("复制全部").focus();
  key("Tab");
  assert.equal(document.activeElement, button("关闭"));
  key("Escape", true);
  assert.deepEqual(events, []);
  key("Escape");
  assert.deepEqual(events, ["close"]);
});

test("an oversized pin paints only its viewport, zooms at the pointer and reveals text selections", async t => {
  const picture = source(8000, 4000);
  const { stage, byTag, byClass, button, frame } = await mount(t, () => ({ text: "AB", words: [word("A", 10, 30), word("B", 7950, 3920)] }), "ocr", picture);
  const canvas = byTag("canvas"), field = byTag("textarea");
  assert.deepEqual([canvas.width, canvas.height], [872, 566]);
  assert.equal(canvas.draws[0][0], picture);
  assert.equal(byClass("ocr-percent").label(), "10%");
  await byClass("ocr-percent").click();
  frame();
  assert.deepEqual(canvas.draws.at(-1).slice(1), [3564, 1764, 872, 472, 0, 0, 436, 236]);
  field.setSelectionRange(1, 2, "forward");
  field.props.onSelect();
  await nextTick();
  frame();
  assert.ok(byClass("ocr-mark"));
  assert.ok(canvas.draws.at(-1)[1] > 7000);
  await button("适应窗口").click();
  frame();
  stage.props.onWheel({ preventDefault() {}, deltaX: 0, deltaY: -200, deltaMode: 0, clientX: -234 + 18 * 1.25, clientY: 55 + 18 * 1.5 });
  await nextTick();
  frame();
  assert.equal(byClass("ocr-percent").label(), "15%");
  assert.deepEqual(canvas.draws.at(-1).slice(5, 7), [18, 18]);
  const keys = [];
  for (const key of ["+", "-", "0", "ArrowRight"]) stage.props.onKeydown({ key, preventDefault() { keys.push(key); } });
  assert.deepEqual(keys, ["ArrowRight"]);
  assert.deepEqual([picture.width, picture.height], [8000, 4000]);
});

test("a small image is enlarged and thousands of positions do not create thousands of nodes", async t => {
  const words = Array.from({ length: 4000 }, (_, i) => word("a", i % 80, Math.floor(i / 80), 1));
  const { root, byClass, button, byTag } = await mount(t, () => ({ text: "a".repeat(4000), words }), "ocr", source(80, 60));
  assert.equal(byClass("ocr-percent").label(), "300%");
  assert.ok(root.all(() => true).length < 100);
  await button("全选").click();
  assert.ok(byClass("ocr-mark"));
  assert.equal(byTag("canvas").draws.length, 1);
  assert.ok(root.all(() => true).length < 100);
});

test("long captures open at readable width, fit on demand and scroll both panes to the active end", async t => {
  const picture = source(800, 12000);
  const text = "首行\n" + "内容\n".repeat(200) + "末行";
  const words = [word("首行", 0, 0, 160), word("末行", 0, 11960, 160)];
  const { byTag, byClass, button, frame, pointer } = await mount(t, () => ({ text, words }), "ocr", picture);
  const canvas = byTag("canvas"), field = byTag("textarea");
  assert.equal(byClass("ocr-percent").label(), "100%");
  assert.deepEqual(canvas.draws[0].slice(1, 5), [0, 0, 800, 436]);
  field.setSelectionRange(text.length - 2, text.length, "forward");
  field.props.onSelectionchange();
  await nextTick();
  frame();
  assert.ok(canvas.draws.at(-1)[2] > 11000);
  assert.ok(byClass("ocr-mark"));
  // The hidden mirror measures its caret in transformed client coordinates.
  field.setSelectionRange(0, 0, "none");
  field.props.onSelect();
  await nextTick();
  const mirror = byClass("ocr-measure");
  field.scrollHeight = 1400;
  field.scrollTop = 0;
  mirror.firstChild = {};
  document.createRange = () => ({
    setStart(node, offset) { assert.equal(node, mirror.firstChild); assert.equal(offset, text.length - 1); },
    collapse() {}, getBoundingClientRect: () => ({ top: 55 + 1000 * 1.5 }),
  });
  pointer("down", 35, 185); pointer("up", 35, 185);
  assert.equal(field.scrollTop, 882);
  assert.equal(field.value.slice(field.selectionStart, field.selectionEnd), "末行");
  await button("适应窗口").click();
  frame();
  assert.equal(canvas.draws.at(-1)[4], picture.height);
  await button("全选").click();
  pointer("down", 195, 199.5); pointer("up", 195, 199.5);
  assert.equal(field.value.slice(field.selectionStart, field.selectionEnd), "末行", "handles must not cover a tiny line");
});

for (const mode of ["category", "document"]) {
  test(`${mode} still uses the destination picker and PNG save, never OCR`, async t => {
    const { calls, byTag, root, events } = await mount(t, cmd => {
      if (cmd === "list_categories") return [{ id: "work", name: "工作" }];
      if (cmd === "doc_list") return [{ id: "work", title: "工作", updated: 0 }];
      if (cmd === "doc_folders") return [];
    }, mode);
    assert.equal(byTag("textarea"), undefined);
    assert.equal(byTag("canvas"), undefined);
    await root.all(n => n.has("co-primary"))[0].click();
    assert.equal(calls.some(([cmd]) => cmd === "recognize_capture_text"), false);
    const [cmd, bytes, options] = calls.at(-1);
    assert.equal(cmd, mode === "category" ? "save_capture_category" : "insert_capture_document");
    assert.deepEqual([...new Uint8Array(bytes)], [1, 2, 3]);
    assert.equal(options.headers["x-ipaste-target"], "work");
    assert.deepEqual(events, ["done"]);
  });
}
