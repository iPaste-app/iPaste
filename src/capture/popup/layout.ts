import type { ToolbarAction } from "../toolbarLayout.ts";

// Match the dock's 34px buttons, 2px gaps and 6px inset. Balance wrapped rows.
export function toolColumns(count: number, monitorWidth: number) {
  const room = Math.min(360, monitorWidth - 22) - 12;
  const limit = Math.max(1, Math.floor((room + 2) / 36));
  return count ? Math.ceil(count / Math.ceil(count / limit)) : 1;
}

function section(action: ToolbarAction) {
  if (action === "style" || action === "join") return "studio";
  if (action === "gif" || action === "video") return "record";
  if (action === "reselect" || action === "size") return "bounds";
  return "output";
}

// Draw dividers between runs, never regroup a user's custom order.
export function divider(actions: ToolbarAction[], index: number) {
  if (!index || section(actions[index - 1]) === section(actions[index])) return false;
  return (index > 1 && section(actions[index - 2]) === section(actions[index - 1])) ||
    (index + 1 < actions.length && section(actions[index + 1]) === section(actions[index]));
}

export function nextItem(key: string, index: number, count: number, columns: number) {
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  const vertical = key === "ArrowDown" || key === "ArrowUp";
  if (!vertical && key !== "ArrowLeft" && key !== "ArrowRight") return;
  const step = key === "ArrowUp" || key === "ArrowLeft" ? -1 : 1;
  if (!vertical || count === columns) return (index + step + count) % count;
  // Wrap in the same column, skipping empty cells in an incomplete last row.
  const column = index % columns;
  const rows = Math.ceil((count - column) / columns);
  return column + ((Math.floor(index / columns) + step + rows) % rows) * columns;
}
