import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import test from "node:test";
import { compileScript, parse } from "@vue/compiler-sfc";
import { build } from "esbuild";

// Run the actual Vue components in memory; the only IPC is the injected stub.
const require = createRequire(import.meta.url);
const { createRenderer, h, markRaw, reactive } = require("vue");
const bundle = await build({
  entryPoints: ["src/capture/studio/ClipboardImages.vue"], bundle: true, platform: "node", format: "cjs",
  write: false, packages: "external",
  plugins: [{ name: "clipboard-picker", setup(builder) {
    builder.onResolve({ filter: /\/i18n\/language$/ }, () => ({ path: "locale", namespace: "stub" }));
    builder.onLoad({ filter: /.*/, namespace: "stub" }, () => ({ contents: 'export const currentLanguage = { value: "zh-CN" }' }));
    builder.onLoad({ filter: /\.vue$/ }, async ({ path: filename }) => {
      const { descriptor } = parse(await readFile(filename, "utf8"), { filename });
      const { content } = compileScript(descriptor, { id: filename, inlineTemplate: true });
      return { contents: content, loader: "ts", resolveDir: path.dirname(filename) };
    });
  } }],
});
const compile = new Function("require", "module", bundle.outputFiles[0].text);
const flush = () => new Promise(resolve => setImmediate(resolve));
const png = () => Uint8Array.of(0x89, 0x50, 0x4e, 0x47).buffer;
const batch = 128 * 1024 * 1024;

class Element {
  props = {};
  dataset = {};
  children = [];
  constructor(tag) { this.tag = tag; markRaw(this); }
  focus() { document.activeElement = this; }
  closest(selector) { return this.props.class === selector.slice(1) ? this : this.parent?.closest(selector); }
  find(predicate) {
    if (predicate(this)) return this;
    for (const child of this.children) {
      const found = child.find(predicate);
      if (found) return found;
    }
  }
  async click() {
    assert.ok(!this.props.disabled, "cannot click a disabled control");
    this.props.onClick({ target: this, currentTarget: this, stopPropagation() {} });
    await flush();
  }
}
function remove(el) {
  if (el.parent) el.parent.children.splice(el.parent.children.indexOf(el), 1);
  el.parent = undefined;
}
const renderer = createRenderer({
  createElement: tag => new Element(tag), createText: () => new Element(), createComment: () => new Element(),
  setText(el, text) { el.text = text; }, setElementText(el, text) { el.text = text; },
  patchProp(el, key, _, value) { el.props[key] = value; if (key === "data-id") el.dataset.id = value; },
  insert(el, parent, anchor) {
    remove(el);
    el.parent = parent;
    const i = parent.children.indexOf(anchor);
    parent.children.splice(i < 0 ? parent.children.length : i, 0, el);
  },
  remove, parentNode: el => el.parent, nextSibling: el => el.parent?.children[el.parent.children.indexOf(el) + 1],
});

function mount(t, { list = () => [], read = png, remaining = 3 } = {}) {
  const calls = [], adds = [], urls = new Set();
  const props = reactive({ remaining, busy: false });
  const module = { exports: {} };
  async function invoke(command, args) {
    calls.push({ command, ...args });
    if (command === "capture_clipboard_images") return list(args.limit);
    assert.equal(command, "capture_clipboard_image");
    return read(args);
  }
  compile(name => name === "@tauri-apps/api/core" ? { invoke } : require(name), module);
  let observer, sequence = 0;
  globalThis.document = {};
  globalThis.IntersectionObserver = class {
    nodes = new Set();
    constructor(cb) { this.cb = cb; observer = this; }
    observe(el) { this.nodes.add(el); }
    unobserve(el) { this.nodes.delete(el); }
    takeRecords() { return []; }
    disconnect() { this.nodes.clear(); }
  };
  t.mock.method(URL, "createObjectURL", () => { const url = `blob:${++sequence}`; urls.add(url); return url; });
  t.mock.method(URL, "revokeObjectURL", url => assert.ok(urls.delete(url)));
  const screen = new Element("div");
  screen.props.class = "dialog-screen";
  const sidebar = new Element("div");
  sidebar.parent = screen;
  screen.children.push(sidebar);
  const app = renderer.createApp({ render: () => h(module.exports.default, { ...props, onAdd: blobs => adds.push(blobs) }) });
  app.mount(sidebar);
  t.after(() => {
    app.unmount();
    delete globalThis.document;
    delete globalThis.IntersectionObserver;
    assert.equal(urls.size, 0);
  });
  async function show(...ids) {
    observer.cb([...observer.nodes].map(target => ({ target, isIntersecting: ids.includes(target.dataset.id) })));
    await flush();
  }
  const named = label => screen.find(el => el.tag === "button" && el.props["aria-label"] === label);
  const tile = id => screen.find(el => el.dataset.id === id);
  const range = count => screen.find(el => el.text === `${count} 条`);
  const layer = () => screen.find(el => el.props.class === "clipboard-layer");
  const trigger = named("从剪贴板选择图片");
  return { calls, adds, props, show, named, tile, range, layer, trigger, screen, urls };
}

test("idle and disabled trigger read nothing; empty ranges only show the range picker on the current monitor", async t => {
  const { calls, props, trigger, screen, range, layer } = mount(t, { remaining: 0 });
  assert.ok(trigger.props.disabled);
  props.remaining = 2;
  props.busy = true;
  await flush();
  assert.ok(trigger.props.disabled);
  props.busy = false;
  await flush();
  assert.equal(calls.length, 0);
  await trigger.click();
  assert.equal(layer().parent, screen);
  for (const n of [20, 30, 50, 100]) {
    if (n !== 20) await range(n).click();
    assert.ok(range(n).props["aria-pressed"]);
    assert.equal(screen.find(el => el.props.class === "images" || el.tag === "img" || el.tag === "footer"), undefined);
  }
  await layer().click();
  assert.equal(layer(), undefined);
  assert.equal(document.activeElement, trigger);
  await trigger.click();
  assert.deepEqual(calls, [20, 30, 50, 100, 20].map(limit => ({ command: "capture_clipboard_images", limit })));
});

test("out-of-order range results cannot restore stale IDs; overlapping selections and previews survive expansion", async t => {
  const stale = Promise.withResolvers();
  const { trigger, range, show, calls, tile, urls } = mount(t, {
    list: count => ({ 20: ["a"], 30: stale.promise, 50: ["a", "b"], 100: ["c"] })[count],
  });
  await trigger.click();
  await show("a");
  await tile("a").click();
  await range(30).click();
  await range(50).click();
  stale.resolve(["expired"]);
  await show("a", "b");
  assert.equal(tile("expired"), undefined);
  assert.equal(tile("a").props["aria-pressed"], true);
  assert.deepEqual(calls.filter(c => c.thumbnail).map(c => [c.limit, c.id]), [[20, "a"], [50, "b"]]);
  await range(100).click();
  assert.equal(urls.size, 0);
  assert.ok(!tile("c").props["aria-pressed"]);
});

test("only visible previews run, two at a time; scrolling skips queued items and closing invalidates late work", async t => {
  const pending = [];
  const { trigger, show, calls, urls, layer } = mount(t, {
    list: () => Array.from({ length: 100 }, (_, i) => String(i)),
    read() { const result = Promise.withResolvers(); pending.push(result); return result.promise; },
  });
  await trigger.click();
  assert.equal(calls.length, 1);
  await show("1", "2", "3", "4");
  assert.deepEqual(calls.slice(1).map(c => c.id), ["1", "2"]);
  await show("2", "98", "99");
  pending[0].resolve(png());
  await flush();
  assert.equal(urls.size, 0);
  assert.equal(calls.at(-1).id, "98");
  pending[1].resolve(png());
  await flush();
  assert.equal(calls.at(-1).id, "99");
  assert.equal(urls.size, 1);
  await layer().click();
  pending[2].resolve(png());
  pending[3].resolve(png());
  await flush();
  assert.equal(urls.size, 0);
  assert.equal(calls.length, 5);
});

test("selection order, deselection, remaining slots and sequential original transfers", async t => {
  const first = Promise.withResolvers();
  const { trigger, show, tile, named, adds, calls, layer } = mount(t, {
    remaining: 2, list: () => ["a", "b", "c"],
    read: ({ thumbnail, id }) => thumbnail ? png() : id === "c" ? first.promise : Uint8Array.of(0xff, 0xd8).buffer,
  });
  await trigger.click();
  await show("a", "b", "c");
  await tile("a").click();
  await tile("c").click();
  assert.ok(tile("b").props.disabled);
  await tile("a").click();
  await tile("b").click();
  assert.equal(tile("c").find(el => el.tag === "span").text, "1");
  assert.equal(tile("b").find(el => el.tag === "span").text, "2");
  const originals = () => calls.filter(c => c.thumbnail === false);
  assert.equal(originals().length, 0);
  await named("添加").click();
  assert.deepEqual(originals().map(c => c.id), ["c"]);
  first.resolve(png());
  await flush();
  assert.deepEqual(originals().map(c => [c.id, c.maxBytes]), [["c", batch], ["b", batch - 4]]);
  assert.deepEqual(adds.map(blobs => blobs.map(b => [b.type, b.size])), [[["image/png", 4], ["image/jpeg", 2]]]);
  assert.equal(layer(), undefined);
});

test("over-budget import is atomic, stops before later reads and allows changing the selection", async t => {
  const { trigger, show, tile, named, adds, calls, screen } = mount(t, {
    list: () => ["a", "b", "c"],
    read({ id, thumbnail }) {
      if (!thumbnail && id === "b") throw "CAPTURE_CLIPBOARD_TOO_LARGE";
      return png();
    },
  });
  await trigger.click();
  await show("a", "b", "c");
  for (const id of ["a", "b", "c"]) await tile(id).click();
  await named("添加").click();
  assert.deepEqual(calls.filter(c => c.thumbnail === false).map(c => c.id), ["a", "b"]);
  assert.ok(screen.find(el => el.props.role === "alert"));
  assert.equal(adds.length, 0);
  await tile("b").click();
  await named("添加").click();
  assert.equal(adds[0].length, 2);
});

test("escape during an import stays local and cancels the rest of the batch", async t => {
  const pending = Promise.withResolvers();
  const { trigger, show, tile, named, calls, adds, layer } = mount(t, {
    list: () => ["a", "b"], read: args => args.thumbnail ? png() : pending.promise,
  });
  await trigger.click();
  await show("a", "b");
  await tile("a").click();
  await tile("b").click();
  await named("添加").click();
  let stopped = false;
  layer().props.onKeydown({ key: "Escape", stopPropagation() { stopped = true; }, preventDefault() {} });
  assert.ok(stopped);
  await flush();
  pending.resolve(png());
  await flush();
  assert.equal(layer(), undefined);
  assert.equal(adds.length, 0);
  assert.equal(calls.filter(c => c.thumbnail === false).length, 1);
});

test("scrolling through 100 images keeps a bounded URL cache and releases it when Studio becomes busy", async t => {
  const ids = Array.from({ length: 100 }, (_, i) => `p${i}`);
  const { trigger, range, props, show, urls, calls, layer } = mount(t, { list: n => ids.slice(0, n) });
  await trigger.click();
  await range(100).click();
  for (let start = 0; start < ids.length; start += 10) {
    await show(...ids.slice(start, start + 10));
    assert.ok(urls.size <= 24);
  }
  assert.equal(calls.filter(c => c.thumbnail).length, 100);
  await show("p99", "p98");
  assert.equal(calls.filter(c => c.thumbnail).length, 100);
  props.busy = true;
  await flush();
  assert.equal(layer(), undefined);
  assert.equal(urls.size, 0);
});

test("failed thumbnails disappear, and a missing original never commits a partial batch", async t => {
  const { trigger, show, tile, named, adds, calls, screen } = mount(t, {
    list: () => ["missing", "a", "b"],
    read({ thumbnail, id }) {
      if (id === "missing" || (!thumbnail && id === "b")) throw new Error("unavailable");
      return png();
    },
  });
  await trigger.click();
  await show("missing", "a", "b");
  assert.equal(tile("missing"), undefined);
  await tile("a").click();
  await tile("b").click();
  await named("添加").click();
  assert.ok(screen.find(el => el.props.role === "alert"));
  assert.equal(tile("b"), undefined);
  assert.equal(adds.length, 0);
  assert.equal(calls.filter(c => c.thumbnail === false).length, 2);
  assert.ok(tile("a").props["aria-pressed"]);
});
