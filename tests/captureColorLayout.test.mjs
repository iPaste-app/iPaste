import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { compileStyle, parse } from "@vue/compiler-sfc";
import { placeDock, placePanel } from "../src/capture/popup/placement.ts";

// Vue's Node renderer has no layout engine. Check the sizing constraints in the
// component styles, not mock clientWidth/scrollWidth values.
function styles(component) {
  const filename = `src/capture/${component}.vue`;
  const { descriptor } = parse(readFileSync(filename, "utf8"), { filename });
  const result = compileStyle({ filename, id: "layout", source: descriptor.styles[0].content, scoped: false });
  assert.deepEqual(result.errors, []);
  return result.rawResult.root;
}

function rule(sheet, selector) {
  const block = sheet.nodes.find(node => node.selectors?.includes(selector));
  assert.ok(block, `Missing ${selector}`);
  return Object.fromEntries(block.nodes.map(({ prop, value }) => [prop, value]));
}

const spectrum = styles("controls/ColorSpectrum");
const picker = styles("controls/ColorPicker");
const swatches = styles("annotations/ColorPresets");
const options = styles("annotations/AnnotationOptions");
const toolbar = styles("EditorToolbar");
const studio = styles("studio/StudioDialog");
const singleTrack = "minmax(0, 1fr)";

test("the hex input cannot widen the channel grid or the standalone picker", () => {
  for (const grid of [rule(spectrum, ".channels"), rule(picker, ".color-picker")]) {
    assert.equal(grid["grid-template-columns"], singleTrack);
    assert.equal(grid["min-width"], "0");
  }
  for (const field of [rule(spectrum, ".hex"), rule(spectrum, ".hex input"), rule(styles("controls/ShotSlider"), "input")]) {
    assert.equal(field["min-width"], "0");
  }
});

test("palette and text or shape controls can wrap without a fixed row height", () => {
  for (const row of [rule(options, ".properties"), rule(options, ".segments"), rule(swatches, ".palette")]) {
    assert.equal(row["flex-wrap"], "wrap");
    assert.equal(row.height ?? "auto", "auto");
  }
});

test("each spectrum stacks against its own container, not the width of the inspector", () => {
  // Query the actual panel, not the combined width of a mixed-DPI desktop.
  assert.equal(rule(picker, ".color-picker")["container-type"], "inline-size");
  const narrow = spectrum.nodes.find(node => node.name === "container");
  assert.ok(narrow);
  assert.equal(rule(narrow, ".spectrum")["grid-template-columns"], singleTrack);
  const breakpoint = Number(narrow.params.match(/width < (\d+)px/)[1]);
  const layout = rule(spectrum, ".spectrum");
  const columns = layout["grid-template-columns"];
  assert.ok(columns.startsWith(singleTrack));
  const channels = parseFloat(columns.slice(singleTrack.length));
  const sample = rule(spectrum, ".sample");
  const swatch = parseFloat(sample.width) + parseFloat(sample["margin-right"]);
  const inset = parseFloat(rule(spectrum, ".hex").padding.split(" ").at(-1));
  // Allow 8px each for the prefix and seven input characters at 12px monospace.
  assert.ok(channels - swatch - 2 * inset >= 8 * 8, `hex field too narrow in a ${channels}px column`);
  const plane = breakpoint - 2 * parseFloat(layout.padding) - parseFloat(layout.gap) - channels;
  assert.ok(plane >= 72, `only ${plane}px left for the color plane`);
});

test("short panels can scroll vertically without clipping the color controls", () => {
  const popup = rule(toolbar, ".popup");
  const controls = rule(studio, ".controls");
  assert.equal(controls["min-width"], "0");
  assert.equal(popup["overflow-y"] ?? popup.overflow, "auto");
  assert.equal(controls["overflow-y"], "auto");
  for (const box of [popup, controls, rule(options, ".annotation-options"), rule(swatches, ".palette"),
    rule(spectrum, ".spectrum"), rule(spectrum, ".channels"), rule(spectrum, ".hex")]) {
    assert.doesNotMatch(box["overflow-x"] ?? box.overflow ?? "visible", /hidden|clip/);
  }
});

test("a wrapped preset row stays inside a narrow monitor at either edge of the virtual desktop", () => {
  for (const x of [-320, 1920]) {
    const monitor = { x, y: 120, width: 320, height: 600 };
    const crop = { x, y: 550, width: 320, height: 155 };
    const dock = placeDock(monitor, crop, { width: 298, height: 46 });
    const panel = placePanel(monitor, crop, dock, { width: 352, height: 74 });
    assert.equal(panel.width, 298);
    assert.equal(panel.overlay, false);
    assert.ok(panel.x >= x + 10 && panel.x + panel.width <= x + monitor.width - 10);
    assert.equal(panel.y + panel.height, dock.y - 8);
  }
});

test("a 1677 × 222 crop at 2× keeps its dock below and tall annotation options above", () => {
  const monitor = { x: 1280, y: 200, width: 918, height: 586 };
  const crop = { x: monitor.x + 19.5, y: monitor.y + 297.5, width: 838.5, height: 111 };
  const dock = placeDock(monitor, crop, { width: 787, height: 46 });
  assert.equal(dock.y, crop.y + crop.height + 12);
  // Pens, typography and markers fit below until selection actions add a row.
  for (const [width, height] of [[352, 40], [425, 78], [431, 80]]) {
    const panel = placePanel(monitor, crop, dock, { width, height });
    assert.equal(panel.y, dock.y + dock.height + 8);
    assert.equal(panel.height, height);
  }
  for (const [width, height] of [[425, 114], [431, 116], [584, 164]]) {
    const panel = placePanel(monitor, crop, dock, { width, height });
    assert.equal(panel.overlay, false);
    assert.equal(panel.height, height);
    assert.equal(panel.y + panel.height, crop.y - 12);
  }
});

test("side slots constrain compact presets on a tall crop", () => {
  const monitor = { x: 1000, y: 125, width: 1250, height: 680 };
  for (const x of [1000, 1430]) {
    const crop = { x, y: 125, width: 820, height: 680 };
    const dock = placeDock(monitor, crop, { width: 787, height: 46 });
    const panel = placePanel(monitor, crop, dock, { width: 352, height: 40 });
    assert.equal(panel.overlay, false);
    assert.ok(panel.x >= monitor.x + 10 && panel.x + panel.width <= monitor.x + monitor.width - 10);
    assert.ok(panel.x + panel.width <= crop.x - 12 || panel.x >= crop.x + crop.width + 12);
  }
});

test("dragged docks can use the space between dock and crop, and short clear bands scroll", () => {
  const monitor = { x: 0, y: 0, width: 960, height: 620 };
  const crop = { x: 30, y: 120, width: 900, height: 420 };
  const size = { width: 600, height: 46 };
  const options = { width: 388, height: 141 };
  const short = placePanel(monitor, crop, placeDock(monitor, crop, size), options);
  assert.equal(short.overlay, false);
  assert.equal(short.maxHeight, 98);
  assert.equal(short.y, 10);
  const moved = { ...crop, y: 260, height: 350 };
  const dock = placeDock(monitor, moved, size, { x: 130, y: 20 });
  const between = placePanel(monitor, moved, dock, options);
  assert.equal(between.y, dock.y + dock.height + 8);
  assert.ok(between.y + between.height < moved.y);
});
