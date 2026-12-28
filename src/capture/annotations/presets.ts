import { markerPresets } from "./markers.ts";
import type { Inspector, MarkerStyle } from "./types.ts";

const colors = [
  { color: "#f04444", tone: ["红色", "Red"] }, { color: "#ff902e", tone: ["橙色", "Orange"] },
  { color: "#ffdb32", tone: ["黄色", "Yellow"] }, { color: "#20bf78", tone: ["绿色", "Green"] },
  { color: "#1285ff", tone: ["蓝色", "Blue"] }, { color: "#9756eb", tone: ["紫色", "Violet"] },
  { color: "#000000", tone: ["黑色", "Black"] }, { color: "#ffffff", tone: ["白色", "White"] },
] as const;

export function colorPresets(highlight = false): readonly { color: string; tone: readonly [string, string] }[] {
  return highlight ? markerPresets : colors;
}

export const presetFields = ["width", "fontSize", "blockSize", "opacity", "zoom"] as const;
export type PresetField = typeof presetFields[number];
export const defaultPenWidth = 3;
export const fontScale = { small: 24, medium: 32, large: 48, extraLarge: 64 } as const;
export const fontSizeLabels: Readonly<Record<number, readonly [string, string]>> = {
  [fontScale.small]: ["小", "S"], [fontScale.medium]: ["中", "M"],
  [fontScale.large]: ["大", "L"], [fontScale.extraLarge]: ["超大", "XL"],
};
const fontSizes = Object.values(fontScale);
type Sample = "dot" | "font" | "blocks" | "blur" | "opacity" | "zoom";

function steps(sample: Sample, values: number[]) {
  return { sample, values };
}

export function sizePresets(field: PresetField, kind: Inspector["kind"], marker?: MarkerStyle, blur = false) {
  if (field === "fontSize") return steps("font", fontSizes);
  if (field === "blockSize") return steps(blur ? "blur" : "blocks", [6, 10, 14, 22, 32]);
  if (field === "zoom") return steps("zoom", [1.5, 2, 3, 4]);

  if (kind === "highlight") {
    const nib = markerPresets.find(p => p.key === marker) ?? markerPresets[0];
    if (field === "opacity") return steps("opacity", [20, nib.opacity, 60, 80]);
    return steps("dot", [8, 16, nib.width, 36, 48]);
  }
  if (field === "opacity") return steps("opacity", [25, 50, 75, 100]);

  switch (kind) {
    case "mosaic": return steps("dot", [8, 16, 32, 48, 64]);
    case "pen": return steps("dot", [1, 2, defaultPenWidth, 6, 10]);
    case "magnify": return steps("dot", [1, 2, 3, 5, 8]);
    default: return steps("dot", [1, 2, 4, 8, 12]);
  }
}
