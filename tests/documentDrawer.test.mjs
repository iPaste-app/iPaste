import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { icons, readAppearance } from "../src/documents/dockAppearance.ts";

import { leftPopupPosition } from "../src/documents/popupPosition.ts";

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

test("the selection menu follows the writing viewport without being clipped by it", () => {
  const editor = source("DocumentEditor.vue");
  assert.match(editor, /ref="writing"\s+class="note-writing"/);
  assert.match(editor, /<BubbleMenu\s[^>]*:append-to="page"[^>]*scrollTarget: writing/);
  assert.match(editor, /<section ref="page"[^>]*>[\s\S]*?<div class="note-toolbar"/);
});

test("each dock icon survives a settings round trip without a frame preference", () => {
  const assets = readdirSync(new URL("../src/documents/assets/", import.meta.url))
    .filter(name => name.startsWith("dock-")).sort();
  assert.deepEqual(assets, icons.map(id => `dock-${id}.png`).sort());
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
    '{"icon":"nib"}',
    '{"icon":"journal"}',
    '{"icon":"memo"}',
    '{"icon":"clip","shape":"seam"}',
  ])
    assert.deepEqual(readAppearance(raw), { icon: "quill" });
});

test("row popup opens left without moving the list, and fits at the last visible row", () => {
  const drawer = { width: 294, height: 260 },
    popup = { width: 158, height: 100 };
  assert.deepEqual(leftPopupPosition({ left: 246, top: 80 }, drawer, popup), {
    left: 84,
    top: 80,
  });
  assert.deepEqual(leftPopupPosition({ left: 246, top: 238 }, drawer, popup), {
    left: 84,
    top: 154,
  });
});

test("long destination list stays inside a short drawer", () => {
  assert.deepEqual(
    leftPopupPosition(
      { left: 140, top: 94 },
      { width: 200, height: 160 },
      { width: 145, height: 148 },
    ),
    { left: 6, top: 6 },
  );
});
