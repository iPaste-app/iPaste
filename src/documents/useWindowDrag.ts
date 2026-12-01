import { onUnmounted } from "vue";
import {
  cursorPosition,
  currentMonitor,
  getCurrentWindow,
  PhysicalPosition,
} from "@tauri-apps/api/window";
import { TAB, tabBounds, type Edge } from "./dockGeometry";
// Capture the pointer in the originating surface. Never interpret programmatic window moves,
// resizes or a pause mid-drag as a release at the edge.
export function useWindowDrag(options: {
  edge: () => Edge | null;
  release: () => Promise<void>;
  report: (e: unknown) => void;
}) {
  const win = getCurrentWindow();
  let active = false,
    cleanup: undefined | (() => void);
  let suppressClick = false;
  function start(e: PointerEvent) {
    if (active || !e.isPrimary || e.button !== 0) return;
    const el = e.currentTarget as HTMLElement,
      id = e.pointerId,
      edge = options.edge();
    suppressClick = false;
    active = true;
    const initial = Promise.all([
      win.outerPosition(),
      cursorPosition(),
      win.scaleFactor(),
      win.isMaximized(),
      currentMonitor(),
    ]);
    let job: Promise<void> | undefined,
      again = false,
      ended = false,
      moved = false,
      abort = false;
    const paint = async () => {
      const [origin, start, k, max, m] = await initial;
      if (abort || max || !m) return;
      const p = await cursorPosition();
      if (abort) return;
      const dx = p.x - start.x,
        dy = p.y - start.y;
      if (!moved && Math.hypot(dx, dy) < 5 * k) return;
      moved = true;
      const pos = edge
        ? tabBounds(edge, origin.y + dy + (TAB.height / 2) * k, m.workArea, k)
        : { x: origin.x + dx, y: origin.y + dy };
      await win.setPosition(
        new PhysicalPosition(Math.round(pos.x), Math.round(pos.y)),
      );
    };
    const update = () => {
      again = true;
      if (!job)
        job = (async () => {
          while (again && !abort) {
            again = false;
            await paint();
          }
        })()
          .catch((err) => {
            abort = true;
            options.report(err);
          })
          .finally(() => {
            job = undefined;
          });
    };
    const move = (ev: PointerEvent) => {
      if (ev.pointerId === id && !ended) update();
    };
    const detach = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("lostpointercapture", cancel);
      el.removeEventListener("pointercancel", cancel);
      if (el.hasPointerCapture(id)) el.releasePointerCapture(id);
    };
    async function finish(cancelled: boolean) {
      if (ended) return;
      ended = true;
      detach();
      if (cancelled) abort = true;
      if (!cancelled && job) update();
      await job;
      try {
        if (!abort && moved && !edge) await options.release();
      } catch (e) {
        options.report(e);
      } finally {
        active = false;
        cleanup = undefined;
      }
    }
    const up = (ev: PointerEvent) => {
      if (ev.pointerId === id) {
        suppressClick =
          moved ||
          Math.hypot(ev.screenX - e.screenX, ev.screenY - e.screenY) > 5;
        void finish(false);
      }
    };
    const cancel = () => {
      void finish(true);
    };
    cleanup = cancel;
    el.setPointerCapture(id);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", cancel);
    el.addEventListener("lostpointercapture", cancel);
    void initial.catch((err) => {
      cancel();
      options.report(err);
    });
  }
  onUnmounted(() => cleanup?.());
  return {
    start,
    wasDrag: () => {
      const result = suppressClick;
      suppressClick = false;
      return result;
    },
  };
}
