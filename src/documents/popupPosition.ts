type Size = { width: number; height: number };
type Point = { left: number; top: number };

// Anchor coordinates are relative to the drawer, not the desktop or scroll list.
export function leftPopupPosition(
  anchor: Point,
  drawer: Size,
  popup: Size,
): Point {
  const inset = 6;
  const fit = (n: number, max: number) =>
    Math.max(inset, Math.min(n, max - inset));
  return {
    left: fit(anchor.left - popup.width - 4, drawer.width - popup.width),
    top: fit(anchor.top, drawer.height - popup.height),
  };
}
