// The bitmap and all edits use integer device pixels. Only the overlay uses CSS coordinates.
export interface Point { x: number; y: number }
export interface Size { width: number; height: number }
export interface Rect extends Point, Size {}
export interface Transform extends Point { scale: number }
export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";
export const handles: Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

export function clamp(n: number, min: number, max: number) {
  return Math.min(Math.max(min, max), Math.max(min, n));
}

// Source images, joined canvases and exports share the native capture budget.
export function fitsCanvas({ width, height }: Size, used = 0) {
  return Number.isInteger(width) && Number.isInteger(height) && width > 0 && height > 0 &&
    width <= 32767 && height <= 32767 && width * height <= 64 * 1024 * 1024 - used;
}

export function full({ width, height }: Size): Rect {
  return { x: 0, y: 0, width, height };
}

export function offset(rect: Rect, origin: Point, factor = 1): Rect {
  return { ...rect, x: rect.x + factor * origin.x, y: rect.y + factor * origin.y };
}

export function contains(rect: Rect, p: Point) {
  return p.x >= rect.x && p.x < rect.x + rect.width && p.y >= rect.y && p.y < rect.y + rect.height;
}

export function fromCorners(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x), y: Math.min(a.y, b.y),
    width: Math.max(1, Math.abs(a.x - b.x)), height: Math.max(1, Math.abs(a.y - b.y)),
  };
}

export function enclosing(rects: Rect[]) {
  const x = Math.min(...rects.map(r => r.x));
  const y = Math.min(...rects.map(r => r.y));
  return { x, y, width: Math.max(...rects.map(r => r.x + r.width)) - x, height: Math.max(...rects.map(r => r.y + r.height)) - y };
}

export function constrain(rect: Rect, size: Size): Rect {
  const width = clamp(Math.round(rect.width), 1, size.width);
  const height = clamp(Math.round(rect.height), 1, size.height);
  return { x: clamp(Math.round(rect.x), 0, size.width - width), y: clamp(Math.round(rect.y), 0, size.height - height), width, height };
}

export function adjust(rect: Rect, handle: Handle | "move", delta: Point, size: Size) {
  if (handle === "move") return constrain(offset(rect, delta), size);
  const right = rect.x + rect.width;
  const bottom = rect.y + rect.height;
  const x = handle.includes("w") ? clamp(rect.x + delta.x, 0, right - 1) : rect.x;
  const y = handle.includes("n") ? clamp(rect.y + delta.y, 0, bottom - 1) : rect.y;
  return {
    x, y,
    width: (handle.includes("e") ? clamp(right + delta.x, x + 1, size.width) : right) - x,
    height: (handle.includes("s") ? clamp(bottom + delta.y, y + 1, size.height) : bottom) - y,
  };
}

export function project(rect: Rect, view: Transform): Rect {
  return {
    x: view.x + rect.x * view.scale, y: view.y + rect.y * view.scale,
    width: rect.width * view.scale, height: rect.height * view.scale,
  };
}

export function unproject(p: Point, view: Transform, size: Size, edge = false): Point {
  const round = edge ? Math.round : Math.floor;
  return {
    x: clamp(round((p.x - view.x) / view.scale), 0, size.width - (edge ? 0 : 1)),
    y: clamp(round((p.y - view.y) / view.scale), 0, size.height - (edge ? 0 : 1)),
  };
}

export function readableRegion(value: unknown, desktop: Rect): Rect | null {
  if (!value || typeof value !== "object") return null;
  const rect = value as Rect;
  if (![rect.x, rect.y, rect.width, rect.height].every(Number.isSafeInteger)) return null;
  if (rect.width < 1 || rect.height < 1 || rect.x < desktop.x || rect.y < desktop.y ||
      rect.x + rect.width > desktop.x + desktop.width || rect.y + rect.height > desktop.y + desktop.height) return null;
  return offset(rect, desktop, -1);
}

export function fitImage(size: Size, viewport: Rect, dpr: number, controls = 1): Transform {
  const scale = Math.min(1 / dpr, Math.max(1, viewport.width - 88 * controls) / size.width, Math.max(1, viewport.height - 180 * controls) / size.height);
  return { scale, x: viewport.x + (viewport.width - size.width * scale) / 2, y: viewport.y + (viewport.height - size.height * scale) / 2 - 16 * controls };
}

export function placeInside(position: Point, size: Size, monitor: Rect, gap = 10) {
  return {
    x: clamp(position.x, monitor.x + gap, monitor.x + monitor.width - gap - size.width),
    y: clamp(position.y, monitor.y + gap, monitor.y + monitor.height - gap - size.height),
  };
}

export function cssBox(rect: Rect) {
  return { left: `${rect.x}px`, top: `${rect.y}px`, width: `${rect.width}px`, height: `${rect.height}px` };
}
