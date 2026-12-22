import { computed, shallowRef, watch } from "vue";
import { distance, intersectsMark, pick, rectBetween } from "./geometry.ts";
import { append } from "./history.ts";
import { drawMark, inkTool, type Drawing } from "./marks.ts";
import { useBrushCursor } from "./useBrushCursor.ts";
import { handleAt, transform, type Transform } from "./transform.ts";
import type { Bounds, LayerProps, Point, Scene } from "./types.ts";
import type { useEditor } from "./useEditor.ts";

type Action =
  | { type: "draw"; drawing: Drawing }
  | { type: "marquee"; additive: boolean }
  | { type: "transform"; transform: Transform; toggle?: number };
interface Gesture {
  id: number;
  canvas: HTMLCanvasElement;
  start: Point;
  end: Point;
  shift: boolean;
  base: Scene;
  action: Action;
}
export interface Preview { scene: Scene; marquee?: Bounds; drawing?: boolean }

export function usePointer(props: LayerProps, editor: ReturnType<typeof useEditor>, invalidate: () => void) {
  const { history, selected } = editor;
  const { scene } = history;
  let gesture: Gesture | undefined;
  const cursor = shallowRef<string>();
  const { brush, track, hide } = useBrushCursor(props, editor.prefs.get);
  // Geometry stays in source pixels. Handles and hit tolerance belong to the
  // active display's UI, which may use a different DPI than the host WebView.
  const controlScale = computed(() => props.scale / (props.controlZoom ?? 1));
  const defaultCursor = computed(() => props.tool === "select" ? "default" :
    props.tool === "text" || props.tool === "bubble" ? "text" : "crosshair");

  function point(event: MouseEvent, canvas: HTMLCanvasElement) {
    const rect = canvas.getBoundingClientRect();
    return {
      x: props.bounds.x + (event.clientX - rect.left) / props.scale,
      y: props.bounds.y + (event.clientY - rect.top) / props.scale,
    };
  }
  function target(p: Point) {
    const handle = handleAt(selected.value, props.bounds, controlScale.value, p);
    const items = props.tool === "select" ? scene.value.items : selected.value;
    const item = handle ? undefined : pick(items, p, 4 / controlScale.value, props.tool === "select");
    return { item, handle };
  }
  function start(event: PointerEvent, p: Point): Action | undefined {
    const tool = props.tool;
    if (tool === "none") return;
    const { item, handle } = target(p);
    const additive = event.shiftKey || event.ctrlKey || event.metaKey;
    if (handle) {
      cursor.value = handle.type === "rotate" ? "grabbing" : handle.cursor;
      return { type: "transform", transform: { start: p, scene: scene.value, items: selected.value, handle } };
    }
    if (item && (tool === "select" || (!additive && tool !== "number"))) {
      const ids = scene.value.selected;
      const wasSelected = ids.includes(item.id);
      if (!wasSelected) history.select(additive ? [...ids, item.id] : [item.id]);
      cursor.value = "move";
      return {
        type: "transform", toggle: wasSelected && additive ? item.id : undefined,
        transform: { start: p, scene: scene.value, items: selected.value },
      };
    }
    if (tool === "select") return { type: "marquee", additive };
    if (tool === "text" || tool === "bubble") {
      const existing = pick(scene.value.items, p, 1 / controlScale.value);
      if (existing?.kind === tool) editor.beginText(existing, true);
      else editor.placeText(tool, p);
      return;
    }
    if (tool === "number") {
      editor.placeNumber(p);
      return;
    }
    const drawing = { id: editor.newId(), tool, style: editor.prefs.get(tool), points: [p] };
    return { type: "draw", drawing };
  }
  function down(event: PointerEvent) {
    if (event.button !== 0 || gesture || props.tool === "none") return;
    event.preventDefault();
    editor.finishText();
    const canvas = event.currentTarget as HTMLCanvasElement;
    const p = point(event, canvas);
    leave();
    const action = start(event, p);
    if (!action) return;
    if (action.type === "draw") track(event, p);
    canvas.setPointerCapture(event.pointerId);
    gesture = { id: event.pointerId, canvas, start: p, end: p, base: scene.value, action, shift: event.shiftKey };
    invalidate();
  }
  function leave() {
    hide();
    if (!gesture) cursor.value = undefined;
  }
  function hover(event: PointerEvent) {
    if (gesture) return;
    const p = point(event, event.currentTarget as HTMLCanvasElement);
    const { handle, item } = target(p);
    cursor.value = handle?.cursor ?? (item && props.tool !== "number" ? "move" : undefined);
    if (cursor.value) hide();
    else track(event, p);
  }
  function move(event: PointerEvent) {
    if (!gesture) return hover(event);
    if (event.pointerId !== gesture.id) return;
    const { action, canvas } = gesture;
    gesture.end = point(event, canvas);
    gesture.shift = event.shiftKey;
    if (action.type === "draw" && inkTool(action.drawing.tool, action.drawing.style)) {
      const points = action.drawing.points;
      const add = (p: Point) => {
        if (distance(points[points.length - 1], p) * controlScale.value >= 0.65) points.push(p);
      };
      for (const sample of event.getCoalescedEvents?.() ?? []) add(point(sample, canvas));
      add(gesture.end);
    }
    if (action.type === "draw") {
      const { points } = action.drawing;
      track(event, gesture.end, gesture.shift ? gesture.start : points[points.length - 2]);
    }
    invalidate();
  }

  // Compute at display cadence, even when a pen emits hundreds of samples/sec.
  function preview(): Preview {
    if (!gesture) return { scene: scene.value };
    const { action, start, end, base, shift } = gesture;
    const moved = distance(start, end) * controlScale.value >= 2;
    if (action.type === "draw") {
      const m = drawMark(action.drawing, end, shift, 2 / controlScale.value);
      const select = !inkTool(action.drawing.tool, action.drawing.style);
      return { scene: m ? append(base, [m], select) : { ...base, selected: [] }, drawing: true };
    }
    if (action.type === "transform") {
      if (moved) return { scene: transform(action.transform, end, shift) };
      if (action.toggle) return { scene: { ...base, selected: base.selected.filter((id) => id !== action.toggle) } };
      return { scene: base };
    }
    const marquee = moved ? rectBetween(start, end) : undefined;
    const ids = new Set(action.additive ? base.selected : []);
    if (marquee) for (const m of base.items) if (intersectsMark(m, marquee)) ids.add(m.id);
    return { scene: { ...base, selected: [...ids] }, marquee };
  }
  function cancel(event?: PointerEvent) {
    if (event && gesture?.id !== event.pointerId) return;
    hide();
    if (!gesture) return;
    const { canvas, id } = gesture;
    gesture = undefined;
    if (canvas.hasPointerCapture(id)) canvas.releasePointerCapture(id);
    cursor.value = undefined;
    invalidate();
  }
  function commit() {
    if (!gesture) return;
    const next = preview();
    cancel();
    history.commit(next.scene);
  }
  function up(event: PointerEvent) {
    if (gesture?.id !== event.pointerId) return;
    move(event);
    commit();
    hover(event);
  }
  function doubleClick(event: MouseEvent) {
    if (!["select", "text", "bubble"].includes(props.tool)) return;
    const item = pick(scene.value.items, point(event, event.currentTarget as HTMLCanvasElement), 2 / controlScale.value);
    if (item && "text" in item) editor.beginText(item, true);
  }
  watch(scene, () => cancel(), { flush: "sync" });
  watch(() => [props.scale, props.bounds.x, props.bounds.y, props.bounds.width, props.bounds.height, props.tool], () => {
    cancel();
    cursor.value = undefined;
  });
  return {
    down, hover, move, up, leave, cancel, commit, doubleClick, preview, controlScale, brush,
    cursor: computed(() => brush.value ? "none" : cursor.value ?? defaultCursor.value),
  };
}
