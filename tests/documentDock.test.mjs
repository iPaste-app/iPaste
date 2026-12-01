import test from "node:test";
import assert from "node:assert/strict";
import {
  edgeAt,
  tabBounds,
  remember,
  resume,
} from "../src/documents/dockGeometry.ts";
const area = {
  position: { x: -1920, y: 40 },
  size: { width: 1920, height: 1040 },
};
test("snap band scales with DPI and ignores windows away from an edge", () => {
  const base = { x: -800, y: 100, width: 490, height: 430 };
  assert.equal(edgeAt(base, area, 1), null);
  assert.equal(edgeAt({ ...base, x: -1900 }, area, 1), null);
  assert.equal(edgeAt({ ...base, x: -1900 }, area, 2), "left");
  assert.equal(edgeAt({ ...base, x: -485 }, area, 1), "right");
});
test("explicit left and right collapse restore editor position, not tab origin", () => {
  for (const r of [
    { x: -1600, y: 170, width: 420, height: 500 },
    { x: -660, y: 140, width: 520, height: 700 },
  ]) {
    const side = edgeAt(r, area, 1, true);
    const tab = tabBounds(side, r.y + r.height / 2, area, 1);
    assert.deepEqual(
      resume(remember(r, tab, side, area, 1), tab.y, side, area, 1),
      r,
    );
  }
});
test("moving tab along edge moves restored editor but never behind taskbar", () => {
  const r = { x: -1920, y: 40, width: 490, height: 430 },
    t = tabBounds("left", 255, area, 1),
    s = remember(r, t, "left", area, 1);
  assert.equal(resume(s, t.y + 100, "left", area, 1).y, 140);
  assert.equal(resume(s, 1080, "left", area, 1).y, 650);
});
test("different monitors restore logical dimensions within the new work area", () => {
  const r = { x: -800, y: 130, width: 600, height: 470 },
    t = tabBounds("right", 365, area, 1);
  const other = {
    position: { x: 0, y: -400 },
    size: { width: 1600, height: 1000 },
  };
  const restored = resume(
    remember(r, t, "right", area, 1),
    -200,
    "right",
    other,
    2,
  );
  assert.equal(restored.width, 1200);
  assert.equal(restored.height, 940);
  assert(
    restored.x >= 0 &&
      restored.y >= -400 &&
      restored.y + restored.height <= 600,
  );
});
