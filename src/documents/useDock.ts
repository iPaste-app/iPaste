import { ref } from "vue";
import {
  getCurrentWindow,
  currentMonitor,
  LogicalSize,
  PhysicalPosition,
  PhysicalSize,
} from "@tauri-apps/api/window";
import { docApi } from "./api";
import {
  edgeAt,
  tabBounds,
  remember,
  resume,
  TAB,
  type Bounds,
  type Edge,
} from "./dockGeometry";
export function useDock(closeDrawer: () => void) {
  const win = getCurrentWindow(),
    collapsed = ref(false),
    edge = ref<Edge>("right"),
    busy = ref(false);
  let saved: ReturnType<typeof remember> | undefined;
  let wasPinned = true;
  const bounds = async (): Promise<Bounds> => {
    const [p, s] = await Promise.all([win.outerPosition(), win.innerSize()]);
    return { x: p.x, y: p.y, width: s.width, height: s.height };
  };
  const min = (tab: boolean) =>
    win.setMinSize(
      new LogicalSize(tab ? TAB.width : 350, tab ? TAB.height : 245),
    );
  const apply = async (r: Bounds) => {
    await win.setSize(new PhysicalSize(r.width, r.height));
    await win.setPosition(new PhysicalPosition(r.x, r.y));
  };
  async function collapse(force = true) {
    if (busy.value || collapsed.value) return;
    busy.value = true;
    try {
      if (await win.isMaximized()) {
        if (!force) return;
        await win.unmaximize();
      }
      const m = await currentMonitor();
      if (!m) return;
      const side = edgeAt(await bounds(), m.workArea, m.scaleFactor, force);
      if (!side) return;
      closeDrawer();
      const rect = await bounds();
      const tab = tabBounds(
        side,
        rect.y + rect.height / 2,
        m.workArea,
        m.scaleFactor,
      );
      saved = remember(rect, tab, side, m.workArea, m.scaleFactor);
      wasPinned = await win.isAlwaysOnTop();
      edge.value = side;
      try {
        await min(true);
        await apply(tab);
        if (!wasPinned) await win.setAlwaysOnTop(true);
        await docApi.setDocked(true);
        collapsed.value = true;
      } catch (e) {
        await docApi.setDocked(false);
        if (!wasPinned) await win.setAlwaysOnTop(false);
        await min(false);
        await apply(rect);
        throw e;
      }
    } finally {
      busy.value = false;
    }
  }
  async function expand() {
    if (busy.value || !collapsed.value || !saved) return;
    busy.value = true;
    try {
      const m = await currentMonitor();
      if (!m) return;
      const tab = await bounds();
      try {
        await docApi.setDocked(false);
        await min(false);
        // A cross-monitor shortcut or library request may already have placed the full native window.
        if (tab.width <= Math.ceil(TAB.width * m.scaleFactor) + 2) {
          await apply(
            resume(saved, tab.y, edge.value, m.workArea, m.scaleFactor),
          );
        }
        if (!wasPinned) await win.setAlwaysOnTop(false);
        collapsed.value = false;
      } catch (e) {
        await min(true);
        await apply(tab);
        if (!wasPinned) await win.setAlwaysOnTop(true);
        await docApi.setDocked(true);
        throw e;
      }
    } finally {
      busy.value = false;
    }
  }
  return { collapsed, edge, busy, collapse, expand };
}
