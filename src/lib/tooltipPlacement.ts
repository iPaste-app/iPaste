export interface TooltipViewport { x: number; y: number; width: number; height: number; zoom: number }
type Anchor = Pick<DOMRect, "left" | "right" | "top" | "bottom">;
const padding = 8;
const gap = 9;
const clamp = (n: number, low: number, high: number) => Math.max(low, Math.min(high, n));

export function tooltipWidth(view: TooltipViewport) {
  return Math.min(256, view.width - 2 * padding);
}

// Work in monitor-local HUD units. Windowed panels (in particular the 60px
// recording bar) can be too short for *either* vertical placement.
export function placeTooltip(view: TooltipViewport, anchor: Anchor, width: number, height: number) {
  const { x, y, zoom } = view;
  const x0 = x + padding, y0 = y + padding;
  const x1 = x + view.width - padding, y1 = y + view.height - padding;
  const scale = Math.min(1, (x1 - x0) / width, (y1 - y0) / height);
  const w = width * scale, h = height * scale;
  const cx = (anchor.left + anchor.right) / (2 * zoom);
  const cy = (anchor.top + anchor.bottom) / (2 * zoom);
  const bottom = anchor.bottom / zoom + gap, top = anchor.top / zoom - gap - h;
  const left = anchor.left / zoom - gap - w, right = anchor.right / zoom + gap;
  const side = bottom + h <= y1 ? "bottom" : top >= y0 ? "top" : left >= x0 ? "left" : right + w <= x1 ? "right" : "inside";
  const horizontal = side === "left" || side === "right";
  const px = clamp(horizontal ? side === "left" ? left : right : cx - w / 2, x0, x1 - w);
  const py = clamp(side === "top" ? top : side === "bottom" ? bottom : cy - h / 2, y0, y1 - h);
  return {
    side, center: (px + w / 2) * zoom, top: py * zoom, zoom: scale * zoom,
    arrowX: horizontal ? (side === "left" ? width : 0) : clamp((cx - px) / scale, 10, width - 10),
    arrowY: horizontal ? clamp((cy - py) / scale, 10, height - 10) : side === "top" ? height : 0,
    rotation: { top: 225, bottom: 45, right: -45, left: 135, inside: 0 }[side],
  };
}