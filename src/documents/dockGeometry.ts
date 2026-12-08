export type Edge = "left" | "right";
export interface Point {
  x: number;
  y: number;
}
export interface Size {
  width: number;
  height: number;
}
export interface Area {
  position: Point;
  size: Size;
}
export interface Bounds extends Point, Size {}
const clamp = (n: number, lo: number, hi: number) =>
  Math.round(Math.max(lo, Math.min(n, Math.max(lo, hi))));
export const TAB = { width: 44, height: 52 };
export function edgeAt(
  rect: Bounds,
  area: Area,
  scale: number,
  force = false,
): Edge | null {
  const left = rect.x - area.position.x,
    right = area.position.x + area.size.width - rect.x - rect.width;
  const edge = left <= right ? "left" : "right";
  return force || Math.min(left, right) <= 12 * scale ? edge : null;
}
export function fit(rect: Bounds, area: Area): Bounds {
  const width = Math.min(rect.width, area.size.width),
    height = Math.min(rect.height, area.size.height);
  return {
    width,
    height,
    x: clamp(
      rect.x,
      area.position.x,
      area.position.x + area.size.width - width,
    ),
    y: clamp(
      rect.y,
      area.position.y,
      area.position.y + area.size.height - height,
    ),
  };
}
export function tabBounds(
  edge: Edge,
  centerY: number,
  area: Area,
  scale: number,
): Bounds {
  const width = Math.round(TAB.width * scale),
    height = Math.round(TAB.height * scale);
  return fit(
    {
      width,
      height,
      x:
        edge === "left"
          ? area.position.x
          : area.position.x + area.size.width - width,
      y: centerY - height / 2,
    },
    area,
  );
}
// Keep logical dimensions and the distance from the chosen edge across monitor / DPI changes.
export function remember(
  rect: Bounds,
  tab: Bounds,
  edge: Edge,
  area: Area,
  k: number,
) {
  const r = fit(rect, area);
  return {
    width: r.width / k,
    height: r.height / k,
    inset:
      (edge === "left"
        ? r.x - area.position.x
        : area.position.x + area.size.width - r.x - r.width) / k,
    dy: (r.y - tab.y) / k,
  };
}
export function resume(
  saved: ReturnType<typeof remember>,
  tabY: number,
  edge: Edge,
  area: Area,
  k: number,
) {
  const width = Math.round(saved.width * k),
    height = Math.round(saved.height * k);
  return fit(
    {
      width,
      height,
      x:
        edge === "left"
          ? area.position.x + saved.inset * k
          : area.position.x + area.size.width - width - saved.inset * k,
      y: tabY + saved.dy * k,
    },
    area,
  );
}
