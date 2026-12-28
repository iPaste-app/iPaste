import assert from "node:assert/strict";
import { test } from "node:test";
import { effectScope, nextTick, shallowReactive } from "vue";
import {
  add, distance, frame, groupFrame, hit, intersects, intersectsMark, lineFrame, local, rectFrame, rotate, world,
} from "../src/capture/annotations/geometry.ts";
import { append, createHistory, reorder, selection } from "../src/capture/annotations/history.ts";
import { drawMarkerSample, markerPresets, markerStrokes } from "../src/capture/annotations/markers.ts";
import { drawMark, numberMark } from "../src/capture/annotations/marks.ts";
import { composite, createPainter } from "../src/capture/annotations/render.ts";
import { sanitize, styleFields, usePreferences } from "../src/capture/annotations/styles.ts";
import { controls, handleAt, transform } from "../src/capture/annotations/transform.ts";
import { useEditor } from "../src/capture/annotations/useEditor.ts";
import { usePointer } from "../src/capture/annotations/usePointer.ts";

const storage = new Map();
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
  getItem: (k) => storage.get(k), setItem: (k, v) => storage.set(k, v),
} });
const point = (x, y) => ({ x, y });
const rect = (x, y, width, height) => ({ x, y, width, height });
const bounds = rect(0, 0, 1000, 800);
const origin = point(0, 0);
const prefs = usePreferences();
const mark = (id, kind = "rect", box = frame(point(200, 200), 100, 80)) => ({
  id, kind, frame: box, style: prefs.get(kind),
});
const ids = (items) => items.map((m) => m.id);
const near = (p, q) => assert.ok(distance(p, q) < 1e-6, `${JSON.stringify(p)} != ${JSON.stringify(q)}`);
const fullSelection = (items) => ({ items, selected: ids(items) });

function fixture(t, tool = "rect") {
  const props = shallowReactive({ tool, bounds: rect(60, 40, 720, 480), scale: 0.5, source: { width: 960, height: 640 } });
  const scope = effectScope();
  t.after(() => scope.stop());
  const { editor, pointer } = scope.run(() => {
    const editor = useEditor(props, () => { props.tool = "select"; });
    return { editor, pointer: usePointer(props, editor, () => {}) };
  });
  let capture;
  const canvas = {
    getBoundingClientRect: () => ({ left: 30, top: 55 }),
    setPointerCapture: (id) => { capture = id; },
    hasPointerCapture: (id) => id === capture,
    releasePointerCapture: () => { capture = undefined; },
  };
  function event(x, y, extra) {
    return { currentTarget: canvas, clientX: 30 + x, clientY: 55 + y, pointerId: 1, button: 0, preventDefault() {}, ...extra };
  }
  function drag(from, to = from, extra = {}) {
    pointer.down(event(...from, extra));
    pointer.move(event(...to, extra));
    pointer.up(event(...to, extra));
    assert.equal(capture, undefined);
  }
  return { props, editor, pointer, event, drag, api: editor.api, scene: () => editor.history.scene.value };
}

test("pointer coordinates map through scale and crop, independently of later bounds changes", async (t) => {
  const { drag, props, scene, api, editor } = fixture(t);
  drag([15, 15], [65, 55]);
  const original = scene().items[0];
  assert.deepEqual(original.frame, rectFrame(rect(90, 70, 100, 80)));
  props.bounds = rect(100, 80, 500, 300);
  props.tool = "none";
  props.scale = 2;
  await nextTick();
  drag([35, 45], [40, 50]);
  assert.deepEqual(scene(), { items: [original], selected: [] });
  props.tool = "select";
  await nextTick();
  drag([80, 60], [120, 80]);
  near(scene().items[0].frame.center, point(160, 120));
  api.undo();
  assert.equal(scene().items[0], original);
  api.redo();
  near(scene().items[0].frame.center, point(160, 120));
  props.source = { width: 600, height: 400 };
  await nextTick();
  assert.deepEqual(editor.history.change.value, { undo: false, redo: false, hasSelection: false });
  assert.equal(scene().items.length, 0);
});

test("marquee, additive selection, group dragging, duplication and deletion stay atomic", async (t) => {
  const { drag, props, scene, api } = fixture(t);
  drag([20, 20], [80, 80]);
  drag([115, 20], [155, 80]);
  drag([220, 20], [260, 80]);
  props.tool = "select";
  await nextTick();
  drag([5, 5], [180, 95]);
  assert.deepEqual(scene().selected, [1, 2]);
  drag([245, 50], undefined, { ctrlKey: true });
  assert.deepEqual(scene().selected, [1, 2, 3]);
  drag([135, 50], undefined, { shiftKey: true });
  assert.deepEqual(scene().selected, [1, 3]);
  const before = scene().items;
  drag([50, 50], [52, 74], { shiftKey: true });
  for (const index of [0, 2]) near(scene().items[index].frame.center, add(before[index].frame.center, point(0, 48)));
  assert.equal(scene().items[1], before[1]);
  api.duplicate();
  assert.deepEqual(scene().selected, [4, 5]);
  api.remove();
  assert.deepEqual(ids(scene().items), [1, 2, 3]);
  api.undo();
  assert.deepEqual(ids(selection(scene())), [4, 5]);
  api.clear();
  assert.equal(scene().items.length, 0);
  api.undo();
  assert.equal(scene().items.length, 5);
});

test("pointer cancellation, lost capture, foreign pointer and tool change discard previews", async (t) => {
  const { event, pointer, props, scene } = fixture(t);
  pointer.down(event(20, 20));
  pointer.move(event(80, 60));
  const preview = pointer.preview().scene;
  assert.equal(preview.items.length, 1);
  assert.equal(scene().items.length, 0);
  pointer.up(event(100, 80, { pointerId: 7 }));
  assert.deepEqual(pointer.preview().scene, preview);
  pointer.cancel(event(80, 60));
  assert.equal(pointer.preview().scene.items.length, 0);
  pointer.down(event(20, 20));
  props.tool = "none";
  await nextTick();
  pointer.up(event(80, 60));
  assert.equal(scene().items.length, 0);
});

test("single-object rotated resize fixes the opposite corner; handle hit zones use CSS pixels", () => {
  const item = mark(1, "rect", frame(point(200, 200), 80, 40, Math.PI / 4));
  const items = [item], scene = fullSelection(items);
  for (const scale of [0.5, 1, 3]) {
    const handle = controls(items, bounds, scale).handles.find((h) => h.x === 1 && h.y === 1);
    assert.deepEqual(handleAt(items, bounds, scale, add(handle.point, point(2 / scale, 0))), handle);
    const delta = rotate(point(20, 20), item.frame.angle);
    const resized = transform({ scene, items, start: handle.point, handle }, add(handle.point, delta), false).items[0];
    near(world(resized.frame, point(-50, -30)), world(item.frame, point(-40, -20)));
    near(local(resized.frame, resized.frame.center), origin);
    assert.equal(item.frame.width, 80);
  }
});

test("group rotation and uniform scale preserve relative distances and orientation", () => {
  const items = [mark(1), mark(2, "ellipse", frame(point(350, 200), 60, 40, 0.6))];
  const scene = fullSelection(items), box = groupFrame(items);
  const { handles } = controls(items, bounds, 1);
  const handle = handles.find((h) => h.type === "rotate");
  const turned = transform({ scene, items, start: handle.point, handle }, add(box.center, point(100, 0)), true);
  assert.ok(Math.abs(turned.items[1].frame.angle - Math.PI / 2 - 0.6) < 1e-6);
  near(turned.items[1].frame.center, add(turned.items[0].frame.center, point(0, 150)));
  const corner = handles.find((h) => h.x === 1 && h.y === 1);
  const scaled = transform({ scene, items, start: corner.point, handle: corner }, add(corner.point, point(box.width, box.height)), false);
  assert.equal(scaled.items[1].frame.width, 120);
  assert.equal(scaled.items[1].frame.height, 80);
  assert.equal(scaled.items[1].frame.angle, 0.6);
});

test("line ends keep their direction and length; constrained drawing snaps to 45 degrees", () => {
  const arrow = mark(1, "arrow", lineFrame(point(80, 100), point(200, 100)));
  const items = [arrow], scene = fullSelection(items);
  const handle = controls(items, bounds, 1).handles.find((h) => h.x === -1);
  const { frame: f } = transform({ scene, items, start: handle.point, handle }, point(100, 200), true).items[0];
  near(world(f, point(f.width / 2, 0)), point(200, 100));
  near(world(f, point(-f.width / 2, 0)), point(100, 200));
  assert.equal(lineFrame(origin, point(100, 8), true).angle, 0);
  assert.equal(intersects(f, rect(98, 99, 3, 3)), false);
  assert.equal(intersects(f, rect(149, 149, 2, 2)), true);
});

test("ink retains coalesced points and dots, does not intercept the empty part of its box", (t) => {
  const { event, pointer, drag, scene } = fixture(t, "pen");
  pointer.down(event(0, 0));
  pointer.move(event(50, 50, { getCoalescedEvents: () => [event(20, 20), event(25, 25)] }));
  pointer.up(event(100, 100));
  const stroke = scene().items[0];
  assert.equal(stroke.points.length, 5);
  assert.equal(hit(stroke, point(140, 120), 2), true);
  assert.equal(hit(stroke, point(140, 210), 2), false);
  drag([20, 20]);
  assert.equal(scene().items[1].points.length, 1);
  assert.equal(drawMark({ tool: "rect", points: [origin], style: prefs.get("rect") }, point(0, 50), false, 2), undefined);
});

test("z-order is stable within contiguous and disjoint selections", () => {
  const scene = { items: [1, 2, 3, 4, 5, 6].map((id) => mark(id)), selected: [2, 3, 5] };
  assert.deepEqual(ids(reorder(scene, "up")), [1, 4, 2, 3, 6, 5]);
  assert.deepEqual(ids(reorder(scene, "down")), [2, 3, 1, 5, 4, 6]);
  assert.deepEqual(ids(reorder(scene, "front")), [1, 4, 6, 2, 3, 5]);
  assert.deepEqual(ids(reorder(scene, "back")), [2, 3, 5, 1, 4, 6]);
});

test("a preset changes a numbered badge in one undo step and is remembered per tool", (t) => {
  const { api, drag, scene } = fixture(t, "number");
  api.setNumber(7);
  drag([20, 30]);
  drag([90, 60]);
  assert.deepEqual(scene().items.map((m) => m.value), [7, 8]);
  const old = scene().items;
  api.setStyle({ color: "#000000" });
  assert.equal(scene().items[1].style.color, "#000000");
  api.undo();
  assert.equal(scene().items, old);
  assert.equal(usePreferences().get("number").color, "#000000");
  assert.notEqual(usePreferences().get("pen").color, "#000000");
  assert.deepEqual(sanitize({ color: "transparent", width: Infinity, fill: 4, opacity: -10, text: "secret" }), { opacity: 5 });
});

test("history drops old snapshots, keeps redo through selection changes and discards it on a new edit", () => {
  const h = createHistory(2);
  for (let id = 1; id <= 3; id++) h.commit(append(h.scene.value, [mark(id)]));
  h.undo(); h.undo(); h.undo();
  assert.equal(h.scene.value.items.length, 1);
  h.select([]);
  assert.equal(h.change.value.redo, true);
  h.preview(append(h.scene.value, [mark(4)]));
  h.cancel();
  assert.equal(h.change.value.redo, true);
  h.commit(append(h.scene.value, [mark(5)]));
  assert.equal(h.change.value.redo, false);
});

// The DOM seam for headless tests. Record drawing commands and give text a
// deterministic advance without launching a WebView or allocating real bitmaps.
function canvasFixture(t) {
  const previous = globalThis.document;
  function canvas(width = 1, height = 1) {
    const calls = [];
    const element = { width, height, calls, getContext: () => ctx };
    const ctx = {
      canvas: element,
      measureText: (line) => ({ width: Array.from(line).length * 18 }),
    };
    for (const name of ["drawImage", "save", "restore", "clearRect", "fillRect", "fillText", "translate", "rotate", "scale",
      "arc", "beginPath", "moveTo", "lineTo", "rect", "ellipse", "roundRect", "clip", "fill", "stroke", "closePath"]) {
      ctx[name] = (...args) => {
        const call = { name, args, mode: ctx.globalCompositeOperation };
        if (name === "stroke" || name === "fill") {
          call.alpha = ctx.globalAlpha;
          call.color = name === "stroke" ? ctx.strokeStyle : ctx.fillStyle;
          if (name === "stroke") Object.assign(call, { cap: ctx.lineCap, width: ctx.lineWidth });
        }
        calls.push(call);
      };
    }
    return element;
  }
  globalThis.document = { createElement: () => canvas() };
  t.after(() => { globalThis.document = previous; });
  return canvas;
}

test("number badges center the visible digit bounds on either side of the font midpoint", (t) => {
  const canvas = canvasFixture(t);
  for (const [value, fontSize, ascent, descent] of [[1, 24, 11, 7], [27, 32, 10, 13], [1234, 64, 24.5, 22], [8, 48]]) {
    const output = canvas(), ctx = output.getContext("2d");
    const badge = numberMark(1, value, { ...prefs.get("number"), fontSize }, point(150, 150));
    ctx.measureText = label => {
      assert.equal(label, String(value));
      return { actualBoundingBoxAscent: ascent, actualBoundingBoxDescent: descent };
    };
    createPainter()(ctx, canvas(), bounds, [badge]);
    const [label, x, y] = output.calls.find(call => call.name === "fillText").args;
    assert.equal(label, String(value));
    assert.equal(x, 0);
    if (ascent === undefined) assert.equal(y, 0);
    else assert.equal(ascent - y, descent + y);
  }
});

test("multiline text, style and IME intermediate values form one edit; empty drafts do not enter history", (t) => {
  canvasFixture(t);
  const { editor, api, scene, drag, props } = fixture(t, "bubble");
  drag([350, 230]);
  editor.finishText();
  assert.equal(scene().items.length, 0);
  assert.equal(editor.history.change.value.undo, false);
  drag([350, 230]);
  editor.inputText("zhong");
  editor.inputText("中文\nsecond line");
  api.setStyle({ bold: true });
  const active = editor.editing.value;
  assert.ok(active.frame.center.x + active.frame.width / 2 <= props.bounds.x + props.bounds.width);
  assert.ok(active.frame.center.y + active.frame.height / 2 <= props.bounds.y + props.bounds.height);
  const exportText = api.render().calls.filter((c) => c.name === "fillText").map((c) => c.args[0]);
  assert.deepEqual(exportText, ["中文", "second line"]);
  editor.finishText();
  assert.equal(scene().items[0].style.bold, true);
  api.undo();
  assert.equal(scene().items.length, 0);
  api.redo();
  api.editText();
  editor.inputText("new text");
  editor.finishText();
  assert.equal(scene().items[0].text, "new text");
  api.undo();
  assert.equal(scene().items[0].text, "中文\nsecond line");
  api.editText();
  editor.inputText("");
  editor.finishText();
  assert.equal(scene().items.length, 0);
  api.undo();
  assert.equal(scene().items[0].text, "中文\nsecond line");
  assert.equal([...storage.values()].some((value) => value.includes("second line")), false);
});

test("export is a fresh, unscaled crop without handles", (t) => {
  canvasFixture(t);
  const { props, api } = fixture(t);
  props.bounds = rect(123, 56, 385, 250);
  props.scale = 3;
  const out = api.render();
  assert.notEqual(out, props.source);
  assert.notEqual(out, api.render());
  assert.deepEqual([out.width, out.height], [385, 250]);
  const images = out.calls.filter((call) => call.name === "drawImage");
  assert.deepEqual(images, [{ name: "drawImage", args: [props.source, -123, -56], mode: "destination-over" }]);
  assert.ok(!out.calls.some((call) => ["stroke", "arc"].includes(call.name)));
});

test("a lens samples the masked plane, not the original or the annotation preview", (t) => {
  const canvas = canvasFixture(t);
  const source = canvas(960, 640);
  const cover = mark(1, "mosaic", rectFrame(rect(171.9, 145.2, 4.7, 11.3)));
  cover.style.mosaicMode = "solid";
  const output = composite(source, bounds, [cover, mark(2, "magnify")]);
  const sampled = output.calls.find((call) => call.name === "drawImage").args[0];
  assert.notEqual(sampled, source);
  assert.notEqual(sampled, output);
  assert.equal(sampled.calls[0].args[0], source);
  const mask = (canvas) => canvas.calls.find((call) => call.name === "fillRect").args;
  assert.deepEqual(mask(sampled), [171, 145, 6, 12]);
  assert.deepEqual(mask(sampled), mask(output));
});

test("area mosaic switches modes without changing geometry and keeps its style history", (t) => {
  canvasFixture(t);
  const { drag, api, scene } = fixture(t, "mosaic");
  drag([25, 24], [130, 65]);
  const box = scene().items[0].frame;
  const inspect = () => api.inspector.value;
  assert.equal(inspect().style.mosaicMode, "pixelate");
  api.setStyle({ mosaicMode: "blur" });
  assert.ok(inspect().fields.includes("blockSize"));
  assert.ok(!inspect().fields.includes("color"));
  api.setStyle({ mosaicMode: "solid" });
  assert.equal(scene().items[0].frame, box);
  assert.ok(inspect().fields.includes("color"));
  assert.ok(!inspect().fields.includes("blockSize"));
  api.setStyle({ color: "#263145" });
  const out = api.render();
  assert.equal(out.calls.filter((c) => c.name === "drawImage").length, 1);
  assert.deepEqual(out.calls.find((c) => c.name === "fillRect").args, [110, 88, 210, 82]);
  api.undo(); api.undo();
  assert.equal(inspect().style.mosaicMode, "blur");
  api.undo();
  assert.equal(inspect().style.mosaicMode, "pixelate");
  api.redo(); api.redo(); api.redo();
  assert.equal(inspect().style.color, "#263145");
  assert.equal(usePreferences().get("mosaic").mosaicMode, "solid");
  assert.deepEqual(sanitize({ mosaicMode: "unknown" }), {});
});

test("freehand solid cover retains the stroke through mode changes and is sampled by the lens", async (t) => {
  canvasFixture(t);
  const { api, drag, props, scene } = fixture(t, "mosaic");
  api.setStyle({ brush: true });
  api.setStyle({ mosaicMode: "solid" });
  drag([35, 45], [150, 55]);
  const path = scene().items[0].points;
  assert.equal(path.length, 2);
  props.tool = "select";
  await nextTick();
  drag([65, 48]);
  api.setStyle({ mosaicMode: "blur" });
  assert.equal(scene().items[0].points, path);
  api.undo();
  props.tool = "magnify";
  await nextTick();
  drag([25, 25], [110, 110]);
  const sample = api.render().calls.find((c) => c.name === "drawImage").args[0];
  assert.notEqual(sample, props.source);
  assert.ok(sample.calls.some((c) => c.name === "arc"));
  assert.ok(sample.calls.some((c) => c.name === "fill"));
});

test("elbow connectors hit their two legs instead of the original diagonal", () => {
  const style = { ...usePreferences().get("arrow"), elbow: true };
  const mark = { id: 1, kind: "arrow", frame: lineFrame(point(12, 50), point(80, 110)), style };
  for (const [x, y] of [[45, 50], [80, 50], [80, 72]]) {
    assert.ok(hit(mark, point(x, y), 1));
    assert.ok(intersectsMark(mark, rect(x - 2, y - 2, 4, 4)));
  }
  assert.equal(hit(mark, point(46, 80), 1), false);
  assert.equal(intersectsMark(mark, rect(44, 78, 4, 4)), false);
});

test("translucent shape styles cannot carry over to solid privacy masks", () => {
  const prefs = usePreferences();
  prefs.remember("rect", { corner: true, opacity: 25 });
  assert.equal(prefs.get("rect").opacity, 25);
  assert.equal(prefs.get("mosaic").opacity, 100);
  assert.deepEqual(sanitize({ family: "unsupported", outline: true, opacity: 134 }), { outline: true, opacity: 100 });
});

const presetPatch = (marker) => {
  const { color, width, opacity } = markerPresets.find((p) => p.key === marker);
  return { marker, color, width, opacity };
};
const highlight = (marker, points, width = 4) => drawMark({
  id: 1, tool: "highlight", style: { ...prefs.get("highlight"), marker, width }, points,
}, points.at(-1), false, 2);

test("legacy defaults snap to available presets without leaking markers to other tools or mixed selections", async (t) => {
  const key = "ipaste.capture.annotation-styles.v1";
  const previous = storage.get(key);
  t.after(() => previous ? storage.set(key, previous) : storage.delete(key));
  const legacy = { width: 37, color: "#ff9450", opacity: 27 };
  storage.set(key, JSON.stringify({ highlight: legacy, pen: { marker: "wave" }, arrow: { color: "#1085ff", width: 7 },
    text: { fontSize: 25, family: "ink" }, magnify: { zoom: 2.7 }, mosaic: { blockSize: 21 } }));
  const settings = usePreferences();
  assert.deepEqual(settings.get("highlight"), { ...prefs.get("highlight"), width: 36, color: "#ff9650", opacity: 20 });
  assert.equal(settings.get("arrow").width, 8);
  assert.equal(settings.get("arrow").color, "#1285ff");
  assert.equal(settings.get("text").fontSize, 24);
  assert.equal(settings.get("text").family, "ink");
  assert.equal(settings.get("magnify").zoom, 3);
  assert.equal(settings.get("mosaic").blockSize, 22);
  for (const kind of ["rect", "arrow", "pen", "line", "mosaic", "text"]) {
    settings.remember(kind, { marker: "brush" });
    assert.ok(!("marker" in settings.get(kind)));
    assert.ok(!styleFields(kind, settings.get(kind)).includes("marker"));
  }
  settings.persist();
  assert.ok(!storage.get(key).includes("marker"));
  assert.deepEqual(sanitize({ marker: true }), {});
  assert.deepEqual(sanitize({ marker: "unknown", width: 200 }), { width: 96 });
  const { props, api, scene, drag } = fixture(t, "highlight");
  assert.ok(api.inspector.value.fields.includes("marker"));
  api.setStyle(presetPatch("brush"));
  drag([10, 10], [80, 10]);
  props.tool = "pen";
  await nextTick();
  drag([10, 30], [80, 30]);
  api.selectAll();
  assert.ok(!api.inspector.value.fields.includes("marker"));
  api.setStyle({ marker: "felt" });
  assert.equal(scene().items[0].style.marker, "brush");
  assert.ok(!("marker" in scene().items[1].style));
  assert.equal(usePreferences().get("highlight").marker, "brush");
});

test("a new capture starts with a 3px pen while preserving color and other tool widths", t => {
  const key = "ipaste.capture.annotation-styles.v1";
  const previous = storage.get(key);
  t.after(() => previous ? storage.set(key, previous) : storage.delete(key));
  storage.set(key, JSON.stringify({ pen: { color: "#1285ff", width: 6 }, arrow: { width: 8 } }));
  const settings = usePreferences();
  assert.equal(settings.get("pen").width, 3);
  settings.remember("pen", { width: 10 });
  settings.persist();
  assert.equal(settings.get("pen").width, 10);
  const next = usePreferences();
  assert.equal(next.get("pen").width, 3);
  assert.equal(next.get("pen").color, "#1285ff");
  assert.equal(next.get("arrow").width, 8);
});

test("retired underlines do not turn the replacement nib into opaque hairlines", (t) => {
  const key = "ipaste.capture.annotation-styles.v1";
  const previous = storage.get(key);
  t.after(() => previous ? storage.set(key, previous) : storage.delete(key));
  for (const marker of ["double", "wave", "dots"]) {
    storage.set(key, JSON.stringify({ highlight: { marker, width: 2, opacity: 90 }, arrow: { width: 8 } }));
    const settings = usePreferences();
    assert.deepEqual(settings.get("highlight"), prefs.get("highlight"));
    assert.equal(settings.get("arrow").width, 8);
  }
});

test("brush cursor tracks the true bitmap width, not HUD zoom, and stays outside the scene", async (t) => {
  const { props, api, pointer, event, scene } = fixture(t, "highlight");
  props.controlZoom = 2;
  for (const preset of markerPresets) {
    api.setStyle(presetPatch(preset.key));
    pointer.hover(event(20, 40));
    assert.equal(pointer.cursor.value, "none");
    assert.equal(pointer.brush.value.style.width, `${preset.width * props.scale}px`);
    assert.equal(pointer.brush.value.style.borderRadius, ["chisel", "flat"].includes(preset.key) ? "0" : "50%");
    assert.equal(scene().items.length, 0);
  }
  api.setStyle(presetPatch("flat"));
  pointer.down(event(20, 40));
  pointer.move(event(20, 70));
  assert.ok(pointer.brush.value.style.transform.endsWith(`rotate(${Math.PI / 2}rad)`));
  pointer.up(event(20, 70));
  assert.equal(pointer.cursor.value, "none");
  assert.equal(scene().items.length, 1);
  pointer.leave();
  assert.equal(pointer.brush.value, undefined);
  props.scale = 1.5;
  for (const [tool, width] of [["pen", 3], ["rect", 8], ["ellipse", 2], ["line", 1], ["arrow", 12], ["mosaic", 48]]) {
    props.tool = tool;
    await nextTick();
    if (tool === "mosaic") api.setStyle({ brush: true });
    api.setStyle({ width });
    pointer.move(event(20, 40));
    assert.equal(pointer.brush.value.style.width, `${width * props.scale}px`);
    pointer.move(event(20, 40, { pointerType: "touch" }));
    assert.equal(pointer.brush.value, undefined);
  }
  api.setStyle({ brush: false });
  pointer.move(event(15, 15));
  assert.equal(pointer.brush.value, undefined);
});

test("wide markers follow the tip exactly, including hand bends and reversals", (t) => {
  for (const { key } of markerPresets) {
    const { api, pointer, event, scene } = fixture(t, "highlight");
    api.setStyle(presetPatch(key));
    pointer.down(event(10, 20));
    pointer.move(event(90, 23, { getCoalescedEvents: () => [event(60, 18)] }));
    const preview = pointer.preview().scene.items.at(-1);
    assert.equal(preview.points.length, 3);
    pointer.up(event(90, 23));
    assert.deepEqual(scene().items.at(-1), preview);
    assert.equal(highlight(key, [origin, point(90, 0), point(40, 0)]).points.length, 3);
    pointer.down(event(10, 70));
    pointer.move(event(30, 130));
    pointer.up(event(110, 95, { shiftKey: true }));
    const straight = scene().items.at(-1);
    assert.equal(straight.points.length, 2);
    assert.equal(straight.frame.angle, Math.atan2(25, 100));
  }
});

test("six different nibs render even with identical color, opacity and width; samples respect logical dimensions", (t) => {
  const canvas = canvasFixture(t);
  const shapes = new Set();
  for (const preset of markerPresets) {
    const m = highlight(preset.key, [origin, point(120, 0)]);
    const preview = canvas();
    createPainter()(preview.getContext("2d"), {}, bounds, [m]);
    const commands = preview.calls.filter((c) => ["stroke", "fill", "lineTo", "moveTo", "arc"].includes(c.name));
    shapes.add(JSON.stringify(commands));
    const strokes = commands.filter((c) => c.name === "stroke");
    if (preset.key === "chisel") assert.equal(strokes[0].cap, "square");
    if (preset.key === "soft") {
      assert.ok(strokes.length > 2 && strokes[0].width > strokes.at(-1).width);
      const alpha = strokes.reduce((a, c) => 1 - (1 - a) * (1 - c.alpha), 0);
      assert.ok(Math.abs(alpha - m.style.opacity / 100) < 1e-8);
    }
    if (preset.key === "flat") assert.ok(strokes.length > 1 && strokes.every(s => s.cap === "square"));
    if (preset.key === "wash") assert.ok(strokes.length > 6);
    if (preset.key === "felt") assert.equal(strokes.length, 7);
    const sample = canvas(96, 44);
    drawMarkerSample(sample.getContext("2d"), preset.key, "#13579b", 48, 22);
    assert.deepEqual(sample.calls.find((c) => c.name === "translate").args, [24, 11]);
    assert.equal(sample.calls[0].name, "save");
    assert.equal(sample.calls.at(-1).name, "restore");
    assert.ok(sample.calls.some((c) => c.color === "#13579b"));
    assert.ok(!sample.calls.some((c) => ["scale", "clearRect", "drawImage"].includes(c.name)));
    const tap = highlight(preset.key, [point(45, 60)]);
    assert.ok(hit(tap, point(45, 60), 0));
  }
  assert.equal(shapes.size, 6);
});

test("marker picking and marquee follow ink, including broad corners and rotated bands", () => {
  const path = [point(100, 100), point(240, 100)];
  const check = (m, x, y, expected) => {
    assert.equal(hit(m, point(x, y), 0), expected);
    assert.equal(intersectsMark(m, rect(x - 0.1, y - 0.1, 0.2, 0.2)), expected);
  };
  check(highlight("chisel", path, 20), 91, 91, true);
  check(highlight("soft", path, 20), 91, 91, false);
  check(highlight("flat", path, 20), 91, 91, true);
  check(highlight("wash", path, 20), 91, 91, false);
  const felt = highlight("felt", path, 20);
  check(felt, 166, 109, true);
  check(felt, 166, 112, false);
  const items = [felt], scene = fullSelection(items);
  const handle = controls(items, bounds, 1).handles.find((h) => h.type === "rotate");
  const rotated = transform({ scene, items, start: handle.point, handle }, point(240, 100), true).items[0];
  check(rotated, 166, 37, true);
  check(rotated, 182, 37, false);
  const ink = (m) => markerStrokes(m.frame, m.points, m.style);
  assert.equal(ink(rotated), ink(felt));
  const resize = controls([rotated], bounds, 1).handles.find((h) => h.type === "endpoint" && h.x === 1);
  const resized = transform({ scene: fullSelection([rotated]), items: [rotated], start: resize.point, handle: resize },
    add(resize.point, point(0, 56)), false).items[0];
  assert.equal(resized.points, felt.points);
  assert.notEqual(ink(resized), ink(felt));
  check(resized, 166, 205, true);
});

test("preset swaps and width/opacity changes undo atomically; preview and export replay the same freehand ink", (t) => {
  const canvas = canvasFixture(t);
  const { props, scene, api, event, pointer } = fixture(t, "highlight");
  api.setStyle(presetPatch("brush"));
  pointer.down(event(10, 20));
  pointer.move(event(65, 50, { getCoalescedEvents: () => [event(30, 40), event(46, 16)] }));
  pointer.up(event(135, 35));
  const original = scene().items[0];
  api.selectAll();
  api.setStyle(presetPatch("chisel"));
  const chisel = scene().items[0];
  assert.equal(chisel.points, original.points);
  assert.equal(chisel.frame, original.frame);
  api.setStyle({ opacity: 60, width: 16 });
  const stroke = api.render().calls.find((c) => c.name === "stroke");
  assert.equal(stroke.width, 16);
  assert.equal(stroke.alpha, 0.6);
  api.undo();
  assert.equal(scene().items[0], chisel);
  api.undo();
  assert.equal(scene().items[0], original);
  const paint = createPainter();
  for (const preset of markerPresets) {
    const m = { ...original, style: { ...original.style, ...presetPatch(preset.key) } };
    const a = canvas();
    paint(a.getContext("2d"), props.source, props.bounds, [m]);
    const out = composite(props.source, props.bounds, [{ ...m, points: m.points.map((p) => ({ ...p })) }]);
    assert.deepEqual(a.calls, out.calls.slice(0, -1));
  }
  const preview = canvas();
  paint(preview.getContext("2d"), props.source, props.bounds, scene().items);
  props.scale = 2;
  assert.deepEqual(api.render().calls.slice(0, -1), preview.calls);
  api.redo(); api.redo();
  assert.equal(scene().items[0].style.marker, "chisel");
  assert.equal(scene().items[0].style.width, 16);
  assert.equal(scene().items[0].style.opacity, 60);
});

test("native nib paths reuse geometry across rotation and rebuild for a new width", (t) => {
  canvasFixture(t);
  const previous = globalThis.Path2D;
  t.after(() => {
    if (previous) globalThis.Path2D = previous;
    else delete globalThis.Path2D;
  });
  globalThis.Path2D = class {
    path = [];
    moveTo(x, y) { this.path.push([x, y]); }
    lineTo(x, y) { this.path.push([x, y]); }
  };
  const m = highlight("felt", [origin, point(35, 35), point(60, -20), point(90, 10)]);
  const path = (item) => composite({}, bounds, [item]).calls.filter((c) => c.name === "stroke").at(-1).args[0];
  const initial = path(m);
  assert.ok(initial.path.length > 10);
  assert.equal(path({ ...m, frame: { ...m.frame, angle: Math.PI / 3 } }), initial);
  const thicker = path({ ...m, style: { ...m.style, width: 12 } });
  assert.notEqual(thicker, initial);
  assert.ok(thicker.path.length < initial.path.length);
});
