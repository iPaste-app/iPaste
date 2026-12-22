import { createSamples, isMask, paintMask } from "./effects.ts";
import { bend, direction, distance, intersects, isLine } from "./geometry.ts";
import { contrast, paintNumber, paintText } from "./labels.ts";
import { paintMarker } from "./markers.ts";
import { path } from "./paths.ts";
import type { Bounds, Mark } from "./types.ts";

type Context = CanvasRenderingContext2D;

function measure(ctx: Context, m: Mark) {
  const length = m.frame.width;
  const cap = Math.max(5, m.style.width * 2);
  ctx.beginPath();
  for (const x of [-length / 2, length / 2]) {
    ctx.moveTo(x, -cap);
    ctx.lineTo(x, cap);
  }
  ctx.stroke();
  if (Math.cos(m.frame.angle) < 0) ctx.rotate(Math.PI);
  ctx.font = "600 14px system-ui, sans-serif";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  const label = `${Math.round(length)} px`;
  const width = ctx.measureText(label).width + 16;
  const y = length < width + 20 ? -cap - 16 : 0;
  ctx.beginPath();
  ctx.roundRect(-width / 2, y - 12, width, 24, 6);
  ctx.fill();
  ctx.fillStyle = contrast(m.style.color);
  ctx.fillText(label, 0, y);
}

function line(ctx: Context, m: Mark) {
  const half = m.frame.width / 2;
  const both = m.kind === "arrow" && m.style.bothEnds;
  const a = { x: -half, y: 0 }, b = { x: half, y: 0 };
  const corner = bend(m);
  const length = corner ? Math.min(distance(a, corner), distance(corner, b)) : half * (both ? 0.85 : 1.5);
  const head = m.kind === "arrow" ? Math.min(length, 6 + 3 * m.style.width) : 0;
  const start = direction(corner ?? b, a), end = direction(corner ?? a, b);
  ctx.beginPath();
  ctx.moveTo(a.x - (both ? Math.cos(start) * 0.7 * head : 0), both ? -Math.sin(start) * 0.7 * head : 0);
  if (corner) ctx.lineTo(corner.x, corner.y);
  ctx.lineTo(b.x - Math.cos(end) * head * 0.7, -Math.sin(end) * head * 0.7);
  ctx.stroke();
  if (m.kind === "measure") measure(ctx, m);
  if (!head) return;
  function tip(x: number, angle: number) {
    ctx.save();
    ctx.translate(x, 0);
    ctx.rotate(angle);
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(-head, -head * 0.48);
    ctx.lineTo(-head * 0.76, 0);
    ctx.lineTo(-head, head * 0.48);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }
  tip(half, end);
  if (both) tip(-half, start);
}

export function createPainter() {
  let samples: ReturnType<typeof createSamples> | undefined;

  function mark(ctx: Context, m: Mark, editing?: number) {
    const { style, frame: f, kind } = m;
    if (kind === "highlight" && m.points) return paintMarker(ctx, f, m.points, style);
    ctx.lineJoin = ctx.lineCap = "round";
    ctx.lineWidth = style.width;
    ctx.fillStyle = ctx.strokeStyle = style.color;
    if (style.dashed) ctx.setLineDash([style.width * 2.6, style.width * 2]);
    if (isMask(m)) return paintMask(ctx, m);
    if (kind === "text" || kind === "bubble" || kind === "number" || isLine(m)) {
      ctx.translate(f.center.x, f.center.y);
      ctx.rotate(f.angle);
      if (kind === "text" || kind === "bubble") paintText(ctx, m, m.id === editing);
      else if (kind === "number") paintNumber(ctx, m);
      else line(ctx, m);
      return;
    }
    path(ctx, m);
    if (kind === "rect" || kind === "ellipse") ctx.globalAlpha = style.opacity / 100;
    if (kind === "mosaic") samples!.mosaic(ctx, m);
    else if (kind === "magnify") samples!.magnify(ctx, m);
    else if (style.fill) ctx.fill();
    else ctx.stroke();
  }

  function paint(ctx: Context, source: HTMLCanvasElement, bounds: Bounds, items: readonly Mark[], editing?: number) {
    const holes = items.filter((m) => m.kind === "spotlight" && intersects(m.frame, bounds));
    if (items.some((m) => m.kind === "magnify" || (m.kind === "mosaic" && !isMask(m)))) {
      samples ??= createSamples();
      samples.prepare(source, items);
    } else samples = undefined;
    ctx.clearRect(0, 0, bounds.width, bounds.height);
    ctx.save();
    ctx.translate(-bounds.x, -bounds.y);
    // Cut all holes before painting the foreground. Even overlapping spotlights
    // share a single scrim and can't erase the image or other annotations.
    if (holes.length) {
      ctx.save();
      ctx.fillStyle = "rgba(7, 13, 23, 0.55)";
      ctx.fillRect(bounds.x, bounds.y, bounds.width, bounds.height);
      ctx.globalCompositeOperation = "destination-out";
      for (const hole of holes) {
        path(ctx, hole);
        ctx.fillStyle = "black";
        ctx.fill();
      }
      ctx.restore();
    }
    for (const item of items) {
      ctx.save();
      mark(ctx, item, editing);
      ctx.restore();
    }
    ctx.restore();
  }
  return paint;
}

/** No preview canvas, textarea or handles are read back for export. */
export function composite(source: HTMLCanvasElement, bounds: Bounds, items: readonly Mark[]) {
  const out = document.createElement("canvas");
  out.width = Math.round(bounds.width);
  out.height = Math.round(bounds.height);
  const ctx = out.getContext("2d")!;
  createPainter()(ctx, source, bounds, items);
  ctx.globalCompositeOperation = "destination-over";
  ctx.drawImage(source, -bounds.x, -bounds.y);
  ctx.globalCompositeOperation = "source-over";
  return out;
}
