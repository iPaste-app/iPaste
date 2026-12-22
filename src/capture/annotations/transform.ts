import { add, direction, distance, frame, groupFrame, isLine, lineFrame, local, rotate, snap, strokeRadius, sub, world } from "./geometry.ts";
import { translated } from "./marks.ts";
import type { Bounds, Frame, Mark, Point, Scene } from "./types.ts";

export interface Handle {
  type: "resize" | "rotate" | "endpoint";
  x: number;
  y: number;
  point: Point;
  cursor: string;
}

export function proportional(items: readonly Mark[]) {
  if (items.length > 1) return true;
  const m = items[0];
  return ["number", "text", "bubble"].includes(m.kind) || (m.kind === "magnify" && m.style.round);
}

export function controls(items: readonly Mark[], bounds: Bounds, scale: number) {
  const box = groupFrame(items);
  const line = items.length === 1 && isLine(items[0]);
  const stroke = items.length === 1 ? strokeRadius(items[0]) : 0;
  const w = Math.max(10 / scale, box.width / 2 + stroke + 3 / scale);
  const h = Math.max(10 / scale, box.height / 2 + stroke + 3 / scale);
  const border = frame(box.center, w * 2, h * 2, box.angle);
  const handles: Handle[] = [];
  if (line) {
    for (const x of [-1, 1]) {
      handles.push({ type: "endpoint", x, y: 0, point: world(box, { x: x * box.width / 2, y: 0 }), cursor: "crosshair" });
    }
  } else {
    const uniform = proportional(items);
    for (const x of [-1, 0, 1]) {
      for (const y of [-1, 0, 1]) {
        if (x === 0 && y === 0) continue;
        if (x === 0 && (uniform || w * scale < 20)) continue;
        if (y === 0 && (uniform || h * scale < 20)) continue;
        const axis = Math.round((Math.atan2(y, x) + box.angle) / (Math.PI / 4));
        const cursor = ["ew", "nwse", "ns", "nesw"][((axis % 4) + 4) % 4] + "-resize";
        handles.push({ type: "resize", x, y, point: world(box, { x: w * x, y: h * y }), cursor });
      }
    }
  }
  // Place the rotation control on another edge if the top is clipped by the crop.
  const candidates = [[0, -1], [0, 1], [1, 0], [-1, 0]].map(([x, y]) => ({
    from: world(box, { x: w * x, y: h * y }),
    point: world(box, { x: (w + 22 / scale) * x, y: (h + 22 / scale) * y }),
  }));
  const margin = 5 / scale;
  const rotation = candidates.find(({ point: p }) => p.x >= bounds.x + margin && p.y >= bounds.y + margin &&
    p.x <= bounds.x + bounds.width - margin && p.y <= bounds.y + bounds.height - margin) ?? candidates[0];
  handles.push({ type: "rotate", x: 0, y: 0, point: rotation.point, cursor: "grab" });
  return { border, handles, rotation };
}

export function handleAt(items: readonly Mark[], bounds: Bounds, scale: number, p: Point) {
  if (!items.length) return;
  const { handles } = controls(items, bounds, scale);
  let closest: Handle | undefined, radius = 8 / scale;
  for (const handle of handles) {
    const d = distance(p, handle.point);
    if (d <= radius) { closest = handle; radius = d; }
  }
  return closest;
}

function resize(items: readonly Mark[], box: Frame, handle: Handle, delta: Point, shift: boolean) {
  const { x, y } = handle;
  const d = rotate(delta, -box.angle);
  let sx = 1 + d.x * x / Math.max(1, box.width);
  let sy = 1 + d.y * y / Math.max(1, box.height);
  if (proportional(items) || shift) {
    // Project the cursor onto the diagonal. Uniform group scaling avoids shearing
    // items that already have different local rotations.
    const w = (box.width * x) ** 2, h = (box.height * y) ** 2;
    const ratio = (sx * w + sy * h) / (w + h || 1);
    const sizes = items.filter((m) => "text" in m || m.kind === "number").map((m) => m.style.fontSize);
    sx = sy = Math.max(0.01, ...sizes.map((size) => 8 / size), Math.min(ratio, ...sizes.map((size) => 240 / size)));
  }
  sx = Math.max(Math.min(1, 1 / (box.width || 1)), sx);
  sy = Math.max(Math.min(1, 1 / (box.height || 1)), sy);
  const anchor = { x: -x * box.width / 2, y: -y * box.height / 2 };
  return (m: Mark): Mark => {
    const f = m.frame;
    const p = sub(local(box, f.center), anchor);
    const center = world(box, add(anchor, { x: p.x * sx, y: p.y * sy }));
    const style = "text" in m || m.kind === "number" ? { ...m.style, fontSize: m.style.fontSize * sx } : m.style;
    return { ...m, style, frame: frame(center, f.width * sx, f.height * sy, f.angle) };
  };
}

export interface Transform {
  scene: Scene;
  items: Mark[];
  start: Point;
  handle?: Handle;
}

// Each sample is evaluated against the pointer-down snapshot, not the last frame.
export function transform(action: Transform, p: Point, shift: boolean): Scene {
  const { scene, items, start, handle } = action;
  const box = groupFrame(items);
  const delta = sub(p, start);
  let apply: (m: Mark) => Mark;
  if (!handle) {
    if (shift) {
      if (Math.abs(delta.x) > Math.abs(delta.y)) delta.y = 0;
      else delta.x = 0;
    }
    apply = (m) => translated(m, delta);
  } else if (handle.type === "endpoint") {
    const fixed = world(box, { x: -handle.x * box.width / 2, y: 0 });
    const free = add(handle.point, delta);
    if (distance(fixed, free) < 1) return scene;
    const next = lineFrame(fixed, free, shift);
    if (handle.x < 0) next.angle += Math.PI;
    apply = (m) => ({ ...m, frame: next });
  } else if (handle.type === "rotate") {
    let angle = direction(box.center, p) - direction(box.center, start);
    if (shift) angle = snap(box.angle + angle, Math.PI / 12) - box.angle;
    apply = (m) => {
      const center = add(box.center, rotate(sub(m.frame.center, box.center), angle));
      return { ...m, frame: { ...m.frame, center, angle: m.frame.angle + angle } };
    };
  } else {
    apply = resize(items, box, handle, delta, shift);
  }
  const ids = new Set(scene.selected);
  return { ...scene, items: scene.items.map((m) => ids.has(m.id) ? apply(m) : m) };
}
