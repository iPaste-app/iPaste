import { computed, ref, shallowRef, watch, type Ref } from "vue";
import type { Point, Rect, Size } from "./geometry";
import { placeDock, placePanel } from "./popup/placement";
import type { OpenPopup } from "./popup/useToolbarPopup";

interface Anchor { box: Rect; monitor: Rect; zoom: number; tool: string }

export function useToolbarPosition(props: Anchor, menu: Ref<OpenPopup | undefined>) {
  const main = ref<HTMLElement>();
  const popup = ref<HTMLElement>();
  const manual = shallowRef<Point>();
  const grab = shallowRef<Point>();
  const bar = shallowRef({ width: 600, height: 46 });
  const inspectorSize = shallowRef({ width: 360, height: 40 });
  const menuSize = shallowRef({ width: 324, height: 64 });
  const triggerOffset = shallowRef<number>();
  function measure(node: HTMLElement | undefined, size: Ref<Size>) {
    if (!node?.offsetWidth) return;
    const width = node.offsetWidth, height = Math.max(node.offsetHeight, node.scrollHeight);
    if (size.value.width !== width || size.value.height !== height) size.value = { width, height };
  }
  function refresh() {
    measure(main.value, bar);
    measure(popup.value, menu.value ? menuSize : inspectorSize);
    // A dock-relative offset in HUD units follows dragging across scaled monitors.
    const button = menu.value?.trigger.getBoundingClientRect();
    triggerOffset.value = button?.width && main.value
      ? (button.left + button.width / 2 - main.value.getBoundingClientRect().left) / props.zoom
      : undefined;
  }
  const observer = new ResizeObserver(refresh);
  watch([main, popup, menu, () => props.tool, () => props.zoom, () => props.monitor.width], (_, __, cleanup) => {
    // A capped popup can stay the same height while selection actions or new
    // style rows change its scrollHeight. Observe the content as well.
    for (const node of [main.value, popup.value, popup.value?.firstElementChild, menu.value?.trigger]) {
      if (node) observer.observe(node);
    }
    cleanup(() => observer.disconnect());
    refresh();
  }, { flush: "post" });
  const position = computed(() => placeDock(props.monitor, props.box, bar.value, manual.value));
  const dock = computed(() => ({
    left: `${position.value.x}px`, top: `${position.value.y}px`, maxWidth: `${props.monitor.width - 22}px`,
  }));
  const inspector = computed(() => placePanel(props.monitor, props.box, position.value, inspectorSize.value));
  const needsToggle = computed(() => props.tool !== "none" && inspector.value.overlay);
  const popupStyle = computed(() => {
    const p = menu.value
      ? placePanel(props.monitor, props.box, position.value, menuSize.value, triggerOffset.value ?? bar.value.width / 2)
      : inspector.value;
    const { down, top, bottom } = p.slot;
    return {
      left: `${p.x}px`, maxWidth: `${p.maxWidth}px`, maxHeight: `${p.maxHeight}px`,
      top: `${down ? top : bottom}px`, transform: down ? undefined : "translateY(-100%)",
    };
  });
  function startDrag(event: PointerEvent) {
    if (event.button !== 0) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    grab.value = { x: event.clientX / props.zoom - position.value.x, y: event.clientY / props.zoom - position.value.y };
  }
  function move(event: PointerEvent) {
    if (!grab.value) return;
    manual.value = { x: event.clientX / props.zoom - grab.value.x, y: event.clientY / props.zoom - grab.value.y };
  }
  return { main, popup, dock, popupStyle, needsToggle, manual, grab, startDrag, move };
}
