import type { Frame, MarkerStyle, Point, ToolStyle } from "./types.ts";

export type { MarkerStyle } from "./types.ts";
interface MarkerPreset {
  key: MarkerStyle;
  zh: string;
  en: string;
  tone: [string, string];
  color: string;
  width: number;
  opacity: number;
}

export const markerPresets: readonly MarkerPreset[] = [
  { key: "chisel", zh: "清透方头", en: "Chisel", tone: ["柠檬黄", "Lemon"], color: "#ffdb32", width: 24, opacity: 38 },
  { key: "soft", zh: "柔边圆头", en: "Soft tip", tone: ["薄荷绿", "Mint"], color: "#26d9a5", width: 28, opacity: 35 },
  { key: "brush", zh: "手绘刷痕", en: "Dry brush", tone: ["樱花粉", "Blossom"], color: "#ff78a4", width: 22, opacity: 42 },
  { key: "flat", zh: "扁锋宽笔", en: "Broad nib", tone: ["杏子橙", "Apricot"], color: "#ff9650", width: 26, opacity: 40 },
  { key: "wash", zh: "水彩晕染", en: "Watercolor", tone: ["藤萝紫", "Wisteria"], color: "#a18aff", width: 32, opacity: 42 },
  { key: "felt", zh: "绒面毡笔", en: "Felt tip", tone: ["晴空蓝", "Sky"], color: "#48b7ff", width: 24, opacity: 38 },
];

type Context = CanvasRenderingContext2D;
interface Stroke {
  points: readonly Point[];
  width: number;
  tip?: "square" | "soft";
  density?: number;
}

export function squareNib(key: MarkerStyle = "chisel") {
  return key === "chisel" || key === "flat";
}

// Outermost ink, including the corners of a diagonal square nib.
export function markerRadius({ marker, width }: ToolStyle) {
  return width * (squareNib(marker) ? Math.SQRT1_2 : 0.5);
}

// Flatten the same midpoint quadratics as freehand ink. Coordinates and lengths
// are local bitmap pixels, independent of viewport zoom, rotation and crop.
function centerline(points: readonly Point[], frame: Frame): Point[] {
  const scale = (p: Point) => ({ x: p.x * frame.width, y: p.y * frame.height });
  const line = [scale(points[0])];
  for (let i = 1; i < points.length - 1; i++) {
    const a = line[line.length - 1], b = scale(points[i]), next = scale(points[i + 1]);
    const c = { x: (b.x + next.x) / 2, y: (b.y + next.y) / 2 };
    const bend = Math.hypot(a.x - 2 * b.x + c.x, a.y - 2 * b.y + c.y);
    const steps = Math.min(48, Math.max(1, Math.ceil(Math.sqrt(bend))));
    for (let j = 1; j <= steps; j++) {
      const t = j / steps, u = 1 - t;
      line.push({
        x: u * u * a.x + 2 * u * t * b.x + t * t * c.x,
        y: u * u * a.y + 2 * u * t * b.y + t * t * c.y,
      });
    }
  }
  const last = scale(points[points.length - 1]), prev = line[line.length - 1];
  if (last.x !== prev.x || last.y !== prev.y) line.push(last);
  return line;
}

// Advance by distance, never by event count. Keep the phase anchored at pen-down
// while the tail grows, even when the OS delivers a single very long segment.
function sample(line: readonly Point[], step: number) {
  const result = [{ ...line[0], s: 0 }];
  let length = 0;
  for (let i = 1; i < line.length; i++) {
    const a = line[i - 1], b = line[i], dx = b.x - a.x, dy = b.y - a.y;
    const span = Math.hypot(dx, dy);
    if (!span) continue;
    while (result.length * step <= length + span) {
      const s = result.length * step, t = (s - length) / span;
      result.push({ x: a.x + dx * t, y: a.y + dy * t, s });
    }
    length += span;
  }
  if (length - result[result.length - 1].s > 0.001) result.push({ ...line[line.length - 1], s: length });
  return result;
}

function offset(line: readonly (Point & { s?: number })[], distance: (s: number) => number) {
  return line.map((p, i) => {
    const a = line[i - 1] ?? p, b = line[i + 1] ?? p;
    const dx = line.length === 1 ? 1 : b.x - a.x, dy = b.y - a.y;
    const k = distance(p.s ?? 0) / (Math.hypot(dx, dy) || 1);
    return { x: p.x - dy * k, y: p.y + dx * k };
  });
}

function strokes(line: readonly Point[], key: MarkerStyle, width: number): Stroke[] {
  if (key === "chisel") return [{ points: line, width, tip: "square" }];
  if (key === "soft") return [{ points: line, width, tip: "soft" }];
  // Layer fine variations inside the chosen width. All textures are functions
  // of distance along the stroke, so preview, undo and export agree exactly.
  const path = sample(line, Math.max(1, width / 6));
  function strand(y: number, size: number, density: number, wobble = 0, trimStart = 0, trimEnd = 0): Stroke {
    const drift = Math.min(wobble, Math.max(0, (1 - size) / 2 - Math.abs(y)));
    const points = offset(path, (s) => width * (y + drift * (0.72 * Math.sin(s * 1.8 / width + y * 3)
      + 0.28 * Math.sin(5 * s / width + 7 * y))));
    const trim = points.length > trimStart + trimEnd + 1;
    return { points: trim ? points.slice(trimStart, points.length - trimEnd) : points, width: width * size, density };
  }
  if (key === "flat") {
    // Translucent flat fill with a saturating edge where the nib carries ink.
    return [
      { points: line, width, tip: "square", density: 0.78 },
      { ...strand(0.43, 0.14, 0.76), tip: "square" },
      { ...strand(-0.47, 0.06, 0.42), tip: "square" },
    ];
  }
  if (key === "wash") {
    return [
      { points: line, width, tip: "soft", density: 0.48 },
      strand(-0.075, 0.69, 0.44, 0.08),
      strand(0.19, 0.49, 0.39, 0.06),
      strand(-0.32, 0.22, 0.22, 0.065),
    ];
  }
  if (key === "felt") {
    const ink: Stroke[] = [{ points: line, width, density: 0.76 }];
    for (const y of [-0.44, -0.32, -0.15, 0.09, 0.27, 0.42]) {
      ink.push(strand(y, 0.06, 0.4, 0.018));
    }
    return ink;
  }
  if (path.length < 4) return [{ points: line, width }];
  return [
    strand(0, 0.68, 1, 0.048, 1, 1),
    strand(-0.38, 0.12, 0.72, 0.05, 1, 0),
    strand(0.4, 0.16, 0.8, 0.02, 0, 2),
    strand(-0.46, 0.045, 0.56, 0.017, 2, 1),
  ];
}

// Immutable normalized paths are shared by history snapshots and duplicates.
// Cache only the latest size per path, not every frame of a resize drag.
const cache = new WeakMap<readonly Point[], { w: number; h: number; key: MarkerStyle; width: number; ink: Stroke[] }>();

export function markerStrokes(frame: Frame, points: readonly Point[], style: ToolStyle) {
  const { marker: key = "chisel", width } = style;
  if (!points.length || !Number.isFinite(width) || width <= 0) return [];
  const { width: w, height: h } = frame;
  const old = cache.get(points);
  if (old && old.w === w && old.h === h && old.key === key && old.width === width) return old.ink;
  const ink = strokes(centerline(points, frame), key, width);
  cache.set(points, { w, h, key, width, ink });
  return ink;
}

// Keep dense paths in bitmap-local coordinates. Panning, rotating or recoloring
// an existing mark then costs one native draw per layer, not thousands of calls.
const paths = new WeakMap<Stroke, Path2D>();

function preparePath(ctx: Context, stroke: Stroke) {
  const cached = paths.get(stroke);
  if (cached) return cached;
  const path = typeof Path2D === "undefined" ? undefined : new Path2D();
  if (!path) ctx.beginPath();
  const pen = path ?? ctx;
  const { points } = stroke;
  pen.moveTo(points[0].x, points[0].y);
  if (points.length === 1) pen.lineTo(points[0].x + 0.001, points[0].y);
  for (let i = 1; i < points.length; i++) pen.lineTo(points[i].x, points[i].y);
  if (path) paths.set(stroke, path);
  return path;
}

// Cumulative coverage for the feathered edge. Re-stroke a single path instead
// of blurring the bitmap; the center reaches exactly the requested opacity.
const feather = [0.06, 0.21, 0.46, 0.74, 0.94, 1];

function paint(ctx: Context, ink: Stroke[], color: string, opacity: number) {
  ctx.fillStyle = ctx.strokeStyle = color;
  ctx.lineJoin = "round";
  for (const layer of ink) {
    const { width, tip, density = 1 } = layer;
    const path = preparePath(ctx, layer);
    const alpha = density * opacity / 100;
    ctx.globalAlpha = alpha;
    ctx.lineCap = tip === "square" ? "square" : "round";
    const stroke = () => path ? ctx.stroke(path) : ctx.stroke();
    if (tip === "soft") {
      let coverage = 0;
      for (const [i, weight] of feather.entries()) {
        ctx.lineWidth = width * (1 - i * 0.075);
        ctx.globalAlpha = (alpha * weight - coverage) / (1 - coverage);
        stroke();
        coverage = alpha * weight;
      }
    } else {
      ctx.lineWidth = width;
      stroke();
    }
  }
}

export function paintMarker(ctx: Context, frame: Frame, points: readonly Point[], style: ToolStyle) {
  ctx.translate(frame.center.x, frame.center.y);
  ctx.rotate(frame.angle);
  paint(ctx, markerStrokes(frame, points, style), style.color, style.opacity);
}

export function drawMarkerSample(ctx: Context, key: MarkerStyle, color: string, width: number, height: number): void {
  const preset = markerPresets.find((p) => p.key === key);
  if (!preset || !Number.isFinite(width + height) || width < 1 || height < 1) return;
  const span = width * 0.9;
  const nib = Math.min(preset.width * height / 36, span / 2.5);
  const length = span - nib * (key === "brush" ? 0.5 : 1);
  ctx.save();
  ctx.translate(width / 2, height / 2);
  const line = [{ x: -length / 2, y: 0 }, { x: length / 2, y: 0 }];
  paint(ctx, strokes(line, key, nib), color, preset.opacity);
  ctx.restore();
}
