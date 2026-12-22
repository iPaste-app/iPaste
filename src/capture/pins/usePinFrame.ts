import { nextTick, ref, shallowRef, type CSSProperties } from "vue";
import {
  currentMonitor, cursorPosition, getAllWindows, getCurrentWindow, monitorFromPoint,
  PhysicalPosition, PhysicalSize, primaryMonitor, type Monitor,
} from "@tauri-apps/api/window";
import { tr } from "../text";

interface Frame {
  position: PhysicalPosition;
  size: PhysicalSize;
}

type Panel = "menu" | "ocr";
// CSS pixels. OCR owns the window; only the editor's overlay needs a gutter.
const panelSize = { menu: [240, 262], ocr: [980, 640] };
const center = { x: 0.5, y: 0.5 };

// Use physical pixels throughout: at 100% each source pixel covers one screen pixel.
function fitPosition(x: number, y: number, size: PhysicalSize, area: Frame) {
  function clamp(value: number, start: number, room: number) {
    return Math.round(Math.min(start + Math.max(0, room), Math.max(start + Math.min(0, room), value)));
  }
  return new PhysicalPosition(
    clamp(x, area.position.x, area.size.width - size.width),
    clamp(y, area.position.y, area.size.height - size.height),
  );
}

// A menu expands the pin in place. OCR replaces it, even for very large pins.
function panelBounds(kind: Panel, pin: Frame, { workArea, scaleFactor }: Monitor): Frame {
  const [width, height] = panelSize[kind];
  function extent(logical: number, current: number, limit: number) {
    const pixels = Math.ceil(logical * scaleFactor);
    return Math.min(limit, kind === "ocr" ? pixels : Math.max(current, pixels));
  }
  const size = new PhysicalSize(
    extent(width, pin.size.width, workArea.size.width),
    extent(height, pin.size.height, workArea.size.height),
  );
  const pivot = kind === "ocr" ? .5 : 0;
  const position = fitPosition(
    pin.position.x + (pin.size.width - size.width) * pivot,
    pin.position.y + (pin.size.height - size.height) * pivot,
    size, workArea,
  );
  return { position, size };
}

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
  const scale = ref(1);
  const locked = ref(false);
  const panel = ref<Panel | "opening-ocr">();
  const anchor = shallowRef({ x: 0, y: 0 });
  const canvasStyle = shallowRef<CSSProperties>();
  let original: HTMLCanvasElement;
  let previous: Frame | undefined;
  let zooming: Promise<void> | undefined;
  let pending = center;
  let press: PointerEvent | undefined;

  async function bounds(): Promise<Frame> {
    const [position, size] = await Promise.all([win.outerPosition(), win.innerSize()]);
    return { position, size };
  }

  async function place({ position, size }: Frame) {
    await win.setPosition(position);
    await win.setSize(size);
  }

  function scaledSize() {
    return new PhysicalSize(
      Math.max(1, Math.round(original.width * scale.value)),
      Math.max(1, Math.round(original.height * scale.value)),
    );
  }

  async function initialize(canvas: HTMLCanvasElement) {
    original = canvas;
    const [{ workArea, scaleFactor }, windows] = await Promise.all([display(true), getAllWindows()]);
    const { position, size } = workArea;
    scale.value = Math.min(1, size.width * 0.85 / canvas.width, size.height * 0.85 / canvas.height);
    const target = scaledSize();
    const count = windows.filter(w => w.label.startsWith("capture-pin-")).length;
    const offset = ((count - 1) % 7) * 22 * scaleFactor;
    const x = position.x + (size.width - target.width) / 2 + offset;
    const y = position.y + (size.height - target.height) / 2 + offset;
    await place({ position: fitPosition(x, y, target, workArea), size: target });
  }

  // Collapse a stream of wheel events into the latest target. Never let two
  // position/size updates interleave, or a popup race the last zoom operation.
  async function flushZoom() {
    let applied: number;
    do {
      const [{ position, size }, { workArea }] = await Promise.all([bounds(), display()]);
      const target = scaledSize();
      const x = position.x + (size.width - target.width) * pending.x;
      const y = position.y + (size.height - target.height) * pending.y;
      applied = scale.value;
      await place({ position: fitPosition(x, y, target, workArea), size: target });
    } while (applied !== scale.value);
  }

  function zoom(value: number, pivot = center) {
    if (locked.value || panel.value) return;
    const edge = Math.max(original.width, original.height);
    const min = Math.min(0.1, 48 / edge);
    const max = Math.max(1, Math.min(8, 16384 / edge));
    scale.value = Math.min(max, Math.max(min, value));
    pending = pivot;
    zooming ??= flushZoom().catch(report).finally(() => { zooming = undefined; });
  }

  function wheel(event: WheelEvent) {
    const delta = event.deltaY * (event.deltaMode === 0 ? 1 : 32);
    zoom(scale.value * Math.exp(-Math.max(-200, Math.min(200, delta)) / 720), {
      x: event.clientX / innerWidth,
      y: event.clientY / innerHeight,
    });
  }

  function down(event: PointerEvent) {
    if (locked.value || panel.value || event.button !== 0 || !event.isPrimary) return;
    press = event;
    const el = event.currentTarget as HTMLElement;
    el.setPointerCapture(event.pointerId);
    el.addEventListener("lostpointercapture", () => { press = undefined; }, { once: true });
  }

  function move(event: PointerEvent) {
    if (press?.pointerId !== event.pointerId || !(event.buttons & 1)) return;
    if (Math.hypot(event.screenX - press.screenX, event.screenY - press.screenY) < 4) return;
    press = undefined;
    (event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
    if (!locked.value && !panel.value) void win.startDragging().catch(report);
  }

  async function openPanel(kind: Panel, point?: MouseEvent) {
    await zooming;
    const [current, monitor] = await Promise.all([bounds(), display()]);
    // When switching from the expanded menu, center and restore against the
    // original pin without briefly resizing the window back to the image.
    const pin = previous ?? current;
    const { position, size } = panelBounds(kind, pin, monitor);
    const changed = size.width !== current.size.width || size.height !== current.size.height ||
      position.x !== current.position.x || position.y !== current.position.y;
    canvasStyle.value = undefined;
    if (kind === "menu") {
      const { scaleFactor } = monitor;
      const left = (pin.position.x - position.x) / scaleFactor;
      const top = (pin.position.y - position.y) / scaleFactor;
      if (point) anchor.value = { x: point.clientX + left, y: point.clientY + top };
      if (changed) canvasStyle.value = {
        left: `${left}px`, top: `${top}px`,
        width: `${pin.size.width / scaleFactor}px`, height: `${pin.size.height / scaleFactor}px`,
      };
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

  async function dismiss() {
    if (previous) await place(previous);
    previous = undefined;
    canvasStyle.value = undefined;
    panel.value = undefined;
  }

  return { scale, locked, panel, anchor, canvasStyle, initialize, zoom, wheel, down, move, openPanel, dismiss };
}
