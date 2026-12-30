import type { ObjectDirective } from "vue";

type Track = { update: () => void; observer: ResizeObserver };
const tracks = new WeakMap<HTMLElement, Track>();
const defaultSelection = ':scope > [aria-pressed="true"], :scope > [aria-current="page"]';

// Each group shares one highlight. Follow the committed selection, never the pointer.
export const vSettingsTrack: ObjectDirective<HTMLElement, string | undefined> = {
  mounted(el, { value: selector = defaultSelection }) {
    if (typeof ResizeObserver === "undefined") return;
    let selected: Element | null = null;
    function measure(animate: boolean) {
      const next = el.querySelector(selector);
      if (animate && next === selected) return;
      const box = next?.getBoundingClientRect();
      el.classList.toggle("is-sliding", animate && !!selected && !!box?.width);
      if (!box?.width || !box.height) {
        selected = null;
        el.style.removeProperty("--slide-width");
        el.style.removeProperty("--slide-height");
        return;
      }
      selected = next;
      const origin = el.getBoundingClientRect();
      el.style.setProperty("--slide-x", (box.left - origin.left - el.clientLeft) + "px");
      el.style.setProperty("--slide-y", (box.top - origin.top - el.clientTop) + "px");
      el.style.setProperty("--slide-width", box.width + "px");
      el.style.setProperty("--slide-height", box.height + "px");
    }

    // Also remeasure after a locale change, window resize or a hidden panel reopening.
    const observer = new ResizeObserver(() => measure(false));
    observer.observe(el);
    for (const item of el.children) observer.observe(item);
    measure(false);
    tracks.set(el, { observer, update: () => measure(true) });
  },
  updated(el) {
    tracks.get(el)?.update();
  },
  unmounted(el) {
    tracks.get(el)?.observer.disconnect();
    tracks.delete(el);
  },
};
