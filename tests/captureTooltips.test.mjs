import test from "node:test";
import assert from "node:assert/strict";
import { placeTooltip, tooltipWidth } from "../src/lib/tooltipPlacement.ts";

const dock = { x: 0, y: 0, width: 304, height: 60, zoom: 1 };
function place(view, target, w, h) {
  const box = placeTooltip(view, target, w, h);
  assert.ok(box.center - w / 2 * box.zoom >= view.x * view.zoom);
  assert.ok(box.center + w / 2 * box.zoom <= (view.x + view.width) * view.zoom);
  assert.ok(box.top >= view.y * view.zoom);
  assert.ok(box.top + h * box.zoom <= (view.y + view.height) * view.zoom);
  return box;
}

test("60px live controls place descriptions to the side instead of clipping them vertically", () => {
  for (const x of [164, 202, 257]) {
    const b = place(dock, { left:x, right:x+32, top:14, bottom:46 }, 134, 29);
    assert.equal(b.side, "left");
    assert.equal(b.zoom, 1);
    assert.ok(b.center + 67 < x);
  }
  assert.equal(place(dock, { left:18, right:50, top:14, bottom:46 }, 160, 29).side, "right");
});

test("mixed display scaling, parent offsets and localized multi-line labels stay inside their actual monitor", () => {
  for (const zoom of [0.5, 1, 1.25, 1.5, 2]) {
    const view = { x: 1640, y: 503, width: 1080, height: 724, zoom };
    for (const dx of [0, 320, 1048]) for (const dy of [0, 334, 692]) {
      const x = (view.x + dx) * zoom, y = (view.y + dy) * zoom;
      const b = place(view, { left:x, right:x+32*zoom, top:y, bottom:y+32*zoom }, 256, 87);
      assert.equal(b.side, dy > 600 ? "top" : "bottom");
      assert.equal(b.zoom, zoom);
    }
  }
});

test("short pin windows cap the real wrapped tooltip rather than dropping its final line", () => {
  const pin = { ...dock, width: 128 };
  assert.equal(tooltipWidth(pin), 112);
  const b = place(pin, {left:48, top:14, right:80, bottom:46}, 112, 57);
  assert.equal(b.side, "inside");
  assert.ok(b.zoom < 1);
});