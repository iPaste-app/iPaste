import { nextTick, ref, shallowRef, type CSSProperties } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  currentMonitor, cursorPosition, getCurrentWindow, monitorFromPoint,
  PhysicalSize, primaryMonitor, type Monitor,
} from "@tauri-apps/api/window";
import type { Point } from "../geometry";
import { tr } from "../text";
import { fitPosition, imageStyle, panelBounds, shelfBounds, type Frame, type Panel, type Shelf } from "./pinLayout";
import { usePinHover } from "./usePinHover";

const center = { x: 0.5, y: 0.5 };

async function display(atCursor = false): Promise<Monitor> {
  if (atCursor) {
    const point = await cursorPosition().catch(() => null);
    const monitor = point && await monitorFromPoint(point.x, point.y);
    if (monitor) return monitor;
  }
  const monitor = await currentMonitor() ?? await primaryMonitor();
  if (!monitor) throw new Error(tr("未找到可用屏幕", "No available display"));
  return monitor;
}

export function usePinFrame(report: (error: unknown) => void) {
  const win = getCurrentWindow();
  const windows = window.__IPASTE_DESKTOP__?.os === "windows";
  const scale = ref(1);
  const locked = ref(false);
  const panel = ref<Panel | "opening-ocr">();
  const anchor = shallowRef({ x: 0, y: 0 });
  const canvasStyle = shallowRef<CSSProperties>();
  const shelf = shallowRef<Shelf>();
  let original: HTMLCanvasElement;
  let previous: Frame | undefined;
  let zooming: Promise<void> | undefined;
  let pending = center;
  let press: PointerEvent | undefined;
  const hover = usePinHover(
    () => !!original && !panel.value && !press && !zooming,
    () => !!shelf.value, showShelf, restore, report,
  );

  async function bounds(): Promise<Frame> {
    const [position, size] = await Promise.all([win.outerPosition(), win.innerSize()]);
    return { position, size };
  }

  async function place({ position, size, clip }: Frame) {
    if (windows) return invoke<void>("place_capture_pin", {
      anchor: { position: [position.x, position.y] }, width: size.width, height: size.height, clip,
    });
    await win.setPosition(position);
    await win.setSize(size);
  }

  function scaledSize() {
    return new PhysicalSize(
      Math.max(1, Math.round(original.width * scale.value)),
      Math.max(1, Math.round(original.height * scale.value)),
    );
  }

  async function initialize(canvas: HTMLCanvasElement, index: number) {
    original = canvas;
    const { workArea, scaleFactor } = await display(true);
    const { position, size } = workArea;
    scale.value = Math.min(1, size.width * 0.85 / canvas.width, size.height * 0.85 / canvas.height);
    const target = scaledSize();
    const offset = (index % 7) * 22 * scaleFactor;
    const x = position.x + (size.width - target.width) / 2 + offset;
    const y = position.y + (size.height - target.height) / 2 + offset;
    await place({ position: fitPosition(x, y, target, workArea), size: target });
  }

  // Collapse a stream of wheel events into the latest target. Never let two
  // position/size updates interleave, or a popup race the last zoom operation.
  async function flushZoom() {
    await hover.stop();
    if (shelf.value) await restore();
    let applied: number;
    do {
      await new Promise<number>(resolve => requestAnimationFrame(resolve));
      applied = scale.value;
      const target = scaledSize();
      const pivot = pending;
      if (windows) {
        await invoke("place_capture_pin", {
          anchor: { pivot: [pivot.x, pivot.y] }, width: target.width, height: target.height,
        });
        continue;
      }
      const [{ position, size }, { workArea }] = await Promise.all([bounds(), display()]);
      const x = position.x + (size.width - target.width) * pivot.x;
      const y = position.y + (size.height - target.height) * pivot.y;
      await place({ position: fitPosition(x, y, target, workArea), size: target });
    } while (applied !== scale.value);
  }

  function zoom(value: number, pivot = center) {
    if (locked.value || panel.value || !original) return;
    const edge = Math.max(original.width, original.height);
    const min = Math.min(0.1, 48 / edge);
    const max = Math.max(1, Math.min(8, 16384 / edge));
    const next = Math.min(max, Math.max(min, value));
    if (next === scale.value) return;
    scale.value = next;
    pending = pivot;
    zooming ??= flushZoom().catch(report).finally(() => { zooming = undefined; });
  }

  function wheel(event: WheelEvent) {
    const delta = event.deltaY * (event.deltaMode === 0 ? 1 : 32);
    const box = (event.currentTarget as HTMLCanvasElement).getBoundingClientRect();
    if (!box.width || !box.height) return;
    zoom(scale.value * Math.exp(-Math.max(-200, Math.min(200, delta)) / 720), {
      x: (event.clientX - box.left) / box.width,
      y: (event.clientY - box.top) / box.height,
    });
  }

  function down(event: PointerEvent) {
    if (locked.value || panel.value || event.button !== 0 || !event.isPrimary) return;
    void hover.stop();
    press = event;
    const el = event.currentTarget as HTMLElement;
    el.setPointerCapture(event.pointerId);
    el.addEventListener("lostpointercapture", () => { press = undefined; }, { once: true });
  }

  async function move(event: PointerEvent) {
    if (press?.pointerId !== event.pointerId || !(event.buttons & 1)) return;
    if (Math.hypot(event.screenX - press.screenX, event.screenY - press.screenY) < 4) return;
    press = undefined;
    const el = event.currentTarget as HTMLElement;
    try {
      await Promise.all([hover.stop(), zooming]);
      if (shelf.value) await restore();
      if (!el.hasPointerCapture(event.pointerId)) return;
      el.releasePointerCapture(event.pointerId);
      if (!locked.value && !panel.value) await win.startDragging();
    } catch (error) { report(error); }
  }

  async function showShelf(point: Point, current: () => boolean) {
    const [pin, monitor] = await Promise.all([bounds(), display()]);
    if (!current()) return;
    const target = shelfBounds(pin, monitor, point);
    if (!target) return;
    previous = pin;
    canvasStyle.value = imageStyle(pin, target.position, monitor.scaleFactor);
    shelf.value = target.shelf;
    try { await place(target); }
    catch (error) { await restore(); throw error; }
  }

  async function openPanel(kind: Panel, point?: MouseEvent) {
    await Promise.all([hover.stop(), zooming]);
    const [current, monitor] = await Promise.all([bounds(), display()]);
    // When switching from the expanded menu, center and restore against the
    // original pin without briefly resizing the window back to the image.
    const pin = previous ?? current;
    const { position, size } = panelBounds(kind, pin, monitor);
    const changed = size.width !== current.size.width || size.height !== current.size.height ||
      position.x !== current.position.x || position.y !== current.position.y;
    shelf.value = undefined;
    canvasStyle.value = undefined;
    if (kind === "menu") {
      const { scaleFactor } = monitor;
      const left = (current.position.x - position.x) / scaleFactor;
      const top = (current.position.y - position.y) / scaleFactor;
      if (point) anchor.value = { x: point.clientX + left, y: point.clientY + top };
      if (changed || previous) canvasStyle.value = imageStyle(pin, position, scaleFactor);
    } else if (changed) {
      // Hide the pin before moving it, but measure the OCR preview only after resize.
      panel.value = "opening-ocr";
      await nextTick();
    }
    if (changed) {
      previous = pin;
      try {
        await place({ position, size });
      } catch (error) {
        panel.value = undefined;
        await dismiss();
        throw error;
      }
    }
    panel.value = kind;
  }

  async function restore() {
    if (previous) await place(previous);
    previous = undefined;
    shelf.value = undefined;
    canvasStyle.value = undefined;
    panel.value = undefined;
  }

  async function dismiss() {
    await Promise.all([hover.stop(), zooming]);
    await restore();
  }

  return { scale, locked, panel, anchor, shelf, canvasStyle, initialize, zoom, wheel, down, move,
    hover: hover.hover, leave: hover.leave, openPanel, dismiss };
}
