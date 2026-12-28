import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { build } from "esbuild";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { adjust, constrain, contains, fitImage, fitsCanvas, fromCorners, handles, placeInside, project, readableRegion, unproject } from "../src/capture/geometry.ts";
import { formatColor } from "../src/capture/color.ts";
import { arrange } from "../src/capture/studio/composition.ts";

const desktop = { x: -800, y: -200, width: 1600, height: 800 };
const area = { x: 263, y: 90, width: 900, height: 450 };

test("physical rectangles survive fractional DPI and a negative virtual desktop origin", () => {
  for (const dpr of [1, 1.25, 1.5, 1.75, 2]) {
    const transform = { scale: 1 / dpr, x: 16, y: 32 };
    const screen = project(area, transform);
    const a = unproject(screen, transform, desktop, true);
    const b = unproject({ x: screen.x + screen.width, y: screen.y + screen.height }, transform, desktop, true);
    assert.deepEqual(fromCorners(b, a), area);
  }
  assert.deepEqual(readableRegion({ ...area, x: -537, y: -110 }, desktop), area);
  assert.equal(readableRegion({ ...area, x: -820 }, desktop), null);
  assert.equal(readableRegion({ ...area, width: NaN }, desktop), null);
  assert.equal(contains(area, { x: area.x + area.width, y: 200 }), false);
});

test("dragging or resizing through the opposite anchor stays within the source", () => {
  const start = { x: 3, y: 10, width: 20, height: 18 };
  const size = { width: 100, height: 100 };
  for (const handle of [...handles, "move"]) {
    for (const x of [-200, -1, 0, 1, 200]) for (const y of [-200, 0, 200]) {
      const result = adjust(start, handle, { x, y }, size);
      assert.deepEqual(constrain(result, size), result);
      if (handle.includes("w")) assert.equal(result.x + result.width, 23);
      if (handle.includes("n")) assert.equal(result.y + result.height, 28);
    }
  }
  assert.deepEqual(adjust(start, "move", { x: -200, y: 200 }, size), { ...start, x: 0, y: 82 });
});

test("capture and composition use a single physical pixel budget", () => {
  const square = { width: 8192, height: 8192 };
  assert.equal(fitsCanvas(square), true);
  assert.equal(fitsCanvas(square, 1), false);
  for (const width of [0, -1, NaN, Infinity, 1.5, 32768]) {
    assert.equal(fitsCanvas({ width, height: 1 }), false);
    assert.equal(fitsCanvas({ width: 1, height: width }), false);
  }
});

test("a small monitor keeps floating tools and a long image in bounds", () => {
  const monitor = { x: 1460, y: 120, width: 320, height: 500 };
  const image = { width: 470, height: 25200 };
  const view = fitImage(image, monitor, 1.25);
  assert.ok(view.scale > 0 && view.scale * image.height < monitor.height);
  assert.deepEqual(placeInside({ x: 10, y: 890 }, { width: 290, height: 96 }, monitor), { x: 1470, y: 514 });
});

test("color formats and image joins retain the original pixel dimensions", () => {
  const red = Uint8ClampedArray.of(255, 0, 0, 255);
  assert.equal(formatColor(red, "HEX"), "#FF0000");
  assert.equal(formatColor(red, "RGB"), "rgb(255, 0, 0)");
  assert.equal(formatColor(red, "HSL"), "hsl(0, 100%, 50%)");
  assert.equal(formatColor(Uint8ClampedArray.of(0, 0, 0), "HSL"), "hsl(0, 0%, 0%)");
  const images = [{ width: 150, height: 47 }, { width: 200, height: 30 }];
  const style = { gap: 8, padding: 10 };
  const stack = arrange(images, { ...style, direction: "vertical" });
  assert.deepEqual(stack.frames[0], { ...images[0], x: 35, y: 10 });
  assert.deepEqual([stack.width, stack.height], [220, 105]);
  const row = arrange(images, { ...style, direction: "horizontal" });
  assert.deepEqual(row.frames[1], { ...images[1], x: 168, y: 18 });
  assert.deepEqual([row.width, row.height], [378, 67]);
});

// Run the real session composable without a native window, screen or clipboard.
const require = createRequire(import.meta.url);
const { createRenderer } = require("vue");
const { outputFiles } = await build({
  stdin: { resolveDir: process.cwd(), contents: `
    export { useCapture } from "./src/capture/useCapture.ts";
    export { shelfBounds, imageStyle } from "./src/capture/pins/pinLayout.ts";
    export { usePinFrame } from "./src/capture/pins/usePinFrame.ts";` },
  bundle: true, write: false, platform: "node", packages: "external", format: "cjs",
  plugins: [{ name: "capture-test", setup(builder) {
    builder.onResolve({ filter: /\/i18n\/language$/ }, () => ({ path: "language", namespace: "capture-test" }));
    builder.onLoad({ filter: /.*/, namespace: "capture-test" }, () => ({ contents: 'export const currentLanguage = { value: "en" };' }));
  } }],
});
const module = { exports: {} };
new Function("require", "module", outputFiles[0].text)(require, module);
const flush = () => new Promise(resolve => setImmediate(resolve));

async function mount(t, options = {}, viewport = {}) {
  const calls = [], pixels = [], storage = new Map();
  const info = {
    bounds: desktop, cursor: [-680, 100], includeCursor: false,
    monitors: [{ ...desktop, width: 800 }, { ...desktop, width: 800, x: 0 }],
    windows: [{ x: -700, y: 0, width: 275, height: 250 }, desktop],
    ...options,
  };
  const ctx = {
    putImageData() {}, drawImage() {}, translate() {}, beginPath() {}, rect(...args) { pixels.push(args); }, clip() {},
    getImageData() { return { data: Uint8ClampedArray.of(11, 190, 89, 255) }; },
  };
  const globals = {
    innerWidth: 800, innerHeight: 400, devicePixelRatio: 2, ...viewport,
    window: Object.assign(new EventTarget(), { setTimeout }),
    document: { createElement() { return { getContext: () => ctx }; } }, ImageData: class {},
    localStorage: { getItem: key => storage.get(key), setItem: (key, value) => storage.set(key, value) },
  };
  for (const [key, value] of Object.entries(globals)) Object.defineProperty(globalThis, key, { value, configurable: true });
  mockWindows("capture");
  mockIPC(async (cmd, args) => {
    calls.push([cmd, args]);
    if (cmd === "retake_capture") return info;
    if (cmd === "capture_pixels") return new ArrayBuffer(4);
  });
  let s;
  const app = createRenderer({ createComment() { return {}; }, insert() {}, remove() {}, parentNode: () => null }).createApp({
    setup() {
      s = module.exports.useCapture({ ticket: 7, info }, async () => { calls.push(["finish"]); });
      return () => null;
    },
  });
  app.mount({});
  t.after(() => {
    app.unmount(); clearMocks();
    for (const key of Object.keys(globals)) delete globalThis[key];
  });
  await flush();
  assert.equal(s.error.value, "");
  function point(x, y) { return { clientX: x, clientY: y, pointerId: 1, button: 0, currentTarget: { setPointerCapture() {} } }; }
  function drag(x, y, ex, ey) { s.start(point(x, y)); s.move(point(ex, ey)); s.end(point(ex, ey)); }
  return { s, drag, point, calls, pixels, storage };
}

test("window hit order, cross-monitor region, and cancel do not publish any original pixels", async t => {
  const { s, drag, calls, storage } = await mount(t);
  drag(60, 130, 60, 130);
  assert.deepEqual(s.absolute.value, { x: -700, y: 0, width: 275, height: 250 });
  s.back();
  drag(600, 305, 240, 100);
  assert.deepEqual(s.absolute.value, { x: -320, y: 0, width: 720, height: 410 });
  s.back(); s.back();
  await flush();
  assert.equal(storage.size, 0);
  assert.deepEqual(calls, [["capture_pixels", { ticket: 7 }], ["present_capture", { ticket: 7 }], ["finish"]]);
});

for (const marked of [false, true]) test(`pin delivers binary pixels and keeps the crop until ready (marked=${marked})`, async t => {
  const { s, drag, calls } = await mount(t);
  drag(200, 120, 250, 180);
  const { x, y, width, height } = s.rect.value;
  const reads = [];
  const data = new Uint8ClampedArray(width * height * 4);
  const ctx = { getImageData(...rect) { reads.push(rect); return { data }; } };
  const composite = { width, height, getContext: () => ctx };
  s.source.value.getContext = () => ctx;
  s.layer.value = { inspector: { total: Number(marked) }, render: () => {
    assert.equal(marked, true, "unmarked crops should skip compositing");
    return composite;
  } };
  const ready = Promise.withResolvers();
  mockIPC((cmd, bytes) => {
    assert.equal(cmd, "pin_capture_pixels");
    assert.equal(bytes, data.buffer);
    return ready.promise;
  });
  s.action("pin");
  await flush();
  assert.deepEqual(reads, [[marked ? 0 : x, marked ? 0 : y, width, height]]);
  assert.ok(!calls.some(([cmd]) => cmd === "finish"));
  assert.equal(composite.width, marked ? 0 : width);
  assert.equal(s.source.value.width, desktop.width);
  ready.resolve();
  await flush();
  assert.deepEqual(calls.at(-1), ["finish"]);
});

test("window snapping resolves Z order before child panes, and wheel levels survive movement within a page", async t => {
  const browser = { x: -700, y: 0, width: 275, height: 250 };
  const page = { ...browser, y: 48, height: 202 };
  const behind = { x: -690, y: 50, width: 120, height: 130 };
  const { s, point, drag } = await mount(t, {
    monitorScales: [1, 2], windows: [browser, desktop], windowRegions: [
      { index: 0, areas: [page, { ...page }], probe: false }, { index: 1, areas: [behind], probe: false },
    ],
  });
  const wheel = deltaY => s.switchWindowLevel({ ...point(60, 130), deltaY });
  assert.deepEqual(s.visual.value, { ...page, x: 100, y: 248 });
  wheel(-120);
  s.move(point(61, 131));
  assert.deepEqual(s.visual.value, { ...browser, x: 100, y: 200 });
  wheel(120);
  drag(60, 130, 60, 130);
  assert.deepEqual(s.absolute.value, page);
  wheel(-120);
  assert.deepEqual(s.absolute.value, page);
  s.back();
  drag(60, 110, 60, 110); // Browser chrome, not the document.
  assert.deepEqual(s.absolute.value, browser);
  s.back();
  drag(60, 130, 80, 150);
  assert.deepEqual(s.absolute.value, { x: -680, y: 60, width: 40, height: 40 });
});

test("taskbar sections meet at a single physical edge and the wheel selects the complete bar", async t => {
  const bar = { x: -800, y: 540, width: 800, height: 60 };
  const apps = { ...bar, width: 625 }, tray = { ...bar, x: -175, width: 175 };
  const { s, point, drag } = await mount(t, { windows: [bar], windowRegions: [{ index: 0, areas: [apps, tray], probe: false }] });
  drag(312, 380, 312, 380);
  assert.deepEqual(s.absolute.value, apps);
  s.back();
  drag(312.5, 380, 312.5, 380);
  assert.deepEqual(s.absolute.value, tray);
  s.back();
  s.switchWindowLevel({ ...point(340, 380), deltaY: -1 });
  drag(340, 380, 340, 380);
  assert.deepEqual(s.absolute.value, bar);
});

test("multi-select masks all gaps, then switches from desktop capture to editing", async t => {
  const { s, drag, pixels } = await mount(t);
  s.clearSelection("multi");
  drag(10, 20, 40, 80); drag(50, 25, 100, 50);
  assert.equal(s.regions.value.length, 2);
  s.multiDone();
  assert.equal(s.edited.value, true);
  assert.deepEqual(pixels, [[20, 40, 60, 120], [100, 50, 100, 50]]);
  assert.deepEqual(s.rect.value, { x: 0, y: 0, width: 180, height: 120 });
  assert.equal(s.absolute.value, null);
});

test("eyedropper only copies the chosen color, not a bitmap", async t => {
  const { s, calls, point } = await mount(t);
  s.clearSelection("picker");
  s.start(point(55, 75));
  await flush();
  assert.deepEqual(calls.find(([cmd]) => cmd === "copy_clip")[1], { clipType: "color", text: "#0BBE59" });
});

test("nudges retain the crop size and save the final physical position across retakes", async t => {
  const { s, drag } = await mount(t);
  drag(120, 55, 200, 155);
  s.nudge({ x: -1, y: 0 });
  s.nudge({ x: 0, y: 1 });
  assert.deepEqual(s.absolute.value, { x: -561, y: -89, width: 160, height: 200 });
  await s.complete();
  await s.retake(3, true);
  assert.deepEqual(s.saved.value, { x: 239, y: 111, width: 160, height: 200 });
});

test("nudges stop at source edges and monitor gaps but can cross a shared display boundary", async t => {
  const { s, point } = await mount(t, dual);
  const left = { x: -1, y: 0 }, right = { x: 1, y: 0 }, up = { x: 0, y: -1 };
  const top = { x: 1920, y: 0, width: 2, height: 2 };
  s.select(top);
  s.nudge(up);
  assert.deepEqual(s.rect.value, top);
  s.nudge(left);
  s.nudge(left);
  assert.deepEqual(s.rect.value, { ...top, x: 1919 });
  s.select({ ...top, x: 1918, y: 1080 });
  assert.equal(s.hud.value.zoom, .5);
  s.nudge(right);
  s.nudge(right);
  assert.equal(s.hud.value.zoom, 1);
  assert.deepEqual(s.absolute.value, { x: 0, y: 1080, width: 2, height: 2 });
  s.start(point(120, 55), "move");
  s.nudge(right);
  assert.equal(s.rect.value.x, 1920);
});

test("closing the OCR panel or applying a composition releases only abandoned full-size canvases", async t => {
  const { s, drag, calls } = await mount(t, dual);
  const original = s.source.value;
  drag(120, 55, 200, 155);
  s.layer.value = { render: () => ({ width: 160, height: 200 }) };
  s.action("ocr");
  await flush();
  const ocr = s.dialog.value.image;
  s.dialog.value = undefined;
  await flush();
  assert.equal(ocr.width, 0);
  assert.equal(original.width, 5760);
  s.action("join");
  await flush();
  const crop = s.dialog.value.image;
  const result = { width: 540, height: 940 };
  s.applyImage(result);
  await flush();
  assert.equal(original.width, 0);
  assert.equal(crop.width, 0);
  assert.equal(s.source.value, result);
  assert.deepEqual(s.rect.value, { x: 0, y: 0, width: 540, height: 940 });
  assert.deepEqual(calls.map(([command]) => command), ["capture_pixels", "present_capture"]);
});

test("history images stay in source pixels and cannot start live capture or replace a saved desktop area", async t => {
  const { s, storage } = await mount(t, { imageSize: [1520, 3200] });
  assert.equal(s.edited.value, true);
  assert.deepEqual(s.rect.value, { x: 0, y: 0, width: 1520, height: 3200 });
  assert.equal(s.absolute.value, null);
  s.action("scroll");
  await flush();
  assert.equal(s.live.value, undefined);
  await s.complete();
  assert.equal(storage.size, 0);
});

test("cancelling a resize or freehand selection clears the gesture without publishing a capture", async t => {
  const { s, point, drag, calls } = await mount(t);
  drag(10, 12, 100, 90);
  const original = s.rect.value;
  s.start(point(100, 90), "se");
  s.move(point(110, 140));
  assert.notDeepEqual(s.rect.value, original);
  s.cancelDrag();
  assert.deepEqual(s.rect.value, original);
  s.clearSelection("lasso");
  s.start(point(12, 20));
  s.move(point(80, 60));
  s.cancelDrag();
  assert.equal(s.trail.value.length, 0);
  assert.equal(s.rect.value, null);
  assert.ok(!calls.some(([command]) => command === "copy_clip"));
});

const fourK = { x: 0, y: 0, width: 3840, height: 2160 };
const fullHD = { x: -1920, y: 1080, width: 1920, height: 1080 };
const dual = {
  bounds: { x: -1920, y: 0, width: 5760, height: 2160 },
  monitors: [fourK, fullHD], monitorScales: [2, 1], windows: [], cursor: [-960, 1620],
};

test("4K at 200% + left 1080p at 100%: even a transiently doubled viewport must never zoom the frozen image", async t => {
  const { s, drag } = await mount(t, dual, { innerWidth: 5760, innerHeight: 2160, devicePixelRatio: 2 });
  assert.equal(s.view.value.scale, .5);
  assert.equal(s.source.value.width * s.view.value.scale * devicePixelRatio, 5760);
  assert.equal(s.source.value.height * s.view.value.scale * devicePixelRatio, 2160);
  assert.deepEqual(s.pixel.value, { x: 960, y: 1620 });
  assert.deepEqual(s.monitor.value, { x: 0, y: 540, width: 960, height: 540 });
  assert.equal(s.hud.value.zoom, .5);
  assert.equal(s.hud.value.monitor.width, 1920);
  s.selectDisplay(false);
  assert.deepEqual(s.absolute.value, fullHD);
  s.back();
  drag(920, 600, 1040, 675);
  assert.deepEqual(s.absolute.value, { x: -80, y: 1200, width: 240, height: 150 });
  assert.equal(s.hud.value.zoom, 1);
  assert.equal(s.hud.value.monitor.width, 1920);
  assert.deepEqual(s.box.value, { x: 920, y: 600, width: 120, height: 75 });
  Object.defineProperty(globalThis, "innerWidth", { value: 2880, configurable: true });
  window.dispatchEvent(new Event("resize"));
  assert.deepEqual(s.box.value, { x: 920, y: 600, width: 120, height: 75 });
  s.selectDisplay(true);
  assert.deepEqual(s.absolute.value, dual.bounds);
});

function mockPin(t, original, workArea, scaleFactor, onResize = () => {}) {
  globalThis.window = new EventTarget();
  mockWindows("capture-pin-7");
  t.after(() => { clearMocks(); delete globalThis.window; });
  let { position, size } = original;
  mockIPC(async (cmd, args) => {
    switch (cmd) {
      case "plugin:window|current_monitor": return { ...workArea, workArea, scaleFactor };
      case "plugin:window|outer_position": return position;
      case "plugin:window|inner_size": return size;
      case "plugin:window|set_position": position = args.value.toJSON().Physical; break;
      case "plugin:window|set_size": onResize(); size = args.value.toJSON().Physical; break;
      default: assert.fail(cmd);
    }
  });
  return { pin: module.exports.usePinFrame(assert.fail), bounds: () => ({ position, size }) };
}

const frameAt = (x, y, width, height) => ({ position: { x, y }, size: { width, height } });
const leftMonitor = frameAt(-3840, 0, 3840, 2160);
test("small pins restore their physical image before a burst of wheel ticks, with one placement per frame", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const frames = [], placements = [];
  globalThis.window = Object.assign(new EventTarget(), {
    __IPASTE_DESKTOP__: { os: "windows" }, matchMedia: () => ({ matches: true }), setTimeout,
  });
  globalThis.requestAnimationFrame = fn => frames.push(fn);
  mockWindows("capture-pin-42");
  t.after(() => { clearMocks(); delete globalThis.requestAnimationFrame; delete globalThis.window; });
  const monitor = { ...leftMonitor, workArea: leftMonitor, scaleFactor: 2 };
  let bounds;
  mockIPC(async (cmd, args) => {
    switch (cmd) {
      case "plugin:window|cursor_position": return { x: -40, y: 100 };
      case "plugin:window|monitor_from_point": case "plugin:window|current_monitor": return monitor;
      case "plugin:window|outer_position": return bounds.position;
      case "plugin:window|inner_size": return bounds.size;
      case "place_capture_pin":
        placements.push(args);
        if (args.anchor.position) bounds = frameAt(...args.anchor.position, args.width, args.height);
        return;
      default: assert.fail(cmd);
    }
  });
  const pin = module.exports.usePinFrame(assert.fail);
  await pin.initialize({ width: 72, height: 26 }, 0);
  const original = bounds;
  const pointer = { buttons: 0, clientX: 2, clientY: 5 };
  pin.hover(pointer);
  pin.leave();
  t.mock.timers.tick(200);
  await flush();
  assert.equal(placements.length, 1, "passing over a pin must not resize it");
  pin.hover(pointer);
  t.mock.timers.tick(150);
  await flush();
  assert.equal(pin.shelf.value.vertical, false);
  assert.equal(placements.at(-1).clip.length, 2);
  pin.zoom(1.1); pin.zoom(1.25); pin.zoom(2, { x: 0.25, y: 0.75 });
  await flush();
  assert.deepEqual(bounds, original);
  assert.equal(pin.shelf.value, undefined);
  assert.equal(frames.length, 1);
  frames.shift()(1);
  await flush();
  assert.deepEqual(placements.filter(p => p.anchor.pivot), [{ anchor: { pivot: [0.25, 0.75] }, width: 144, height: 52 }]);
});

for (const [name, original, dpi, vertical] of [
  ["small crop at bottom right", frameAt(-66, 2128, 66, 32), 2, false],
  ["thin strip along the top", frameAt(-3810, 0, 1600, 8), 1.5, false],
  ["narrow strip on the right", frameAt(-12, 5, 12, 400), 1.25, true],
  ["one pixel at top left", frameAt(-3840, 0, 1, 1), 2, false],
]) test(`pin hover shelf stays outside the original pixels: ${name}`, () => {
  const { shelfBounds, imageStyle } = module.exports;
  const { position, size, shelf } = shelfBounds(original, { workArea: leftMonitor, scaleFactor: dpi }, { x: 0, y: 0 });
  assert.equal(shelf.vertical, vertical);
  assert.ok(position.x >= -3840 && position.y >= 0 && position.x + size.width <= 0 && position.y + size.height <= 2160);
  const style = imageStyle(original, position, dpi);
  const x = parseFloat(style.left), y = parseFloat(style.top);
  assert.equal(position.x + Math.round(x * dpi), original.position.x);
  assert.equal(position.y + Math.round(y * dpi), original.position.y);
  const left = parseFloat(shelf.left), top = parseFloat(shelf.top);
  const right = left + (vertical ? 34 : 90), bottom = top + (vertical ? 90 : 34);
  assert.ok(left >= 0 && top >= 0 && right <= size.width / dpi && bottom <= size.height / dpi);
  assert.ok(right <= x || bottom <= y || left >= x + parseFloat(style.width) || top >= y + parseFloat(style.height));
});

for (const [name, original, workArea, dpi, expected] of [
  ["small centered image", frameAt(-2020, 1030, 200, 100), leftMonitor, 2, frameAt(-2900, 440, 1960, 1280)],
  ["oversized image", frameAt(-3500, 50, 3000, 1800), leftMonitor, 1.25, frameAt(-2612, 550, 1225, 800)],
  ["fractional physical pixels", frameAt(-2020, 1030, 200, 100), leftMonitor, 4 / 3, frameAt(-2573, 653, 1307, 854)],
  ["right and bottom edges", frameAt(-120, 2040, 100, 100), leftMonitor, 1.5, frameAt(-1470, 1200, 1470, 960)],
  ["narrow work area above primary", frameAt(24, -480, 300, 350), frameAt(12, -620, 755, 570), 1.75, frameAt(12, -620, 755, 570)],
  ["already panel-sized", frameAt(-1240, 100, 980, 640), leftMonitor, 1, frameAt(-1240, 100, 980, 640)],
]) test(`pin OCR uses only the panel bounds and restores the pin: ${name}`, async t => {
  const { pin, bounds } = mockPin(t, original, workArea, dpi);
  pin.scale.value = 0.75;
  pin.locked.value = true;
  await pin.openPanel("ocr");
  assert.deepEqual(bounds(), expected);
  assert.equal(pin.panel.value, "ocr");
  assert.equal(pin.canvasStyle.value, undefined);
  await pin.dismiss();
  assert.deepEqual(bounds(), original);
  assert.equal(pin.scale.value, 0.75);
  assert.equal(pin.locked.value, true);
  assert.equal(pin.canvasStyle.value, undefined);
  assert.equal(pin.panel.value, undefined);
});

test("a failed OCR resize rolls back the move and leaves the pin usable", async t => {
  const original = frameAt(-2020, 1030, 200, 100);
  let attempts = 0;
  const { pin, bounds } = mockPin(t, original, leftMonitor, 2, () => {
    if (!attempts++) throw Error("resize failed");
  });
  await assert.rejects(pin.openPanel("ocr"), /resize failed/);
  assert.deepEqual(bounds(), original);
  assert.equal(pin.panel.value, undefined);
  await pin.openPanel("ocr");
  await pin.dismiss();
  assert.deepEqual(bounds(), original);
});

test("the pin menu still keeps the original image and pointer anchored when it expands", async t => {
  const original = frameAt(-210, 2050, 200, 100);
  const { pin, bounds } = mockPin(t, original, leftMonitor, 2);
  await pin.openPanel("menu", { clientX: 35, clientY: 12 });
  assert.deepEqual(bounds(), frameAt(-480, 1636, 480, 524));
  assert.deepEqual(pin.canvasStyle.value, { left: "135px", top: "207px", width: "100px", height: "50px" });
  assert.deepEqual(pin.anchor.value, { x: 170, y: 219 });
  await pin.dismiss();
  assert.deepEqual(bounds(), original);
  assert.equal(pin.canvasStyle.value, undefined);
});

test("4K at 150% above a primary 1080p: a WebView DPI transition preserves source coordinates", async t => {
  const top = { ...fourK, y: -2160 };
  const bottom = { ...fullHD, x: 0, y: 0 };
  const { s, drag } = await mount(t, {
    monitors: [bottom, top], monitorScales: [1, 1.5], windows: [], cursor: [300, -420],
    bounds: { ...top, height: 3240 },
  }, { innerWidth: 3840, innerHeight: 3240, devicePixelRatio: 1 });
  assert.equal(s.view.value.scale, 1);
  assert.equal(s.hud.value.zoom, 1.5);
  assert.equal(s.hud.value.monitor.width, 2560);
  drag(150, 2100, 380, 2220);
  assert.deepEqual(s.absolute.value, { x: 150, y: -60, width: 230, height: 120 });
  for (const [key, value] of Object.entries({ devicePixelRatio: 1.5, innerWidth: 2560, innerHeight: 2160 })) {
    Object.defineProperty(globalThis, key, { value, configurable: true });
  }
  window.dispatchEvent(new Event("resize"));
  assert.equal(s.view.value.scale, 1 / 1.5);
  assert.deepEqual(s.absolute.value, { x: 150, y: -60, width: 230, height: 120 });
  assert.equal(s.box.value.x, 100);
  assert.equal(s.box.value.y, 1400);
  assert.equal(s.hud.value.zoom, 1 / 1.5);
  s.selectDisplay(false);
  assert.deepEqual(s.absolute.value, bottom);
});
