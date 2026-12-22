import { onScopeDispose, shallowRef } from "vue";
import type { ToolbarGroup } from "../../capture/toolbarLayout";

export type ToolbarMove = { group: ToolbarGroup; from: number; to: number };

// Pointer capture also works in WebViews where native file drop intercepts HTML drag events.
export function useToolbarDrag(
  scrollArea: () => HTMLElement | undefined,
  previewBottom: () => number,
  commit: (move: ToolbarMove) => void,
) {
  const drag = shallowRef<ToolbarMove>();
  let source: { list: HTMLElement; pointer: number } | undefined;
  let frame = 0;

  function start(event: PointerEvent, group: ToolbarGroup, from: number) {
    if (event.button !== 0 || source) return;
    const list = (event.currentTarget as HTMLElement).closest("ol");
    if (!list) return;
    list.setPointerCapture(event.pointerId);
    source = { list, pointer: event.pointerId };
    drag.value = { group, from, to: from };
    window.addEventListener("blur", cancelDrag);
  }

  function locate(x: number, y: number, autoScroll: boolean) {
    const area = scrollArea();
    if (!area || !source || !drag.value) return;
    const { list } = source;
    const bounds = list.getBoundingClientRect();
    const bottom = area.getBoundingClientRect().bottom;
    const top = previewBottom();
    const { group, from } = drag.value;
    let to = from;
    // Never accept a drop over the other column, including when columns stack.
    if (x >= bounds.left && x <= bounds.right && y >= bounds.top && y <= bounds.bottom && y >= top && y <= bottom) {
      const rows = Array.from(list.children);
      const hit = rows.findIndex(row => y < row.getBoundingClientRect().bottom);
      to = hit < 0 ? rows.length - 1 : hit;
      const step = y < top + 24 ? -6 : y > bottom - 24 ? 6 : 0;
      if (autoScroll && step) {
        frame = requestAnimationFrame(() => {
          const before = area.scrollTop;
          area.scrollTop += step;
          if (area.scrollTop !== before) locate(x, y, true);
        });
      }
    }
    if (to !== drag.value.to) drag.value = { group, from, to };
  }

  function move(event: PointerEvent) {
    if (event.pointerId !== source?.pointer) return;
    cancelAnimationFrame(frame);
    locate(event.clientX, event.clientY, true);
  }

  function drop(event: PointerEvent) {
    if (event.pointerId !== source?.pointer) return;
    locate(event.clientX, event.clientY, false);
    const change = drag.value;
    cancelDrag();
    if (change && change.from !== change.to) commit(change);
  }

  function cancelDrag() {
    if (!source) return false;
    const { list, pointer } = source;
    source = undefined;
    drag.value = undefined;
    cancelAnimationFrame(frame);
    window.removeEventListener("blur", cancelDrag);
    if (list.hasPointerCapture(pointer)) list.releasePointerCapture(pointer);
    return true;
  }

  onScopeDispose(cancelDrag);
  return { drag, start, move, drop, cancelDrag };
}
