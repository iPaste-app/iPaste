export function clipColumnCount(panelWidth: number, sidebarWidth = 0): 1 | 2 {
  return panelWidth - sidebarWidth < 320 ? 1 : 2;
}

export function selectionDelta(key: string, columns: number): number | null {
  const rowSize = Math.max(1, columns);
  switch (key) {
    case "ArrowDown": return rowSize;
    case "ArrowUp": return -rowSize;
    case "ArrowRight": return 1;
    case "ArrowLeft": return -1;
    default: return null;
  }
}

export const CONTEXT_MENU_PADDING = 8;
const SUBMENU_GAP = 8;

export type SubmenuPlacement = "left" | "right" | "page";

export function placeContextMenu(
  pointerX: number,
  menuWidth: number,
  submenuWidth: number | null,
  viewportWidth: number,
): { x: number; submenu: SubmenuPlacement } {
  const minX = CONTEXT_MENU_PADDING;
  const maxX = Math.max(minX, viewportWidth - menuWidth - CONTEXT_MENU_PADDING);
  const x = Math.min(Math.max(pointerX, minX), maxX);
  if (submenuWidth === null) return { x, submenu: "page" };

  const submenuSpace = submenuWidth + SUBMENU_GAP;
  const maxXWithSubmenuOnRight = maxX - submenuSpace;
  if (maxXWithSubmenuOnRight < minX) return { x, submenu: "page" };

  const xWithSubmenuOnRight = Math.min(x, maxXWithSubmenuOnRight);
  const xWithSubmenuOnLeft = Math.max(x, minX + submenuSpace);
  return x - xWithSubmenuOnRight <= xWithSubmenuOnLeft - x
    ? { x: xWithSubmenuOnRight, submenu: "right" }
    : { x: xWithSubmenuOnLeft, submenu: "left" };
}
