import { clamp, placeInside, type Point, type Rect, type Size } from "../geometry.ts";

const edge = 10, cropGap = 12, dockGap = 8;

// Keep the dock stationary when switching tools, even if the inspector needs
// to move to the opposite edge of the selection. All coordinates are HUD units.
export function placeDock(monitor: Rect, crop: Rect, size: Size, manual?: Point) {
  const bottom = monitor.y + monitor.height - edge;
  const right = crop.x + crop.width;
  let x = right - size.width, y = crop.y + crop.height + cropGap;
  if (y + size.height > bottom) {
    y = crop.y - cropGap - size.height;
    if (y < monitor.y + edge) {
      y = bottom - size.height - dockGap;
      if (right + cropGap + size.width <= monitor.x + monitor.width - edge) x = right + cropGap;
      else if (crop.x - cropGap - size.width >= monitor.x + edge) x = crop.x - cropGap - size.width;
    }
  }
  return { ...placeInside(manual ?? { x, y }, size, monitor, edge), ...size };
}

interface Slot { top: number; bottom: number; down: boolean; left: number; right: number }
const room = (slot: Slot) => slot.bottom - slot.top;

function inspectorSlots(sides: Slot[], crop: Rect, width: number, center: number) {
  // Intersect each side of the dock with the space outside the crop. This
  // also handles a manually dragged dock with room between it and the crop.
  const vertical = sides.flatMap(side => {
    const above = { ...side, bottom: Math.min(side.bottom, crop.y - cropGap) };
    const below = { ...side, top: Math.max(side.top, crop.y + crop.height + cropGap) };
    return side.down ? [above, below] : [below, above];
  });
  const lateral = sides.flatMap(side => {
    const left = { ...side, right: Math.min(side.right, crop.x - cropGap) };
    const right = { ...side, left: Math.max(side.left, crop.x + crop.width + cropGap) };
    return center < crop.x + crop.width / 2 ? [left, right] : [right, left];
  }).filter(slot => slot.right - slot.left >= width);
  return [...vertical, ...lateral];
}

export function placePanel(monitor: Rect, crop: Rect, dock: Rect, size: Size, menuAnchor?: number) {
  const menu = menuAnchor !== undefined;
  const maxWidth = Math.max(0, Math.min(monitor.width - 22, menu ? 360 : 660));
  const width = Math.min(size.width, maxWidth);
  const center = dock.x + (menuAnchor ?? dock.width / 2);
  const left = monitor.x + edge, right = monitor.x + monitor.width - edge;
  const above = { left, right, top: monitor.y + edge, bottom: dock.y - dockGap, down: false };
  const below = { left, right, top: dock.y + dock.height + dockGap, bottom: monitor.y + monitor.height - edge, down: true };
  const preferBelow = dock.y >= crop.y + crop.height || (dock.y + dock.height > crop.y && room(below) >= room(above));
  const sides = preferBelow ? [below, above] : [above, below];
  // Menus are transient and stay next to their button. A persistent inspector
  // must not take clicks away from the drawing surface, even after it grows.
  const slots = menu ? sides : inspectorSlots(sides, crop, width, center);
  const needed = menu ? Math.min(160, size.height) : size.height;
  let slot = slots.find(s => room(s) >= needed) ?? slots.reduce((a, b) => room(b) > room(a) ? b : a);
  // Allow scrolling a short panel, but don't leave a sliver of controls. The
  // overlay slot is only shown on explicit request from the dock.
  const overlay = !menu && room(slot) < Math.min(size.height, 88);
  if (overlay) slot = room(below) > room(above) ? below : above;
  const maxHeight = Math.max(0, room(slot));
  const height = Math.min(size.height, maxHeight);
  return {
    x: clamp(center - width / 2, slot.left, slot.right - width), y: slot.down ? slot.top : slot.bottom - height,
    width, height, maxWidth, maxHeight, overlay, slot,
  };
}
