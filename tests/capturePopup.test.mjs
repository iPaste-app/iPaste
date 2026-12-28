import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test } from "node:test";
import { compileScript, compileStyle, parse } from "@vue/compiler-sfc";
import { build } from "esbuild";
import { createRenderer, h, markRaw, nextTick, shallowReactive } from "vue";
import { nextItem, toolColumns } from "../src/capture/popup/layout.ts";

// Real toolbar, menus and layout logic. Only synthetic display metrics, preferences and tooltip state.
const bundle = await build({
  entryPoints: ["src/capture/EditorToolbar.vue"], write: false, bundle: true, platform: "node", format: "cjs", packages: "external",
  plugins: [{ name: "popup", setup(builder) {
    builder.onResolve({ filter: /\/(i18n\/language|lib\/tooltips)$/ }, ({ path }) => ({ path, namespace: "stub" }));
    builder.onLoad({ filter: /.*/, namespace: "stub" }, ({ path }) => ({ contents: path.endsWith("i18n/language")
      ? 'export const currentLanguage = { value: "en" }'
      : 'export function dismissTooltipWithin(el) { if (el?.contains(document.hint)) document.hint = null; }' }));
    builder.onLoad({ filter: /\.vue$/ }, ({ path: filename }) => {
      const { descriptor } = parse(readFileSync(filename, "utf8"), { filename });
      for (const { content } of descriptor.styles) {
        assert.deepEqual(compileStyle({ source: content, filename, id: "popup", scoped: true }).errors, []);
      }
      return { contents: compileScript(descriptor, { id: filename, inlineTemplate: true }).content, loader: "ts" };
    });
  } }],
});
const mod = { exports: {} };
new Function("require", "module", bundle.outputFiles[0].text)(createRequire(import.meta.url), mod);
const Toolbar = mod.exports.default;

class Host {
  props = {};
  children = [];
  constructor(tag) { this.tag = tag; markRaw(this); }
  get name() { return this.props["aria-label"]; }
  has(cls) { return this.props.class?.split(" ").includes(cls); }
  all(match) { return [...(match(this) ? [this] : []), ...this.children.flatMap(el => el.all(match))]; }
  contains(el) { return !!el && (el === this || this.contains(el.parent)); }
  closest(selector) {
    if (selector === "[aria-expanded]" && this.props["aria-expanded"] != null) return this;
    return this.parent?.closest(selector);
  }
  focus() {
    document.activeElement = this;
    if (this.props["data-tooltip"]) document.hint = this;
  }
  scrollTop = 0;
  get clientHeight() { return this.children[0]?.has("tool-palette") ? 56 : 146; }
  get offsetParent() { return this.parent?.parent; }
  get offsetTop() {
    const buttons = this.parent.children.filter(el => el.tag === "button");
    const step = this.parent.has("tool-palette") ? 36 : 32;
    return 6 + Math.floor(buttons.indexOf(this) / this.parent.props.style["--columns"]) * step;
  }
  setPointerCapture() {}
  getBoundingClientRect() { return this.rect ?? { left: 0, top: 0, width: this.offsetWidth, height: this.offsetHeight }; }
  get offsetWidth() {
    if (this.has("dock")) return 600;
    if (this.has("options")) return 584;
    if (this.has("popup")) {
      const menu = this.children[0];
      return menu?.has("tool-palette") ? 10 + menu.props.style["--columns"] * 36 : 190;
    }
    return 24;
  }
  get offsetHeight() {
    if (this.tag === "button") return this.parent?.has("action-list") ? 31 : 34;
    const menu = this.children[0];
    if (menu?.has("tool-palette")) {
      const count = menu.children.filter(el => el.tag === "button").length;
      return 10 + Math.ceil(count / menu.props.style["--columns"]) * 36;
    }
    return this.has("dock") ? 46 : 74;
  }
  get scrollHeight() { return this.children[0]?.has("action-list") ? 450 : this.offsetHeight; }
}
const renderer = createRenderer({
  createElement: tag => new Host(tag), createText: () => new Host(), createComment: () => new Host(),
  setText(el, text) { el.text = text; }, setElementText(el, text) { el.text = text; },
  patchProp(el, key, _, value) { el.props[key] = value; },
  insert(el, parent, anchor) {
    if (el.parent) el.parent.children.splice(el.parent.children.indexOf(el), 1);
    el.parent = parent;
    parent.children.splice(anchor ? parent.children.indexOf(anchor) : parent.children.length, 0, el);
  },
  remove(el) { el.parent.children.splice(el.parent.children.indexOf(el), 1); el.parent = null; },
  parentNode: el => el.parent, nextSibling: el => el.parent?.children[el.parent.children.indexOf(el) + 1],
});

const tools = "More annotation tools", actions = "More actions", all = "All annotation tools";
const event = fields => ({ ...fields, preventDefault() { this.prevented = true; }, stopPropagation() { this.stopped = true; } });
function keyboard(key) {
  const e = Object.assign(new Event("keydown", { cancelable: true }), { key });
  window.dispatchEvent(e);
  return e.defaultPrevented;
}

async function mount(t, { width = 1440, layout, tool = "none", edited = false } = {}) {
  const observers = new Set(), events = [];
  globalThis.window = Object.assign(new EventTarget(), { __IPASTE_DESKTOP__: { os: "windows" } });
  globalThis.document = { hint: null };
  globalThis.ResizeObserver = class {
    constructor(refresh) { this.refresh = refresh; }
    observe() { observers.add(this); }
    disconnect() { observers.delete(this); }
  };
  Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
    getItem: key => key === "ipaste.capture.toolbar.v2" ? JSON.stringify(layout) : null,
  } });
  const props = shallowReactive({ tool, edited, layer: null, state: { undo: false, redo: false, hasSelection: false },
    zoom: 1.5, box: { x: 600, y: 80, width: 360, height: 160 }, monitor: { x: 0, y: 0, width, height: 780 } });
  const root = new Host("root");
  renderer.render(h({ render: () => h(Toolbar, { ...props,
    onTool: key => { props.tool = key; events.push(key); }, onAction: key => events.push(key), onSize: () => events.push("size"),
  }) }), root);
  await nextTick();
  const unmount = () => renderer.render(null, root);
  t.after(() => { unmount(); assert.equal(observers.size, 0); });
  const find = name => root.all(el => el.name === name)[0];
  const byClass = cls => root.all(el => el.has(cls))[0];
  const menu = () => root.all(el => el.props.role === "menu")[0];
  const items = () => menu().all(el => el.tag === "button");
  const dock = byClass("dock");
  async function click(name) {
    const button = find(name);
    assert.ok(button, name);
    const e = event({ target: button, currentTarget: button, button: 0 });
    if (dock.contains(button)) dock.props.onPointerdownCapture(e);
    button.props.onClick(e);
    await nextTick();
  }
  return { props, events, find, click, byClass, menu, items, dock, unmount, resize: () => observers.forEach(o => o.refresh()) };
}

test("palette and command list preserve custom order, switch directly, and leave no detached tooltip", async t => {
  const hidden = key => ({ key, visible: false });
  const { find, click, menu, items, events } = await mount(t, { tool: "bubble", layout: {
    markup: [hidden("measure"), hidden("bubble")], actions: [hidden("size"), hidden("save")],
  } });
  find(tools).focus();
  assert.ok(document.hint);
  await click(tools);
  assert.equal(document.hint, find("Callout"));
  assert.equal(find(tools).props["data-tooltip"], null);
  assert.equal(find(tools).props["aria-controls"], menu().props.id);
  assert.equal(menu().props["aria-labelledby"], find(tools).props.id);
  assert.deepEqual(items().slice(0, 2).map(b => b.name), ["Measure", "Callout"]);
  assert.ok(menu().has("shot-strip"));
  assert.equal(menu().props.style["--columns"], items().length);
  for (const button of items()) {
    assert.equal(button.props.role, "menuitemradio");
    assert.ok(button.has("shot-button"));
    assert.equal(button.props["data-tooltip"], button.name);
    assert.deepEqual(button.children.map(el => el.tag), ["svg"]);
    const svg = button.children.find(el => el.tag === "svg");
    assert.equal(svg.props.viewBox, "0 0 20 20", button.name);
    assert.equal(svg.props.width, 20, button.name);
    assert.equal(svg.props.stroke, "currentColor", button.name);
  }
  assert.deepEqual(items().filter(b => b.has("chosen")).map(b => b.name), ["Callout"]);
  assert.equal(find("Callout").props["aria-checked"], true);
  assert.equal(document.activeElement, find("Callout"));
  await click(actions);
  assert.equal(document.hint, null);
  assert.equal(find(tools).props["aria-expanded"], false);
  assert.equal(find(actions).props["aria-expanded"], true);
  assert.deepEqual(items().slice(0, 2).map(b => b.name), ["Edit bounds", "Save as"]);
  assert.ok(items().every(b => b.props.role === "menuitem" && b.children.some(el => el.tag === "svg") &&
    b.children.some(el => el.tag === "span" && el.text === b.name)));
  await click(actions);
  assert.equal(menu(), undefined);
  assert.equal(document.hint, null);
  assert.equal(find(actions).props["data-tooltip"], actions);
  assert.deepEqual(events, []);
  await click(actions);
  await click("Edit bounds");
  await click(actions);
  await click("Save as");
  await click(tools);
  await click("Callout");
  assert.equal(document.hint, null);
  assert.deepEqual(events, ["size", "save", "none"]);
});

test("color presets apply in place without a dialog, dismiss layer or Escape interception", async t => {
  const { props, find, click, byClass, dock, menu } = await mount(t, { tool: "bubble" });
  props.monitor = { x: 1280, y: 200, width: 1440, height: 800 };
  props.box = { x: 1950, y: 400, width: 350, height: 360 };
  const writes = [];
  props.layer = {
    inspector: { kind: "bubble", style: { color: "#1285ff" }, fields: ["color"], count: 0 },
    setStyle: (...args) => writes.push(args),
  };
  await nextTick();
  const inspector = byClass("options");
  const before = [dock.props.style, inspector.props.style];
  assert.equal(find("Custom color"), undefined);
  assert.equal(find("Hex color"), undefined);
  assert.ok(inspector.contains(find("Blue")));
  assert.equal(find("Blue").props["aria-pressed"], true);
  await click("Red");
  assert.deepEqual(writes, [[{ color: "#f04444" }]]);
  assert.equal(byClass("dismiss"), undefined);
  assert.equal(keyboard("Escape"), false);
  assert.equal(byClass("options"), inspector);
  assert.deepEqual([dock.props.style, inspector.props.style], before);
  await click(actions);
  assert.ok(menu() && !byClass("options"));
});

test("full-screen presets open with a tool from More and can fold without dropping the tool", async t => {
  const { props, find, click, byClass, events } = await mount(t);
  props.box = { ...props.monitor };
  props.layer = {
    inspector: { kind: "bubble", style: { color: "#1285ff" }, fields: ["color"], count: 0 },
    setStyle() {},
  };
  await click(tools);
  await click("Callout");
  const options = byClass("options");
  assert.ok(!options.props.inert && !options.has("folded"));
  assert.equal(find("Hide annotation options").props["aria-controls"], options.props.id);
  assert.equal(byClass("dismiss"), undefined);
  await click("Red");
  await click("Hide annotation options");
  assert.ok(options.props.inert && options.has("folded"));
  assert.equal(byClass("color-panel"), undefined);
  assert.equal(byClass("dismiss"), undefined);
  assert.deepEqual(events, ["bubble"]);
  await click(actions);
  assert.ok(!byClass("popup").props.inert);
  await click(actions);
  assert.ok(byClass("options").props.inert);
  await click("Show annotation options");
  assert.ok(!byClass("options").props.inert);
  props.box = { x: 120, y: 200, width: 720, height: 150 };
  await nextTick();
  assert.ok(!byClass("options").props.inert);
  assert.equal(find("Show annotation options"), undefined);
  assert.equal(find("Hide annotation options"), undefined);
});

test("all-display presets stay on the active screen and survive temporary menus", async t => {
  const { props, click, byClass, dock } = await mount(t);
  props.monitor = { x: 1920, y: 200, width: 1920, height: 1080 };
  props.box = { x: 0, y: 0, width: 3840, height: 1280 };
  await click("Pen");
  const panel = byClass("options");
  assert.ok(!panel.props.inert);
  assert.ok(parseFloat(panel.props.style.left) >= props.monitor.x);
  assert.equal(panel.props.style.transform, "translateY(-100%)");
  assert.equal(parseFloat(panel.props.style.top), parseFloat(dock.props.style.top) - 8);
  await click(actions);
  await click(actions);
  assert.ok(!byClass("options").props.inert);
  await click(actions);
  await click("Show annotation options");
  assert.ok(!byClass("options").props.inert);
});

test("outside presses, context menus, Escape, storage changes and unmount dismiss without executing actions", async t => {
  const { find, menu, click, byClass, events, unmount } = await mount(t);
  await click(actions);
  const outside = event({ button: 0 });
  byClass("dismiss").props.onPointerdown(outside);
  await nextTick();
  assert.ok(outside.stopped && outside.prevented && !menu());
  await click(tools);
  const right = event({ button: 2 });
  byClass("dismiss").props.onPointerdown(right);
  await nextTick();
  const context = event({});
  byClass("dismiss").props.onContextmenu(context);
  await nextTick();
  assert.ok(context.stopped && context.prevented && !menu());
  await click(actions);
  assert.equal(keyboard("Escape"), true);
  await nextTick();
  assert.equal(document.activeElement, find(actions));
  assert.equal(keyboard("Escape"), false);
  assert.equal(menu(), undefined);
  await click(actions);
  window.dispatchEvent(new Event("storage"));
  await nextTick();
  assert.equal(menu(), undefined);
  await click(actions);
  unmount();
  assert.equal(keyboard("Escape"), false);
  assert.deepEqual(events, []);
});

test("narrow menu is keyboard navigable and edited captures filter desktop-only commands", async t => {
  const { find, menu, items, events, click } = await mount(t, { width: 320, edited: true });
  const open = event({ key: "ArrowUp", currentTarget: find(all) });
  find(all).props.onKeydown(open);
  await nextTick();
  assert.ok(open.stopped && open.prevented);
  assert.equal(items().length, 15);
  assert.ok(items().every(el => el.props["data-tooltip"] === el.name && !el.children.some(c => c.text)));
  assert.equal(menu().props.style["--columns"], 8);
  assert.equal(document.activeElement, items().at(-1));
  assert.ok(menu().parent.scrollTop > 0);
  for (const [key, index] of [["Home", 0], ["ArrowRight", 1], ["ArrowDown", 9], ["ArrowUp", 1], ["End", 14]]) {
    const e = event({ key, target: document.activeElement });
    menu().props.onKeydown(e);
    assert.ok(e.prevented && e.stopped);
    assert.equal(document.activeElement, items()[index]);
    const panel = menu().parent, focused = document.activeElement;
    assert.ok(panel.scrollTop <= focused.offsetTop && panel.scrollTop + panel.clientHeight >= focused.offsetTop + focused.offsetHeight);
  }
  await click("Measure");
  assert.deepEqual(events, ["measure"]);
  await click(actions);
  assert.equal(find("Record GIF"), undefined);
  assert.equal(find("Paste into app"), undefined);
  assert.ok(find("Save to category"));
  assert.equal(keyboard("Tab"), false);
  await nextTick();
  assert.equal(document.activeElement, find(actions));
  assert.equal(menu(), undefined);
});

test("trigger offsets use scaled DOM coordinates; switching and restoring the inspector remeasure separate panels", async t => {
  const { click, find, byClass, dock, props, resize } = await mount(t, { tool: "rect" });
  const style = () => byClass("popup").props.style;
  const left = () => parseFloat(style().left);
  const x = parseFloat(dock.props.style.left);
  assert.equal(left(), x + 300 - 292);
  assert.equal(style().maxWidth, "660px");
  dock.rect = { left: 540, width: 900 };
  find(tools).rect = { left: 752, width: 32 };
  await click(tools);
  assert.equal(left(), x + 152 - byClass("popup").offsetWidth / 2);
  find(actions).rect = { left: 1180, width: 40 };
  await click(actions);
  assert.equal(left(), x + 440 - 95);
  props.zoom = 0.75;
  find(actions).rect = { left: 680, width: 20 };
  await nextTick();
  assert.equal(left(), x + 200 - 95);
  find(actions).rect.left += 3;
  resize();
  await nextTick();
  assert.equal(left(), x + 204 - 95);
  await click(actions);
  assert.equal(style().maxWidth, "660px");
  assert.equal(left(), x + 300 - 292);
});

test("menus flip, clamp and scroll inside an offset monitor without intersecting the dock", async t => {
  const { click, find, byClass, dock, props } = await mount(t);
  props.monitor = { x: 1100, y: 240, width: 800, height: 420 };
  props.box = { x: 1120, y: 580, width: 80, height: 75 };
  await nextTick();
  find(tools).rect = { left: 0, width: 36 };
  await click(tools);
  const style = () => byClass("popup").props.style;
  assert.equal(style().left, "1110px");
  assert.equal(style().transform, "translateY(-100%)");
  assert.equal(parseFloat(style().top), parseFloat(dock.props.style.top) - 8);
  assert.equal(parseFloat(style().top) - parseFloat(style().maxHeight), 250);
  props.box = { x: 1820, y: 260, width: 80, height: 90 };
  find(actions).rect = { left: 864, width: 36 };
  await click(actions);
  assert.equal(style().left, "1700px");
  assert.equal(style().transform, undefined);
  assert.equal(parseFloat(style().top), parseFloat(dock.props.style.top) + 46 + 8);
  assert.equal(parseFloat(style().top) + parseFloat(style().maxHeight), 650);
});

test("a dragged dock keeps the trigger anchor and a vanished trigger cannot strand its overlay", async t => {
  const { click, find, byClass, dock, props, menu } = await mount(t, { width: 500, layout: {
    markup: ["none", "select", "rect", "ellipse", "arrow", "pen", "highlight", "text", "number", "mosaic",
      "line", "magnify", "spotlight", "bubble", "measure"].map(key => ({ key, visible: true })),
  } });
  await click(tools);
  props.monitor = { ...props.monitor, width: 1440 };
  await nextTick();
  assert.equal(find(tools), undefined);
  assert.equal(menu(), undefined);
  assert.equal(byClass("dismiss"), undefined);
  const grip = find("Move toolbar"), before = parseFloat(dock.props.style.left);
  grip.props.onPointerdown({ currentTarget: grip, pointerId: 1, button: 0, clientX: 600, clientY: 400 });
  grip.props.onPointermove({ clientX: 750, clientY: 400 });
  grip.props.onLostpointercapture();
  await nextTick();
  assert.equal(parseFloat(dock.props.style.left), before + 100);
  find(actions).rect = { left: 432, width: 36 };
  await click(actions);
  assert.equal(parseFloat(byClass("popup").props.style.left), before + 100 + 300 - 95);
  window.dispatchEvent(new Event("blur"));
  await nextTick();
  assert.equal(menu(), undefined);
});

test("all palette sizes balance rows, keep keyboard moves in range and leave Enter/Space to native buttons", () => {
  for (const width of [240, 280, 320, 360, 768, 1440]) {
    for (let n = 1; n <= 15; n++) {
      const columns = toolColumns(n, width);
      assert.ok(columns >= 1 && columns <= n);
      assert.ok(12 + columns * 34 + (columns - 1) * 2 <= Math.min(width - 22, 360));
      for (let i = 0; i < n; i++) {
        for (const key of ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"]) {
          const next = nextItem(key, i, n, columns);
          assert.ok(next >= 0 && next < n);
        }
        assert.equal(nextItem("Enter", i, n, columns), undefined);
        assert.equal(nextItem(" ", i, n, columns), undefined);
      }
    }
  }
});
