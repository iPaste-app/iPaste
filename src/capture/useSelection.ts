import { computed, ref, shallowRef } from "vue";
import {
  adjust, clamp, constrain, contains, fitImage, fromCorners, full, offset, project, readableRegion, unproject,
  type Handle, type Point, type Rect, type Transform,
} from "./geometry";
import { useDesktopViewport } from "./useDesktopViewport";
import { useWindowSnap } from "./useWindowSnap";
import { maskImage, type FrameInfo, type SelectionMode } from "./frame";

const LAST_REGION = "ipaste.capture.region";
type Drag = { id: number; kind: Handle | "move" | "draw" | "pan"; start: Point; original: Rect | null; snap: Rect | null; client: Point };

export function useSelection(pick: (p: Point) => void, onError: (error: unknown) => void) {
  const source = shallowRef<HTMLCanvasElement>();
  const frame = shallowRef<FrameInfo>();
  const edited = ref(false);
  const mode = ref<SelectionMode>("region");
  const rect = shallowRef<Rect | null>(null);
  const saved = shallowRef<Rect | null>(null);
  const regions = ref<Rect[]>([]);
  const removedRegions: Rect[] = [];
  const trail = ref<Point[]>([]);
  const drag = shallowRef<Drag | null>(null);
  const pointer = shallowRef<Point>({ x: 0, y: 0 });
  const { display, desktopView, monitors, monitor, displayRect, viewport, ratio, hud, resize } = useDesktopViewport(frame, relative => {
    if (relative !== 1) {
      // Keep the pointer over the same physical pixel, not the original launch location.
      pointer.value = { x: pointer.value.x * relative, y: pointer.value.y * relative };
      cancelDrag();
    }
    fit();
  });
  const imageView = shallowRef<Transform>({ x: 0, y: 0, scale: 1 });
  const view = computed(() => edited.value ? imageView.value : desktopView.value);
  const pixel = computed(() => unproject(pointer.value, view.value, source.value ?? viewport.value));
  const canSnap = computed(() => !rect.value && !drag.value && !edited.value && mode.value === "region");
  const { hover, step } = useWindowSnap(frame, pixel, displayRect, canSnap);
  const selected = computed(() => Boolean(rect.value && !drag.value));
  const visual = computed(() => rect.value ?? hover.value);
  const box = computed(() => visual.value && project(visual.value, view.value));
  const absolute = computed(() => !edited.value && rect.value && frame.value ? offset(rect.value, frame.value.bounds) : null);

  function fit() {
    if (edited.value && source.value) imageView.value = fitImage(source.value, monitor.value, ratio.value, hud.value.zoom);
  }
  function clearSelection(next: SelectionMode = "region") {
    drag.value = null;
    rect.value = null;
    mode.value = next;
    regions.value = [];
    removedRegions.length = 0;
    trail.value = [];
  }

  function stepRegion(action: "undo" | "redo") {
    const undo = action === "undo";
    const region = (undo ? regions.value : removedRegions).pop();
    if (!region) return false;
    (undo ? removedRegions : regions.value).push(region);
    return true;
  }

  function edit(image: HTMLCanvasElement) {
    clearSelection();
    source.value = image;
    edited.value = true;
    rect.value = full(image);
    fit();
  }

  function load({ info, source: bitmap }: { info: FrameInfo; source: HTMLCanvasElement }) {
    clearSelection();
    edited.value = false;
    frame.value = info;
    source.value = bitmap;
    resize();
    const [x, y] = info.cursor;
    pointer.value = { x: (x - info.bounds.x) * desktopView.value.scale, y: (y - info.bounds.y) * desktopView.value.scale };
    display.value = Math.max(0, info.monitors.findIndex(r => contains(r, { x, y })));
    try {
      const region = readableRegion(JSON.parse(localStorage.getItem(LAST_REGION) ?? "null"), info.bounds);
      saved.value = region;
    } catch { saved.value = null; }
    if (info.imageSize) edit(bitmap);
  }

  function remember() {
    if (!absolute.value) return;
    try { localStorage.setItem(LAST_REGION, JSON.stringify(absolute.value)); }
    catch { /* A preference write must never prevent completing a capture. */ }
  }

  function select(area: Rect) {
    clearSelection();
    rect.value = constrain(area, source.value!);
    const center = project(rect.value, view.value);
    const index = monitors.value.findIndex(r => contains(r, { x: center.x + center.width / 2, y: center.y + center.height / 2 }));
    if (index >= 0) display.value = index;
  }

  // Nudge in source pixels, never CSS units. Keep the HUD on the same screen
  // while part of the crop is still visible there, and don't lose it in a gap.
  function nudge(delta: Point) {
    const current = rect.value;
    if (!current || !source.value || drag.value || mode.value !== "region") return;
    const next = adjust(current, "move", delta, source.value);
    if (current.x === next.x && current.y === next.y) return;
    if (!edited.value && frame.value?.monitors.length) {
      const area = offset(next, frame.value.bounds);
      const overlaps = (m: Rect) => area.x < m.x + m.width && m.x < area.x + area.width &&
        area.y < m.y + m.height && m.y < area.y + area.height;
      if (!overlaps(frame.value.monitors[display.value])) {
        const index = frame.value.monitors.findIndex(overlaps);
        if (index < 0) return;
        display.value = index;
      }
    }
    rect.value = next;
  }

  function multiDone() {
    if (!source.value || !regions.value.length) return;
    try { edit(maskImage(source.value, regions.value)); } catch (error) { onError(error); }
  }

  function point(event: PointerEvent | WheelEvent) {
    pointer.value = { x: event.clientX, y: event.clientY };
    if (!edited.value && (!rect.value || drag.value)) {
      const index = monitors.value.findIndex(m => contains(m, pointer.value));
      if (index >= 0) display.value = index;
    }
  }

  function switchWindowLevel(event: WheelEvent) {
    if (!canSnap.value || !event.deltaY) return;
    point(event);
    step(event.deltaY);
  }

  function start(event: PointerEvent, kind: Drag["kind"] = "draw") {
    if (!source.value || drag.value || event.button !== 0) return;
    point(event);
    if (mode.value === "picker") return pick(pixel.value);
    const start = unproject(pointer.value, view.value, source.value, true);
    if (kind === "draw" && edited.value && !contains(project(full(source.value), view.value), pointer.value)) kind = "pan";
    if (kind === "draw" && mode.value === "lasso") trail.value = [start];
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    drag.value = { id: event.pointerId, kind, original: rect.value, snap: hover.value, start, client: pointer.value };
  }

  function move(event: PointerEvent) {
    const d = drag.value;
    if (!source.value || (d && d.id !== event.pointerId)) return;
    point(event);
    if (!d) return;
    if (d.kind === "pan") {
      pan({ x: pointer.value.x - d.client.x, y: pointer.value.y - d.client.y });
      d.client = pointer.value;
      return;
    }
    const p = unproject(pointer.value, view.value, source.value, true);
    if (d.kind !== "draw") {
      rect.value = adjust(d.original!, d.kind, { x: p.x - d.start.x, y: p.y - d.start.y }, source.value);
    } else if (mode.value === "lasso") {
      const last = trail.value[trail.value.length - 1];
      if (last.x !== p.x || last.y !== p.y) trail.value.push(p);
    } else if (Math.hypot(pointer.value.x - d.client.x, pointer.value.y - d.client.y) >= 2) {
      rect.value = constrain(fromCorners(d.start, p), source.value);
    }
  }

  function end(event: PointerEvent) {
    const d = drag.value;
    if (!d || d.id !== event.pointerId || !source.value) return;
    move(event);
    drag.value = null;
    if (d.kind !== "draw") return;
    if (mode.value === "lasso") {
      if (trail.value.length >= 3) {
        const points = trail.value;
        const area = points.reduce<Point & { right: number; bottom: number }>((r, p) => ({
          x: Math.min(r.x, p.x), y: Math.min(r.y, p.y), right: Math.max(r.right, p.x), bottom: Math.max(r.bottom, p.y),
        }), { ...points[0], right: points[0].x, bottom: points[0].y });
        try { edit(maskImage(source.value, [fromCorners(area, { x: area.right, y: area.bottom })], points)); }
        catch (error) { onError(error); }
      }
      trail.value = [];
    } else if (mode.value === "multi") {
      if (rect.value) {
        removedRegions.length = 0;
        regions.value.push(rect.value);
      }
      rect.value = null;
    } else if (!rect.value) rect.value = d.original ?? d.snap;
  }

  function cancelDrag() {
    const d = drag.value;
    if (!d) return;
    if (d.kind !== "pan") rect.value = d.original;
    drag.value = null;
    trail.value = [];
  }

  function pan(by: Point) {
    const area = monitor.value;
    const v = imageView.value;
    const w = source.value!.width * v.scale, h = source.value!.height * v.scale;
    const pad = 44 * hud.value.zoom;
    imageView.value = {
      scale: v.scale,
      x: clamp(v.x + by.x, area.x + Math.min(w, pad) - w, area.x + area.width - Math.min(w, pad)),
      y: clamp(v.y + by.y, area.y + Math.min(h, pad) - h, area.y + area.height - Math.min(h, pad)),
    };
  }

  function zoom(factor: number, anchor?: Point) {
    if (!edited.value || !source.value) return;
    const area = monitor.value;
    const p = anchor ?? { x: area.x + area.width / 2, y: area.y + area.height / 2 };
    const v = imageView.value;
    const scale = clamp(v.scale * factor, fitImage(source.value, area, ratio.value, hud.value.zoom).scale / 2, 8);
    imageView.value = { scale, x: p.x + (v.x - p.x) * scale / v.scale, y: p.y + (v.y - p.y) * scale / v.scale };
    pan({ x: 0, y: 0 });
  }

  return {
    frame, source, edited, mode, rect, saved, regions, trail, drag, pointer, monitor, displayRect, hud, ratio,
    view, selected, pixel, box, visual, absolute, fit, edit, load, remember, clearSelection, select, nudge,
    multiDone, stepRegion, start, move, end, cancelDrag, switchWindowLevel, zoom, pan,
  };
}
