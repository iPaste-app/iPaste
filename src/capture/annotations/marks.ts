import { add, distance, frame, lineFrame, rectBetween, rectFrame } from "./geometry.ts";
import { layout } from "./labels.ts";
import type { Bounds, DragTool, Frame, Mark, Point, Style, TextMark, ToolStyle } from "./types.ts";

export function textMark(id: number, kind: TextMark["kind"], style: ToolStyle, at: Point, bounds: Bounds) {
  const m = layout({ id, kind, style, text: "", frame: frame(at, 0, 0) }, at);
  fitNewText(m, bounds);
  return m;
}

// Only newly allocated, unrotated text frames follow the caret at the far edge.
// Existing objects never move just because their crop changed.
export function fitNewText(m: TextMark, bounds: Bounds) {
  const { center, width, height } = m.frame;
  center.x = Math.min(Math.max(center.x, bounds.x + width / 2), bounds.x + bounds.width - width / 2);
  center.y = Math.min(Math.max(center.y, bounds.y + height / 2), bounds.y + bounds.height - height / 2);
}

export function numberMark(id: number, value: number, style: ToolStyle, at: Point): Mark {
  const size = style.fontSize * 1.8;
  return { id, kind: "number", value, style, frame: frame(at, size, size) };
}

export function restyle(m: Mark, patch: Partial<Style>): Mark {
  const style = { ...m.style, ...patch };
  if (m.kind !== "highlight") delete style.marker;
  if (m.kind === "text" || m.kind === "bubble") return layout({ ...m, style });
  if (m.kind === "number") return numberMark(m.id, m.value, style, m.frame.center);
  return { ...m, style };
}

export function translated(m: Mark, delta: Point): Mark {
  return { ...m, frame: { ...m.frame, center: add(m.frame.center, delta) } };
}

export function inkTool(tool: DragTool, style: ToolStyle) {
  return tool === "pen" || tool === "highlight" || (tool === "mosaic" && style.brush);
}

export interface Drawing {
  id: number;
  tool: DragTool;
  style: ToolStyle;
  points: Point[];
}

// Normalize once per rendered preview (not per raw pointer event), so subsequent
// moves, rotations, resizes and undo snapshots can share the same point array.
function inkPath(points: readonly Point[]) {
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (const p of points) {
    left = Math.min(left, p.x);
    top = Math.min(top, p.y);
    right = Math.max(right, p.x);
    bottom = Math.max(bottom, p.y);
  }
  const center = { x: (left + right) / 2, y: (top + bottom) / 2 };
  const width = Math.max(1, right - left), height = Math.max(1, bottom - top);
  return {
    frame: frame(center, width, height),
    points: points.map(({ x, y }) => ({ x: (x - center.x) / width, y: (y - center.y) / height })),
  };
}

export function drawMark(drawing: Drawing, to: Point, shift: boolean, min: number): Mark | undefined {
  const { id, tool: kind, style, points } = drawing;
  const start = points[0];
  if (inkTool(kind, style)) {
    const path = shift ? [start, to] : points;
    if (kind === "highlight" && path.length === 2 && distance(start, to) >= 1) {
      return { id, kind, style, frame: lineFrame(start, to), points: [{ x: -0.5, y: 0 }, { x: 0.5, y: 0 }] };
    }
    return { id, kind, style, ...inkPath(path) };
  }
  if (distance(start, to) < min) return;
  let box: Frame;
  if (kind === "arrow" || kind === "line" || kind === "measure") {
    box = lineFrame(start, to, shift);
  } else {
    if (shift || (kind === "magnify" && style.round)) {
      const size = Math.max(Math.abs(to.x - start.x), Math.abs(to.y - start.y));
      to = { x: start.x + (to.x < start.x ? -size : size), y: start.y + (to.y < start.y ? -size : size) };
    }
    box = rectFrame(rectBetween(start, to));
    if (box.width < min || box.height < min) return;
  }
  return { id, kind, style, frame: box };
}
