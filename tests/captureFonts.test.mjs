import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { frame } from "../src/capture/annotations/geometry.ts";
import { font, layout, paintText, textareaStyle } from "../src/capture/annotations/labels.ts";
import { sanitize, usePreferences } from "../src/capture/annotations/styles.ts";
import { inkWeight, typefaces } from "../src/capture/annotations/typefaces.ts";

const families = ["sketch", "script", "ink"];

test("handwriting is offline, licensed and stays below the desktop font budget", () => {
  const notice = readFileSync(new URL("../public/licenses/capture-fonts.txt", import.meta.url), "utf8");
  assert.match(notice, /SIL OPEN FONT LICENSE Version 1.1/);
  let bytes = 0;
  for (const name of ["Excalifont", "InkNote", "SketchPen"]) {
    const data = readFileSync(new URL(`../src/capture/annotations/fonts/${name}.woff2`, import.meta.url));
    assert.equal(data.toString("ascii", 0, 4), "wOF2");
    assert.equal(data.readUInt32BE(8), data.length);
    assert.ok(notice.includes(name));
    bytes += data.length;
  }
  assert.ok(bytes < 900 * 1024, `${bytes} bytes`);
});

test("only known families are saved for text and callouts", () => {
  const prefs = usePreferences();
  for (const family of families) {
    for (const tool of ["text", "bubble"]) {
      prefs.remember(tool, { family });
      assert.equal(prefs.get(tool).family, family);
    }
  }
  for (const family of ["constructor", "__proto__", "toString", "Caveat", null]) {
    assert.deepEqual(sanitize({ family }), {});
  }
});

test("measuring, in-place editing and bitmap export share each hand and stroke weight", t => {
  const ruler = { measureText: () => ({ width: 124 }) };
  globalThis.document = { createElement: () => ({ getContext: () => ruler }) };
  t.after(() => { delete globalThis.document; });
  for (const family of families) for (const bold of [true, false]) {
    const style = { ...usePreferences().get("text"), family, bold };
    const origin = { x: 0, y: 0 };
    const mark = layout({ kind: "text", style, text: "灵感 Aa\n你好", frame: frame(origin, 0, 0) }, origin);
    const css = textareaStyle(mark, origin, .5);
    const lines = [], widths = [];
    const ctx = { strokeText() { widths.push(this.lineWidth); }, fillText(line) { lines.push(line); } };
    paintText(ctx, mark, false);
    assert.ok(font(style).endsWith(typefaces[family]));
    assert.equal(ruler.font, css.font);
    assert.equal(css.font, ctx.font);
    assert.deepEqual(lines, ["灵感 Aa", "你好"]);
    const width = parseFloat(css.WebkitTextStrokeWidth);
    assert.deepEqual(widths, family === "ink" ? [width, width] : []);
  }
  assert.ok(inkWeight("ink", 24, true) < inkWeight("ink", 24, false));
});
