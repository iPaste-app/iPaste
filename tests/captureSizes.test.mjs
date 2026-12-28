import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test } from "node:test";
import { compileScript, compileStyle, parse } from "@vue/compiler-sfc";
import { build } from "esbuild";
import { createRenderer, effectScope, h, markRaw, nextTick, proxyRefs } from "vue";
import { frame } from "../src/capture/annotations/geometry.ts";
import { markerPresets } from "../src/capture/annotations/markers.ts";
import { limits } from "../src/capture/annotations/styles.ts";
import { useEditor } from "../src/capture/annotations/useEditor.ts";

// Compile the inspector and its real controls in memory. No native host or image source.
const bundle = await build({
  entryPoints: ["src/capture/annotations/AnnotationOptions.vue"], write: false, bundle: true,
  platform: "node", format: "cjs", packages: "external",
  plugins: [{ name: "inspector", setup(builder) {
    builder.onResolve({ filter: /\/i18n\/language$/ }, () => ({ path: "language", namespace: "stub" }));
    builder.onLoad({ filter: /.*/, namespace: "stub" }, () => ({ contents: 'export const currentLanguage = { value: "en" }' }));
    builder.onLoad({ filter: /\.vue$/ }, ({ path: filename }) => {
      const { descriptor } = parse(readFileSync(filename, "utf8"), { filename });
      return { contents: compileScript(descriptor, { id: filename, inlineTemplate: true }).content, loader: "ts" };
    });
  } }],
});
const mod = { exports: {} };
new Function("require", "module", bundle.outputFiles[0].text)(createRequire(import.meta.url), mod);
const Options = mod.exports.default;

Object.defineProperty(globalThis, "localStorage", { configurable: true, value: { getItem: () => null, setItem() {} } });
globalThis.window = new EventTarget();
globalThis.ResizeObserver = class { observe() {} disconnect() {} };
globalThis.document = { createElement: () => ({ getContext: () => ({ measureText: text => ({ width: text.length * 10 }) }) }) };

const node = tag => markRaw({ tag, props: {}, children: [] });
const renderer = createRenderer({
  createElement: node, createText: () => node(), createComment: () => node(),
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
const findAll = (root, match) => [...(match(root) ? [root] : []), ...root.children.flatMap(el => findAll(el, match))];
const label = el => el.props["aria-label"];
const pressed = el => el.props["aria-pressed"];
const fontSizes = { S: 24, M: 32, L: 48, XL: 64 };
const amount = el => label(el).startsWith("Font size ")
  ? fontSizes[label(el).slice("Font size ".length)]
  : Number(label(el).match(/(\d+(?:\.\d+)?)(?:px|%|×)$/)[1]);

function mount(t, tool = "select") {
  const scope = effectScope();
  const editor = scope.run(() => useEditor({ tool, source: {}, scale: 1, bounds: { x: 0, y: 0, width: 640, height: 480 } }, () => {}));
  const layer = proxyRefs(editor.api), root = node("root");
  renderer.render(h(Options, { layer, tool }), root);
  t.after(() => { renderer.render(null, root); scope.stop(); });
  const groups = () => findAll(root, el => el.props.class?.split(" ").includes("size-presets"));
  const buttons = name => findAll(groups().find(g => label(g) === name), el => el.tag === "button");
  const inputs = () => findAll(root, el => el.tag === "input");
  const colors = () => findAll(root, el => el.props.class === "palette").flatMap(g => g.children.filter(el => el.tag === "button"));
  async function click(name) {
    const [button] = findAll(root, el => el.tag === "button" && label(el) === name);
    assert.ok(button, name);
    button.props.onClick();
    await nextTick();
  }
  function check(name, value) {
    const choices = buttons(name);
    assert.deepEqual(choices.filter(pressed).map(amount), choices.map(amount).includes(value) ? [value] : []);
  }
  async function select(...marks) {
    const items = marks.map(([kind, patch], index) => ({
      id: index + 1, kind, style: { ...editor.prefs.get(kind), ...patch }, frame: frame({ x: 120, y: 90 }, 80, 40),
      ...(["text", "bubble"].includes(kind) ? { text: "Ab" } : kind === "number" ? { value: 42 } : {}),
    }));
    editor.history.commit({ items, selected: items.map(m => m.id) });
    await nextTick();
    return items;
  }
  return { ...editor, layer, groups, buttons, inputs, colors, click, check, select };
}

const width = "Stroke width", font = "Font size", block = "Block size", blur = "Blur strength";
const opacity = "Opacity", zoom = "Magnification";
const tools = {
  rect: width, ellipse: width, line: width, arrow: width, pen: width, highlight: width,
  magnify: width, spotlight: width, measure: width, text: font, number: font, bubble: font, mosaic: block,
};

test("all drawing tools expose increasing, in-range visual choices only for their active size fields", async t => {
  for (const [tool, name] of Object.entries(tools)) {
    const { layer, groups, buttons, inputs, colors, check, click, history } = mount(t, tool);
    const extra = ["rect", "ellipse", "highlight"].includes(tool) ? [opacity] : tool === "magnify" ? [zoom] : [];
    assert.deepEqual(groups().map(label), [name, ...extra], tool);
    assert.deepEqual(inputs().map(label), tool === "number" ? ["Number"] : [], tool);
    if (tool === "number") assert.equal(inputs()[0].props.value, 1);
    assert.equal(colors().length, tool === "mosaic" ? 0 : tool === "highlight" ? 6 : 8);
    if (colors().length) assert.equal(colors().filter(pressed).length, 1, tool);
    const field = name === width ? "width" : name === font ? "fontSize" : "blockSize";
    const [min, max] = limits[field];
    const value = layer.inspector.style[field];
    const choices = buttons(name);
    assert.ok(choices.length >= 4 && choices.some(pressed), tool);
    if (name === font) {
      assert.deepEqual(choices.map(amount), Object.values(fontSizes));
      assert.equal(value, tool === "text" ? fontSizes.L : fontSizes.M);
    }
    if (name === width) assert.equal(choices.length, 5);
    if (tool === "pen") {
      assert.equal(value, 3);
      assert.equal(pressed(choices[2]), true);
    }
    let last = min - 1, lastPreview = 0;
    for (const button of choices) {
      const size = amount(button), sample = button.children[0];
      assert.ok(size > last && size <= max, tool);
      assert.equal(button.props["data-tooltip"], label(button));
      if (name === font) {
        assert.equal(label(button), `${font} ${sample.text}`);
        assert.equal(sample.props.style?.["--size"], undefined);
      } else {
        if (name === width) assert.equal(sample.props.class, "dot");
        const preview = parseFloat(sample.props.style["--size"]);
        assert.ok(preview > lastPreview, tool);
        lastPreview = preview;
      }
      last = size;
    }
    check(name, value);
    await click(label(choices.at(-1)));
    check(name, last);
    assert.equal(history.change.value.undo, false);
  }
});

test("color, transparency and magnification use direct choices with explicit units", async t => {
  const { select, click, check, layer, colors, buttons } = mount(t);
  await select(["rect"]);
  assert.deepEqual(colors().map(label), ["Red", "Orange", "Yellow", "Green", "Blue", "Violet", "Black", "White"]);
  await click("Blue");
  await click("Opacity 50%");
  check(opacity, 50);
  assert.equal(layer.inspector.style.color, "#1285ff");
  assert.equal(layer.inspector.style.opacity, 50);
  layer.undo();
  await nextTick();
  check(opacity, 100);
  assert.deepEqual(colors().filter(pressed).map(label), ["Blue"]);
  await select(["magnify"]);
  assert.deepEqual(buttons(zoom).map(amount), [1.5, 2, 3, 4]);
  await click("Magnification 1.5×");
  check(zoom, 1.5);
  assert.equal(layer.inspector.style.zoom, 1.5);
});

test("each size click is a single undo step and redo restores its pressed state", async t => {
  const { select, click, check, layer, history } = mount(t);
  const before = await select(["arrow"]);
  await click("Stroke width 8px");
  check(width, 8);
  await click("Stroke width 1px");
  check(width, 1);
  await click("Stroke width 12px");
  check(width, 12);
  for (const value of [1, 8, 4]) {
    layer.undo();
    await nextTick();
    check(width, value);
  }
  assert.equal(history.scene.value.items, before);
  layer.redo();
  await nextTick();
  check(width, 8);
});

test("mixed selection can apply the first mark's active size to all, with no redundant undo step", async t => {
  const { select, click, groups, history, layer } = mount(t);
  const before = await select(["rect"], ["pen"], ["highlight"], ["measure"]);
  await click("Stroke width 4px");
  await click("Stroke width 4px");
  assert.deepEqual(history.scene.value.items.map(m => m.style.width), [4, 4, 4, 4]);
  history.undo();
  assert.equal(history.scene.value.items, before);
  await select(["rect", { fill: true }], ["ellipse"]);
  assert.deepEqual(groups().map(label), [opacity]);
  assert.ok(layer.inspector.fields.includes("opacity"));
  await select(["text"], ["line"]);
  assert.deepEqual(groups(), []);
});

test("font choices resize existing text, bubbles and numbered badges together without renumbering", async t => {
  const { select, click, check, history } = mount(t);
  const before = await select(["text", { fontSize: 19.5 }], ["bubble"], ["number"]);
  check(font, 19.5);
  await click("Font size XL");
  check(font, fontSizes.XL);
  const items = history.scene.value.items;
  assert.deepEqual(items.map(m => m.style.fontSize), [64, 64, 64]);
  assert.equal(items[2].value, 42);
  assert.equal(items[2].frame.width, fontSizes.XL * 1.8);
  history.undo();
  assert.equal(history.scene.value.items, before);
});

test("selected highlights use each nib's broad defaults without resetting color or opacity", async t => {
  const { select, buttons, click, check, layer } = mount(t);
  await select(["highlight"]);
  for (const nib of markerPresets) {
    await click(nib.en);
    check(width, nib.width);
    check(opacity, nib.opacity);
    assert.ok(buttons(opacity).some(pressed));
    const choices = buttons(width);
    assert.ok(choices.some(pressed));
    assert.deepEqual(choices.map(amount), [8, 16, nib.width, 36, 48]);
    const before = layer.inspector.style;
    await click(label(choices[0]));
    assert.deepEqual(layer.inspector.style, { ...before, width: amount(choices[0]) });
  }
});

test("mosaic brush width and pixel/blur sizes commit independently; solid and area modes hide irrelevant controls", async t => {
  const { select, click, groups, check, layer, inputs } = mount(t);
  await select(["mosaic", { brush: true }], ["mosaic", { brush: true, width: 12 }]);
  assert.deepEqual(groups().map(label), [width, block]);
  assert.deepEqual(inputs(), []);
  await click("Stroke width 48px");
  await click("Block size 22px");
  check(width, 48);
  check(block, 22);
  layer.undo();
  await nextTick();
  check(width, 48);
  check(block, 14);
  await click("Blur");
  await click("Blur strength 32px");
  check(blur, 32);
  await click("Solid cover");
  assert.deepEqual(groups().map(label), [width]);
  await select(["mosaic", { brush: false, mosaicMode: "solid" }]);
  assert.deepEqual(groups(), []);
});

test("area and brush mosaics only share block size when both modes support it", async t => {
  const { select, click, groups, history } = mount(t);
  const before = await select(["mosaic", { brush: true }], ["mosaic", { brush: false, mosaicMode: "blur" }]);
  assert.deepEqual(groups().map(label), [block]);
  await click("Block size 10px");
  assert.deepEqual(history.scene.value.items.map(m => m.style), before.map(m => ({ ...m.style, blockSize: 10 })));
  history.undo();
  assert.equal(history.scene.value.items, before);
  await select(["mosaic", { brush: true }], ["mosaic", { brush: false, mosaicMode: "solid" }]);
  assert.deepEqual(groups(), []);
});

// The memory renderer has no box model. Budget a common pen row using the actual styles.
function rules(component) {
  const filename = `src/capture/annotations/${component}.vue`;
  const { descriptor } = parse(readFileSync(filename, "utf8"), { filename });
  const result = compileStyle({ source: descriptor.styles[0].content, filename, id: "size", scoped: false });
  assert.deepEqual(result.errors, []);
  return selector => {
    const rule = result.rawResult.root.nodes.find(node => node.selector === selector);
    return Object.fromEntries(rule.nodes.map(d => [d.prop, d.value]));
  };
}

test("colors use rounded squares and stroke weights use circles", () => {
  const chip = rules("ColorPresets")(".chip"), dot = rules("SizePresets")(".dot");
  assert.equal(chip.width, chip.height);
  assert.equal(chip["border-radius"], "4px");
  assert.equal(dot.width, dot.height);
  assert.equal(dot["border-radius"], "50%");
});

test("a pen fits in one compact row and groups can wrap independently on narrow surfaces", t => {
  const { buttons, colors } = mount(t, "pen");
  const options = rules("AnnotationOptions"), palette = rules("ColorPresets");
  const panel = options(".annotation-options"), row = options(".properties"), strip = options(".segments");
  for (const group of [row, strip, palette(".palette")]) {
    assert.equal(group["flex-wrap"], "wrap");
    assert.equal(group["min-width"], "0");
  }
  const button = options(".segments :deep(button)"), count = buttons(width).length;
  const last = value => parseFloat(value.split(" ").at(-1));
  const stripWidth = count * parseFloat(button["min-width"]) + (count - 1) * parseFloat(strip.gap) + 2 * parseFloat(strip.padding);
  assert.ok(stripWidth + colors().length * parseFloat(palette("button").width) + last(row.gap) + 2 * last(panel.padding) <= 360);
  assert.ok(parseFloat(button.height) + 2 * (parseFloat(strip.padding) + parseFloat(panel.padding)) <= 42);
});
