import { shallowRef } from "vue";
import { typefaces } from "./typefaces.ts";
import { markerPresets } from "./markers.ts";
import { colorPresets, defaultPenWidth, fontScale, presetFields, sizePresets } from "./presets.ts";
import type { Kind, Style, ToolStyle } from "./types.ts";

const key = "ipaste.capture.annotation-styles.v1";
const defaults: Omit<Style, "marker"> = {
  color: "#f04444", width: 4, fill: false, dashed: false, bothEnds: false,
  fontSize: fontScale.large, bold: true, italic: false, opacity: 100, zoom: 2,
  family: "system", corner: false, outline: false, elbow: false,
  blockSize: 14, mosaicMode: "pixelate", brush: false, round: true,
};
const { key: marker, color, width, opacity } = markerPresets[0];
const overrides: Partial<Record<Kind, Partial<Style>>> = {
  highlight: { marker, color, width, opacity },
  pen: { width: defaultPenWidth },
  mosaic: { width: 32, color: "#000000" },
  spotlight: { color: "#ffffff", width: 2 },
  measure: { color: "#1285ff", width: 2 },
  magnify: { color: "#ffffff", width: 3 },
  number: { fontSize: fontScale.medium },
  bubble: { color: "#1285ff", fontSize: fontScale.medium, bold: false },
};

const fields: Record<Kind, (keyof Style)[]> = {
  rect: ["color", "width", "fill", "dashed", "corner", "opacity"],
  ellipse: ["color", "width", "fill", "dashed", "opacity"],
  arrow: ["color", "width", "dashed", "bothEnds", "elbow"],
  line: ["color", "width", "dashed", "elbow"],
  pen: ["color", "width"],
  highlight: ["marker", "color", "width", "opacity"],
  text: ["color", "fontSize", "family", "bold", "italic", "fill", "outline"],
  number: ["color", "fontSize"],
  mosaic: ["mosaicMode", "brush", "blockSize", "width", "color"],
  magnify: ["color", "width", "zoom", "round"],
  spotlight: ["color", "width", "round"],
  bubble: ["color", "fontSize", "family", "bold", "italic"],
  measure: ["color", "width"],
};

export function styleFields(kind: Kind, style: ToolStyle) {
  return fields[kind].filter((field) => {
    if (kind === "mosaic") {
      if (field === "width") return style.brush;
      if (field === "color") return style.mosaicMode === "solid";
      if (field === "blockSize") return style.mosaicMode !== "solid";
    }
    if ((kind === "rect" || kind === "ellipse") && style.fill) return field !== "dashed" && field !== "width";
    return true;
  });
}

export const limits = {
  width: [1, 96], fontSize: [8, 240], opacity: [5, 100], zoom: [1.25, 8], blockSize: [4, 64],
} as const;

const allFields = Object.keys({ ...defaults, marker }) as (keyof Style)[];

export function sanitize(patch: Partial<Style>, allowed = allFields): Partial<Style> {
  const valid: Partial<Style> = {};
  for (const field of allowed) {
    const value = patch[field];
    if (field === "color") {
      if (typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value)) valid.color = value.toLowerCase();
    } else if (field === "marker") {
      const preset = markerPresets.find((p) => p.key === value);
      if (preset) valid.marker = preset.key;
    } else if (field === "family") {
      if (typeof value === "string" && Object.prototype.hasOwnProperty.call(typefaces, value)) valid.family = value as Style["family"];
    } else if (field === "mosaicMode") {
      if (value === "pixelate" || value === "blur" || value === "solid") valid.mosaicMode = value;
    } else if (field in limits) {
      if (typeof value !== "number" || !Number.isFinite(value)) continue;
      const name = field as keyof typeof limits;
      const [min, max] = limits[name];
      valid[name] = Math.max(min, Math.min(max, name === "zoom" ? value : Math.round(value)));
    } else if (typeof value === "boolean") {
      Object.assign(valid, { [field]: value });
    }
  }
  return valid;
}

// Old preferences and mixed selections can carry values missing from a tool's
// palette. Snap only the defaults for future marks, never the scene or undo data.
function toolPreferences(kind: Kind, input: Partial<Style>) {
  const style = sanitize(input, fields[kind]);
  const color = style.color;
  if (color) {
    const palette = colorPresets(kind === "highlight");
    if (!palette.some(p => p.color === color)) {
      const channel = (hex: string, i: number) => parseInt(hex.slice(i, i + 2), 16);
      const distance = (hex: string) => [1, 3, 5].reduce((sum, i) => sum + (channel(hex, i) - channel(color, i)) ** 2, 0);
      style.color = palette.reduce((a, b) => distance(a.color) <= distance(b.color) ? a : b).color;
    }
  }
  for (const field of presetFields) {
    const value = style[field];
    if (value === undefined) continue;
    const { values } = sizePresets(field, kind, style.marker, style.mosaicMode === "blur");
    style[field] = values.reduce((a, b) => Math.abs(a - value) <= Math.abs(b - value) ? a : b);
  }
  return style;
}

type Preferences = Partial<Record<Kind, Partial<Style>>>;

// Pen thickness is local to one capture. Keep its color and all other tool
// preferences, but don't restore an old stroke width or save it again.
function persistentStyles(styles: Preferences) {
  if (!styles?.pen) return styles;
  return { ...styles, pen: { ...styles.pen, width: undefined } };
}

// Persist only validated tool settings, never pixels, annotation text or OCR data.
export function usePreferences() {
  const saved = shallowRef<Preferences>({});
  try {
    const data = persistentStyles(JSON.parse(localStorage.getItem(key) || "{}"));
    for (const kind of Object.keys(fields) as Kind[]) {
      const entry = data?.[kind];
      if (!entry) continue;
      // Retired underlines had hairline widths and near-opaque ink. Do not
      // apply those values to a highlighter or reset unrelated preferences.
      if (kind === "highlight" && entry.marker && ["double", "wave", "dots"].includes(entry.marker)) continue;
      saved.value[kind] = toolPreferences(kind, entry);
    }
  } catch { /* Storage may be unavailable in a private webview. */ }

  function get(kind: "highlight"): Style;
  function get(kind: Kind): ToolStyle;
  function get(kind: Kind): ToolStyle {
    return { ...defaults, ...overrides[kind], ...saved.value[kind] };
  }
  function remember(kind: Kind, patch: Partial<Style>) {
    saved.value = { ...saved.value, [kind]: toolPreferences(kind, { ...saved.value[kind], ...patch }) };
  }
  function persist() {
    try { localStorage.setItem(key, JSON.stringify(persistentStyles(saved.value))); } catch { /* Keep session settings. */ }
  }
  return { get, remember, persist };
}
