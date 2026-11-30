import { onUnmounted, ref } from "vue";
import {
  getCurrentWindow,
  currentMonitor,
  PhysicalPosition,
  PhysicalSize,
  LogicalSize,
} from "@tauri-apps/api/window";
export function useDock(report: (e: unknown) => void) {
  const win = getCurrentWindow(),
    collapsed = ref(false);
  let size: PhysicalSize | undefined,
    busy = false,
    timer: ReturnType<typeof setTimeout>,
    off: (() => void) | undefined,
    disposed = false;
  async function snap(force = false) {
    if (busy && !force) return;
    const m = await currentMonitor();
    if (!m) return;
    const pos = await win.outerPosition(),
      s = await win.outerSize(),
      a = m.workArea;
    const left = a.position.x,
      right = Math.max(left, left + a.size.width - s.width),
      x = Math.abs(pos.x - left) <= Math.abs(pos.x - right) ? left : right;
    if (!force && Math.abs(x - pos.x) > 14 * m.scaleFactor) return;
    const y = Math.max(
      a.position.y,
      Math.min(pos.y, a.position.y + a.size.height - s.height),
    );
    if (pos.x !== x || pos.y !== y)
      await win.setPosition(new PhysicalPosition(x, y));
  }
  async function toggle() {
    if (busy) return;
    busy = true;
    try {
      if (!collapsed.value) {
        await snap(true);
        size = await win.innerSize();
        await win.setMinSize(new LogicalSize(56, 48));
        await win.setSize(new LogicalSize(56, 48));
        collapsed.value = true;
      } else {
        await win.setMinSize(new LogicalSize(350, 245));
        if (size) await win.setSize(size);
        collapsed.value = false;
      }
      await snap(true);
    } finally {
      busy = false;
    }
  }
  void win
    .onMoved(() => {
      clearTimeout(timer);
      timer = setTimeout(() => void snap().catch(report), 180);
    })
    .then((stop) => {
      if (disposed) stop();
      else off = stop;
    })
    .catch(report);
  onUnmounted(() => {
    disposed = true;
    clearTimeout(timer);
    off?.();
  });
  return { collapsed, toggle, snap };
}
