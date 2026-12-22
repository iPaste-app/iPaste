import { markerRadius, markerStrokes } from "./markers.ts";
import type { Bounds, Frame, Mark, Point } from "./types.ts";

export const add = (a: Point, b: Point): Point => ({ x: a.x + b.x, y: a.y + b.y });
export const sub = (a: Point, b: Point): Point => ({ x: a.x - b.x, y: a.y - b.y });
export const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
export const direction = (a: Point, b: Point) => Math.atan2(b.y - a.y, b.x - a.x);
export const snap = (angle: number, step: number) => Math.round(angle / step) * step;
export const isLine = (mark: Mark) => ["arrow", "measure", "line"].includes(mark.kind)
  || (mark.kind === "highlight" && mark.frame.height === 0 && mark.points?.length === 2);

export function rotate(p: Point, angle: number): Point {
  const c = Math.cos(angle), s = Math.sin(angle);
  return { x: p.x * c - p.y * s, y: p.x * s + p.y * c };
}
export const local = (f: Frame, p: Point) => rotate(sub(p, f.center), -f.angle);
export const world = (f: Frame, p: Point) => add(f.center, rotate(p, f.angle));
export const frame = (center: Point, width: number, height: number, angle = 0): Frame => ({ center, width, height, angle });

export function rectBetween(a: Point, b: Point): Bounds {
  return { x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(b.x - a.x), height: Math.abs(b.y - a.y) };
}
export function rectFrame({ x, y, width, height }: Bounds): Frame {
  return frame({ x: x + width / 2, y: y + height / 2 }, width, height);
}
export function lineFrame(a: Point, b: Point, constrain = false): Frame {
  const width = distance(a, b);
  const angle = constrain ? snap(direction(a, b), Math.PI / 4) : direction(a, b);
  return frame(add(a, rotate({ x: width / 2, y: 0 }, angle)), width, 0, angle);
}
export function enclosure(f: Frame): Bounds {
  const c = Math.abs(Math.cos(f.angle)), s = Math.abs(Math.sin(f.angle));
  const width = f.width * c + f.height * s, height = f.height * c + f.width * s;
  return { x: f.center.x - width / 2, y: f.center.y - height / 2, width, height };
}
export function groupFrame(items: readonly Mark[]): Frame {
  if (items.length === 1) return items[0].frame;
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (const item of items) {
    const r = enclosure(item.frame);
    left = Math.min(left, r.x);
    top = Math.min(top, r.y);
    right = Math.max(right, r.x + r.width);
    bottom = Math.max(bottom, r.y + r.height);
  }
  return rectFrame({ x: left, y: top, width: right - left, height: bottom - top });
}

/** Separating axes of an axis-aligned marquee and a rotated mark. */
export function intersects(f: Frame, rect: Bounds) {
  const box = rectFrame(rect);
  const d = sub(box.center, f.center);
  const r = enclosure(f);
  if (Math.abs(d.x) * 2 > r.width + rect.width || Math.abs(d.y) * 2 > r.height + rect.height) return false;
  const p = rotate(d, -f.angle), other = enclosure({ ...box, angle: -f.angle });
  return Math.abs(p.x) * 2 <= f.width + other.width && Math.abs(p.y) * 2 <= f.height + other.height;
}

function segmentDistance(p: Point, a: Point, b: Point) {
  const d = sub(b, a), offset = sub(p, a);
  const t = Math.max(0, Math.min(1, (offset.x * d.x + offset.y * d.y) / (d.x ** 2 + d.y ** 2 || 1)));
  return Math.hypot(offset.x - d.x * t, offset.y - d.y * t);
}

export function roundShape(m: Mark) {
  return m.kind === "ellipse" || m.kind === "number" || ((m.kind === "spotlight" || m.kind === "magnify") && m.style.round);
}

export function strokeRadius(m: Mark) {
  if (m.kind === "highlight") return markerRadius(m.style);
  if (m.kind === "mosaic") return m.points ? m.style.width / 2 : 0;
  if (m.kind === "rect" || m.kind === "ellipse") return m.style.fill ? 0 : m.style.width / 2;
  if (m.kind === "number" || "text" in m) return 0;
  return m.style.width / 2;
}

// An elbow uses the same two endpoints as a straight connector. Recompute the
// bend after any rotation or resize so its segments stay screen-aligned.
export function bend(mark: Mark) {
  if ((mark.kind !== "line" && mark.kind !== "arrow") || !mark.style.elbow) return;
  const f = mark.frame;
  const a = world(f, { x: -f.width / 2, y: 0 }), b = world(f, { x: f.width / 2, y: 0 });
  if (Math.min(Math.abs(b.x - a.x), Math.abs(b.y - a.y)) < 3) return;
  return local(f, { x: b.x, y: a.y });
}

// Follow every ink layer, including the oriented end caps of flat nibs.
function touchesMarker(ink: ReturnType<typeof markerStrokes>, capsule: (a: Point, b: Point, r: number) => boolean,
  square: (p: Point, angle: number, r: number) => boolean) {
  for (const { points, tip, width } of ink) {
    const r = width / 2, last = points.length - 1;
    if (tip === "square") {
      if (square(points[0], direction(points[0], points[1] ?? points[0]), r)) return true;
      if (last && square(points[last], direction(points[last - 1], points[last]), r)) return true;
    }
    if (!last) {
      if (capsule(points[0], points[0], r)) return true;
    } else {
      for (let i = 1; i <= last; i++) if (capsule(points[i - 1], points[i], r)) return true;
    }
  }
  return false;
}

export function intersectsMark(mark: Mark, rect: Bounds) {
  if (mark.kind === "highlight" && mark.points) {
    const f = mark.frame, pad = strokeRadius(mark) * 2;
    if (!intersects({ ...f, width: f.width + pad, height: f.height + pad }, rect)) return false;
    function disk(p: Point, r: number) {
      return Math.hypot(Math.max(rect.x - p.x, 0, p.x - rect.x - rect.width),
        Math.max(rect.y - p.y, 0, p.y - rect.y - rect.height)) <= r;
    }
    return touchesMarker(markerStrokes(f, mark.points, mark.style), (a, b, r) => {
      const start = world(f, a);
      if (disk(start, r)) return true;
      if (a === b) return false;
      const end = world(f, b);
      return disk(end, r) || intersects({ ...lineFrame(start, end), height: r * 2 }, rect);
    }, (p, angle, r) => intersects(frame(world(f, p), 2 * r, 2 * r, f.angle + angle), rect));
  }
  const corner = bend(mark);
  if (!corner) return intersects(mark.frame, rect);
  const f = mark.frame;
  const pivot = world(f, corner);
  const start = world(f, { x: -f.width / 2, y: 0 }), end = world(f, { x: f.width / 2, y: 0 });
  return intersects(lineFrame(start, pivot), rect) || intersects(lineFrame(pivot, end), rect);
}

export function hit(mark: Mark, point: Point, tolerance: number): boolean {
  const { frame: f, style } = mark;
  const p = local(f, point);
  const dx = Math.abs(p.x), dy = Math.abs(p.y);
  const r = tolerance + strokeRadius(mark);
  const corner = bend(mark);
  if (corner) {
    const a = { x: -f.width / 2, y: 0 }, b = { x: f.width / 2, y: 0 };
    return segmentDistance(p, a, corner) <= r || segmentDistance(p, corner, b) <= r;
  }
  if (mark.kind === "measure" && dx < 36 && dy < (f.width < 86 ? Math.max(5, style.width * 2) + 28 : 14)) return true;
  if (mark.kind === "arrow" && (p.x > f.width / 2 - style.width * 4 || style.bothEnds && p.x < -f.width / 2 + style.width * 4)) {
    return dx <= f.width / 2 + r && dy <= r + style.width * 1.5;
  }
  if (dx > f.width / 2 + r || dy > f.height / 2 + r) return false;
  if (mark.kind === "highlight" && mark.points) {
    return touchesMarker(markerStrokes(f, mark.points, style),
      (a, b, radius) => segmentDistance(p, a, b) <= tolerance + radius,
      (center, angle, radius) => {
        const q = rotate(sub(p, center), -angle);
        return Math.max(Math.abs(q.x), Math.abs(q.y)) <= tolerance + radius;
      });
  }
  if ("points" in mark && mark.points) {
    let previous: Point | undefined;
    for (const pt of mark.points) {
      const next = { x: pt.x * f.width, y: pt.y * f.height };
      if (segmentDistance(p, previous ?? next, next) <= r) return true;
      previous = next;
    }
    return false;
  }
  if (roundShape(mark)) return Math.hypot(dx / (f.width / 2 + r), dy / (f.height / 2 + r)) <= 1;
  return true;
}

export function pick(items: readonly Mark[], p: Point, tolerance: number, allowInterior = true) {
  let interior: Mark | undefined;
  for (let i = items.length - 1; i >= 0; --i) {
    const m = items[i];
    if (!hit(m, p, tolerance)) continue;
    // Prefer visible strokes over empty interiors, so a surrounding box does
    // not make its contents impossible to select or draw inside.
    if (m.kind === "spotlight" || ((m.kind === "rect" || m.kind === "ellipse") && !m.style.fill)) {
      const q = local(m.frame, p);
      const inset = tolerance + m.style.width / 2;
      const rx = m.frame.width / 2 - inset, ry = m.frame.height / 2 - inset;
      if (rx > 0 && ry > 0 && (roundShape(m) ? Math.hypot(q.x / rx, q.y / ry) < 1 : Math.abs(q.x) < rx && Math.abs(q.y) < ry)) {
        interior ??= m;
        continue;
      }
    }
    return m;
  }
  if (allowInterior) return interior;
}
