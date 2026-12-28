import test from "node:test";
import assert from "node:assert/strict";
import { placeTooltip, tooltipWidth } from "../src/lib/tooltipPlacement.ts";
import { installTooltipOverflowGuard } from "../src/lib/tooltips.ts";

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

test("the default fallback caps the real wrapped tooltip rather than dropping its final line", () => {
  const pin = { ...dock, width: 128 };
  assert.equal(tooltipWidth(pin), 112);
  const b = place(pin, {left:48, top:14, right:80, bottom:46}, 112, 57);
  assert.equal(b.side, "inside");
  assert.ok(b.zoom < 1);
});

test("pin strips suppress hints on native shelves and never fall back onto the button row", t => {
  const listeners = {}, row = { dataset: {} }, visible = "global-tooltip-visible";
  class Button {
    dataset = { tooltip: "更多操作" };
    closest(selector) {
      if (selector === "[data-tooltip-placement]") return row;
      return selector.includes("[data-tooltip]") ? this : null;
    }
    getBoundingClientRect() { return { left: 34, right: 62, top: 6, bottom: 34, width: 28, height: 28 }; }
  }
  const target = new Button(), classes = new Set();
  globalThis.Element = Button;
  globalThis.window = new EventTarget();
  globalThis.document = {
    addEventListener(name, fn) { listeners[name] = fn; }, contains: node => node === target,
    documentElement: { clientWidth: 96 }, body: { append() {} },
    createElement: () => ({
      offsetWidth: 68, offsetHeight: 29, append() {}, style: { setProperty() {} },
      classList: { add: key => classes.add(key), remove: key => classes.delete(key), toggle() {} },
    }),
  };
  t.after(() => { delete globalThis.Element; delete globalThis.window; delete globalThis.document; });
  installTooltipOverflowGuard();
  const hover = () => listeners.pointerover({ type: "pointerover", target });
  window.innerHeight = 160;
  row.dataset.tooltipPlacement = "none";
  hover();
  assert.equal(classes.has(visible), false, "a clipped shelf has no tooltip surface even in a tall window");
  row.dataset.tooltipPlacement = "vertical";
  hover();
  assert.equal(classes.has(visible), true);
  window.innerHeight = 60;
  window.dispatchEvent(new Event("resize"));
  assert.equal(classes.has(visible), false, "an old hint must disappear as the pin shrinks");
  document.documentElement.clientWidth = 240;
  hover();
  assert.equal(classes.has(visible), false, "a sideways hint would cover adjacent buttons");
  delete row.dataset.tooltipPlacement;
  hover();
  assert.equal(classes.has(visible), true, "other toolbars keep their sideways fallback");
});
