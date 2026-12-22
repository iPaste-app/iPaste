import type { Component } from "vue";
import { desktopPlatform } from "../lib/platform";
import type { AnnotationTool } from "./annotations/types";
import { tools, type ToolbarAction, type ToolbarKey } from "./tools";
import { tr } from "./text";

export type { ToolbarKey, ToolbarAction };
export type ToolbarGroup = "markup" | "actions";
export type ToolbarEntry = { key: ToolbarKey; visible: boolean };
export type ToolbarLayout = Record<ToolbarGroup, ToolbarEntry[]>;
export const layoutStorage = "ipaste.capture.toolbar.v2";
const legacyStorage = "ipaste.capture.tools";
const markup: AnnotationTool[] = [
  "none", "select", "rect", "ellipse", "arrow", "pen", "highlight", "text", "number", "mosaic",
  "line", "magnify", "spotlight", "bubble", "measure",
];
const actions: ToolbarAction[] = [
  "ocr", "scroll", "pin", "save", "paste", "category", "document", "style", "join", "gif", "video", "reselect", "size",
];
const desktopOnly = new Set<ToolbarKey>(["scroll", "gif", "video", "reselect"]);

export function toolbarItem<K extends ToolbarKey>(key: K): { key: K; name: string; icon: Component } {
  const [icon, zh, en] = tools[key];
  return { key, icon, name: tr(zh, en) };
}

export function isSupported(key: ToolbarKey, edited = false) {
  const platform = desktopPlatform();
  if (key === "ocr") return platform.supportsImageOcr;
  if (key === "paste" && platform.isWayland) return false;
  return !(edited && desktopOnly.has(key));
}

export function defaultLayout(): ToolbarLayout {
  return {
    markup: markup.map((key, i) => ({ key, visible: i < 10 })),
    actions: actions.map((key, i) => ({ key, visible: i < 4 })),
  };
}

// Keep unavailable items in the saved layout, but never let damaged preferences
// duplicate a button, move it into the wrong group or swallow newly added tools.
function normalize(input: unknown, defaults: ToolbarEntry[]) {
  if (!Array.isArray(input)) return defaults;
  const missing = new Set(defaults.map(item => item.key));
  const valid: ToolbarEntry[] = [];
  for (const entry of input) {
    if (typeof entry?.visible === "boolean" && missing.delete(entry.key)) {
      valid.push({ key: entry.key, visible: entry.visible });
    }
  }
  return valid.concat(defaults.filter(entry => missing.has(entry.key)));
}

export function loadLayout(): ToolbarLayout {
  const defaults = defaultLayout();
  try {
    const stored = JSON.parse(localStorage.getItem(layoutStorage) ?? "null");
    if (stored) return {
      markup: normalize(stored.markup, defaults.markup),
      actions: normalize(stored.actions, defaults.actions),
    };
    const old: unknown = JSON.parse(localStorage.getItem(legacyStorage) ?? "null");
    if (Array.isArray(old)) {
      const entries = old.map(key => ({ key, visible: true }));
      defaults.markup = normalize(entries, defaults.markup.map(({ key }) => ({ key, visible: false })));
    }
  } catch { /* Invalid settings should never prevent capture. */ }
  return defaults;
}

export function saveLayout(layout: ToolbarLayout) {
  localStorage.setItem(layoutStorage, JSON.stringify(layout));
}

// Max fixed footprint: padding, grip, 3 separators, 2 menus, 2 pairs and both screen margins.
export const dockMinWidth = 12 + 18 + 3 * 15 + 2 * 34 + 2 * 70 + 22;
// Narrow displays collapse secondary shortcuts into menus, never onto a second row.
export function fitToolbar(layout: ToolbarLayout, width: number, edited: boolean) {
  const markup = layout.markup.map(entry => entry.key as AnnotationTool);
  const actions = layout.actions.filter(entry => isSupported(entry.key, edited));
  const preferred = layout.markup.filter(entry => entry.visible).map(entry => entry.key as AnnotationTool);
  const quick = actions.filter(entry => entry.visible).map(entry => entry.key as ToolbarAction);
  const slots = Math.max(0, Math.floor((width - dockMinWidth) / 36));
  const reserve = Math.min(quick.length, Math.floor(slots / 3));
  const shown = preferred.slice(0, slots - reserve);
  const buttons = quick.slice(0, slots - shown.length);
  const more = actions.map(entry => entry.key as ToolbarAction).filter(key => !buttons.includes(key));
  const extraTools = markup.filter(key => !shown.includes(key));
  return { shown, buttons, extraTools, more };
}
