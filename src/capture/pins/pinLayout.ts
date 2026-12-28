import { PhysicalPosition, PhysicalSize, type Monitor } from "@tauri-apps/api/window";
import type { Point, Rect } from "../geometry";

export interface Frame {
  position: PhysicalPosition;
  size: PhysicalSize;
  clip?: [Rect, Rect];
}

export type Panel = "menu" | "ocr";
export type Shelf = { vertical: boolean; left: string; top: string };
const panelSize = { menu: [240, 262], ocr: [980, 640] };

function clamp(value: number, start: number, room: number) {
  return Math.round(Math.min(start + Math.max(0, room), Math.max(start + Math.min(0, room), value)));
}

export function fitPosition(x: number, y: number, size: PhysicalSize, area: Frame) {
  return new PhysicalPosition(
    clamp(x, area.position.x, area.size.width - size.width),
    clamp(y, area.position.y, area.size.height - size.height),
  );
}

export function imageStyle(pin: Frame, origin: PhysicalPosition, dpi: number) {
  return {
    left: `${(pin.position.x - origin.x) / dpi}px`, top: `${(pin.position.y - origin.y) / dpi}px`,
    width: `${pin.size.width / dpi}px`, height: `${pin.size.height / dpi}px`,
  };
}

// A menu expands the pin in place. OCR replaces it, even for very large pins.
export function panelBounds(kind: Panel, pin: Frame, { workArea, scaleFactor }: Monitor): Frame {
  const [width, height] = panelSize[kind];
  function extent(logical: number, current: number, limit: number) {
    const pixels = Math.ceil(logical * scaleFactor);
    return Math.min(limit, kind === "ocr" ? pixels : Math.max(current, pixels));
  }
  const size = new PhysicalSize(
    extent(width, pin.size.width, workArea.size.width),
    extent(height, pin.size.height, workArea.size.height),
  );
  const pivot = kind === "ocr" ? .5 : 0;
  const position = fitPosition(
    pin.position.x + (pin.size.width - size.width) * pivot,
    pin.position.y + (pin.size.height - size.height) * pivot,
    size, workArea,
  );
  return { position, size };
}

// The compact strip is 3 × 28px, 3px of shell padding and 3px of outer
// clearance. Expand along the short edge, never scale or move the image.
export function shelfBounds(pin: Frame, { workArea, scaleFactor: dpi }: Monitor, point: Point) {
  const { position: { x, y }, size: { width, height } } = pin;
  const { position: start, size: area } = workArea;
  const depth = Math.ceil(40 * dpi), length = Math.ceil(96 * dpi);
  const above = y - start.y >= depth, below = y + height + depth <= start.y + area.height;
  const left = x - start.x >= depth, right = x + width + depth <= start.x + area.width;
  if (!above && !below && !left && !right) return;
  const vertical = (left || right) && (height > width || !(above || below));
  const w = vertical ? depth : length, h = vertical ? length : depth;
  // Keep the strip near the entry point on very long, thin screenshots.
  const along = (cursor: number, origin: number, span: number, min: number, extent: number) =>
    clamp(clamp(origin + cursor * dpi - length / 2, origin, span - length), min, extent - length);
  const sx = vertical ? (right ? x + width : x - depth) : along(point.x, x, width, start.x, area.width);
  const sy = vertical ? along(point.y, y, height, start.y, area.height) : (above ? y - depth : y + height);
  const position = new PhysicalPosition(Math.min(sx, x), Math.min(sy, y));
  const size = new PhysicalSize(Math.max(sx + w, x + width) - position.x, Math.max(sy + h, y + height) - position.y);
  const image = { x: x - position.x, y: y - position.y, width, height };
  const tools = { x: sx - position.x, y: sy - position.y, width: w, height: h };
  const shelf: Shelf = { vertical, left: `${tools.x / dpi + 3}px`, top: `${tools.y / dpi + 3}px` };
  const frame: Frame = { position, size, clip: [image, tools] };
  return { ...frame, shelf };
}
