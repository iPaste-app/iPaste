import { roundShape } from "./geometry.ts";
import type { Frame, Mark, Point } from "./types.ts";

type Context = CanvasRenderingContext2D;

function ink(ctx: Context, f: Frame, points: readonly Point[]) {
  const first = points[0];
  ctx.moveTo(first.x * f.width, first.y * f.height);
  for (let i = 1; i < points.length - 1; i++) {
    const a = points[i], b = points[i + 1];
    ctx.quadraticCurveTo(a.x * f.width, a.y * f.height, (a.x + b.x) * f.width / 2, (a.y + b.y) * f.height / 2);
  }
  const last = points[points.length - 1];
  ctx.lineTo(last.x * f.width + (points.length === 1 ? 0.01 : 0), last.y * f.height);
}

// Canvas cannot clip to a stroke. Sweep a round brush along the path with
// consistently wound capsules; self-intersections remain filled.
function brush(ctx: Context, f: Frame, points: readonly Point[], radius: number) {
  const half = Math.PI / 2;
  let x = points[0].x * f.width, y = points[0].y * f.height;
  ctx.arc(x, y, radius, 0, Math.PI * 2);
  for (let i = 1; i < points.length; i++) {
    const point = points[i];
    const nx = point.x * f.width, ny = point.y * f.height;
    const angle = Math.atan2(ny - y, nx - x);
    ctx.moveTo(x - Math.sin(angle) * radius, y + Math.cos(angle) * radius);
    ctx.arc(x, y, radius, angle + half, angle + 3 * half);
    ctx.arc(nx, ny, radius, angle - half, angle + half);
    ctx.closePath();
    x = nx;
    y = ny;
  }
}

// Paths retain their world transform after restore. Effects can clip/stroke in
// world space without rotating the source pixels along with the object's frame.
export function path(ctx: Context, m: Mark) {
  const { center, angle, width: w, height: h } = m.frame;
  ctx.save();
  ctx.translate(center.x, center.y);
  ctx.rotate(angle);
  ctx.beginPath();
  if (m.kind === "mosaic" && m.points) brush(ctx, m.frame, m.points, m.style.width / 2);
  else if ("points" in m && m.points) ink(ctx, m.frame, m.points);
  else if (roundShape(m)) ctx.ellipse(0, 0, w / 2, h / 2, 0, 0, Math.PI * 2);
  else if (m.kind === "rect" && m.style.corner) ctx.roundRect(-w / 2, -h / 2, w, h, Math.min(14, w / 4, h / 4));
  else ctx.rect(-w / 2, -h / 2, w, h);
  ctx.restore();
}
