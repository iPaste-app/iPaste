import assert from "node:assert/strict";
import test from "node:test";
import { fitsCanvas } from "../src/capture/geometry.ts";
import { arrange, defaults, paint, ratios } from "../src/capture/studio/composition.ts";
import { frameInset } from "../src/capture/studio/frames.ts";
import { backdrops } from "../src/capture/studio/backgrounds.ts";

const a = { width: 100, height: 80 }, b = { width: 200, height: 40 };
const join = { ...defaults(a, true), padding: 10, gap: 5 };

test("strips align original pixels on the cross axis or scale proportionally to the largest side", () => {
  for (const [i, align] of ["start", "center", "end"].entries()) {
    const column = arrange([a, b], { ...join, align });
    const row = arrange([a, b], { ...join, direction: "horizontal", align });
    assert.deepEqual(column.frames[0], { ...a, x: 10 + 50 * i, y: 10 });
    assert.deepEqual(row.frames[1], { ...b, x: 115, y: 10 + 20 * i });
  }
  const column = arrange([a, b], { ...join, equal: true });
  assert.deepEqual(column.frames, [{ x: 10, y: 10, width: 200, height: 160 }, { x: 10, y: 175, ...b }]);
  assert.deepEqual([column.width, column.height], [220, 225]);
  const row = arrange([a, b], { ...join, equal: true, direction: "horizontal" });
  assert.deepEqual(row.frames[1], { x: 115, y: 10, width: 400, height: 80 });
  assert.deepEqual([row.width, row.height], [525, 100]);
});

test("grid is row-major, centers intact images in each cell, and avoids empty trailing columns", () => {
  const settings = { ...join, direction: "grid" };
  const grid = arrange([a, b, a], settings);
  assert.deepEqual([grid.width, grid.height], [425, 185]);
  assert.deepEqual(grid.frames, [{ ...a, x: 60, y: 10 }, { ...b, x: 215, y: 30 }, { ...a, x: 60, y: 95 }]);
  assert.deepEqual(arrange([a, b], { ...settings, columns: 6 }), arrange([a, b], settings));
  assert.deepEqual(arrange([a], settings).frames, [{ ...a, x: 10, y: 10 }]);
});

test("all aspect ratios enclose the complete image and frame with integer, balanced margins", () => {
  for (const source of [a, { width: 1071, height: 2221 }, { width: 1, height: 2 }]) {
    for (const frame of ["plain", "light", "dark", "glass"]) for (const ratio of ratios) {
      const { rim, bar } = frameInset(source.width, frame);
      const settings = { ...defaults(source, false), frame, ratio, padding: 17 };
      const { width, height, frames: [f] } = arrange([source], settings);
      assert.deepEqual([f.width, f.height], [source.width, source.height]);
      assert.ok(Object.values(f).every(Number.isInteger));
      const left = f.x - rim, top = f.y - rim - bar;
      assert.ok(left >= 17 && top >= 17);
      assert.ok(Math.abs(width - f.x - f.width - rim - left) <= 1);
      assert.ok(Math.abs(height - f.y - f.height - rim - top) <= 1);
      if (ratio === "auto") assert.deepEqual([left, top], [17, 17]);
      else {
        const [w, h] = ratio.split(":").map(Number);
        assert.equal(width * h, height * w);
      }
    }
  }
});

// Record the drawing commands, including the gradient stops and frame clipping,
// without importing a DOM, a native graphics library, or the capture window.
function recorder() {
  const calls = [];
  const ctx = new Proxy({}, { get: (_, name) => (...args) => { calls.push([name, ...args]); return ctx; } });
  const canvas = { width: 0, height: 0, getContext: () => ctx };
  return { calls, canvas };
}

test("crop-to-fill clips the source symmetrically rather than stretching it", () => {
  const { canvas, calls } = recorder();
  paint(canvas, [a, b], { ...join, direction: "grid", crop: true });
  assert.deepEqual(calls.filter(([op]) => op === "drawImage"), [
    ["drawImage", a, 0, 20, 100, 40, 10, 10, 200, 80],
    ["drawImage", b, 50, 0, 100, 40, 215, 10, 200, 80],
  ]);
});

test("all artwork is deterministic; preview and export use identical paths at document resolution", () => {
  const plans = new Set();
  for (const { id } of backdrops) {
    const settings = { ...defaults(a, false), frame: "dark", background: id };
    const full = recorder(), preview = recorder();
    paint(full.canvas, [a], settings);
    paint(preview.canvas, [a], settings, { x: 0, y: 0, width: 65, height: 56, scale: .5 });
    assert.deepEqual([preview.canvas.width, preview.canvas.height], [65, 56]);
    assert.deepEqual(preview.calls[2], ["setTransform", .5, 0, 0, .5, -0, -0]);
    assert.deepEqual(preview.calls.slice(3), full.calls.slice(3));
    assert.equal(full.calls.filter(([op]) => op === "save").length, full.calls.filter(([op]) => op === "restore").length);
    plans.add(JSON.stringify(full.calls));
  }
  assert.equal(plans.size, backdrops.length);
});

test("transparent joins avoid a fill and cull off-screen images; oversized results never resize the destination", () => {
  const { canvas, calls } = recorder();
  const tall = { width: 300, height: 18000 };
  const style = defaults(tall, true);
  const images = [tall, { ...tall }];
  assert.equal(fitsCanvas(arrange(images, style)), false);
  assert.throws(() => paint(canvas, images, style), RangeError);
  assert.equal(canvas.height, 0);
  paint(canvas, images, style, { x: 10, y: 28000, width: 90, height: 200, scale: 1 });
  assert.deepEqual([canvas.width, canvas.height], [90, 200]);
  assert.ok(!calls.some(([op]) => op.startsWith("fill")));
  const draws = calls.filter(([op]) => op === "drawImage");
  assert.equal(draws.length, 1);
  assert.equal(draws[0][1], images[1]);
});
