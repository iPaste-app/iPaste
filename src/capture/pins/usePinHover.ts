import { onScopeDispose } from "vue";
import type { Point } from "../geometry";

// Show only after a short dwell. A transient leave while the OS expands the
// window must not race a menu, wheel gesture, or the next pointer enter.
export function usePinHover(
  available: () => boolean,
  expanded: () => boolean,
  show: (at: Point, current: () => boolean) => Promise<void>,
  restore: () => Promise<void>,
  report: (error: unknown) => void,
) {
  const small = window.matchMedia?.("(width < 102px), (height < 52px)");
  let generation = 0;
  let timer: number | undefined;
  let leaving = false;
  let work = Promise.resolve();

  function stop() {
    ++generation;
    clearTimeout(timer);
    timer = undefined;
    leaving = false;
    return work;
  }

  function hover(event: PointerEvent) {
    if (leaving) void stop();
    if (event.buttons || timer != null || expanded() || !available()) return;
    if (!(small?.matches ?? (innerWidth < 102 || innerHeight < 52))) return;
    const at = { x: event.clientX, y: event.clientY };
    const current = generation;
    timer = window.setTimeout(() => {
      work = work.then(async () => {
        const valid = () => current === generation && available() && !expanded();
        if (valid()) await show(at, valid);
      }).catch(report).finally(() => { if (current === generation) timer = undefined; });
    }, 120);
  }

  function leave() {
    void stop();
    if (!expanded()) return;
    leaving = true;
    const current = generation;
    timer = window.setTimeout(() => {
      work = work.then(async () => {
        if (current === generation && expanded()) await restore();
      }).catch(report);
    }, 90);
  }

  onScopeDispose(() => { void stop(); }, true);
  return { hover, leave, stop };
}
