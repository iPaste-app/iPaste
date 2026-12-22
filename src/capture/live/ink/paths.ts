import { fromCorners, type Point } from "../../geometry";

export type InkTool = "pen" | "arrow" | "rectangle";

export function isInkTool(value: unknown): value is InkTool {
  return value === "pen" || value === "arrow" || value === "rectangle";
}

// The viewport-sized SVG has no viewBox: one unit is one CSS pixel at any DPR.
function point({ clientX, clientY }: PointerEvent): Point {
  return { x: Math.round(clientX * 4) / 4, y: Math.round(clientY * 4) / 4 };
}

function arrow(a: Point, b: Point) {
  const dx = b.x - a.x, dy = b.y - a.y;
  const length = Math.hypot(dx, dy);
  if (length < 8) return "";
  const scale = Math.min(.48, 20 / length);
  const x = b.x - dx * scale, y = b.y - dy * scale;
  const wingX = dy * scale * .55, wingY = -dx * scale * .55;
  return `M${a.x} ${a.y}L${b.x} ${b.y}M${x + wingX} ${y + wingY}L${b.x} ${b.y}L${x - wingX} ${y - wingY}`;
}

function rectangle(a: Point, b: Point) {
  const { x, y, width, height } = fromCorners(a, b);
  if (width < 5 || height < 5) return "";
  const right = x + width, bottom = y + height;
  const r = Math.min(10, width / 4, height / 4);
  return `M${x + r} ${y}H${right - r}Q${right} ${y} ${right} ${y + r}` +
    `V${bottom - r}Q${right} ${bottom} ${right - r} ${bottom}` +
    `H${x + r}Q${x} ${bottom} ${x} ${bottom - r}V${y + r}Q${x} ${y} ${x + r} ${y}Z`;
}

export function startStroke(tool: InkTool, event: PointerEvent) {
  const start = point(event);
  let tip = start;
  let path = `M${start.x} ${start.y}`;
  let samples = 0;
  const segments: string[] = [];

  function ink(p: Point) {
    if ((p.x - tip.x) ** 2 + (p.y - tip.y) ** 2 < 1) return;
    const middle = `${(tip.x + p.x) / 2} ${(tip.y + p.y) / 2}`;
    path += `Q${tip.x} ${tip.y} ${middle}`;
    tip = p;
    // Only the last segment needs reparsing on each paint, even on a long drag.
    if (++samples % 192 === 0) {
      segments.push(path);
      if (segments.length > 48) segments.shift();
      path = `M${middle}`;
    }
  }

  function extend(e: PointerEvent) {
    if (tool !== "pen") {
      tip = point(e);
      return;
    }
    for (const sample of e.getCoalescedEvents?.() ?? []) ink(point(sample));
    ink(point(e));
  }

  function paths() {
    if (tool === "pen") return [...segments, samples ? `${path}L${tip.x} ${tip.y}` : `${path}h.01`];
    const d = tool === "arrow" ? arrow(start, tip) : rectangle(start, tip);
    return d ? [d] : [];
  }

  return { extend, paths };
}
