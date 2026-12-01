import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { icons, readAppearance } from "../src/documents/dockAppearance.ts";

const source = (name) =>
  readFileSync(new URL("../src/documents/" + name, import.meta.url), "utf8");

test("opening the library overlays the editing canvas rather than resizing the native window", () => {
  const editor = source("DocumentEditor.vue");
  assert.match(editor, /class="note-workspace"[^>]*>\s*<QuickLibraryDrawer/);
  assert.match(
    source("QuickLibraryDrawer.vue"),
    /\.quick-library\s*\{[^}]*position:\s*absolute/,
  );
  assert.doesNotMatch(editor, /useLibraryDrawer|setPosition\(|setSize\(/);
});

test("each dock icon survives a settings round trip without a frame preference", () => {
  for (const icon of icons)
    assert.deepEqual(readAppearance(JSON.stringify({ icon, shape: "pill" })), {
      icon,
    });
});

test("new installs, retired icon choices and malformed data default to the quill", () => {
  for (const raw of [
    null,
    "broken",
    "null",
    "3",
    "{}",
    '{"icon":"fold"}',
    '{"icon":"clip","shape":"seam"}',
  ])
    assert.deepEqual(readAppearance(raw), { icon: "quill" });
});
