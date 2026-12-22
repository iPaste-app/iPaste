import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { clamp, project, type Point, type Rect, type Transform } from "../geometry";

const margin = 18;

export function useOcrViewport(image: () => HTMLCanvasElement) {
  const canvas = ref<HTMLCanvasElement>();
  const view = shallowRef<Transform>({ x: 0, y: 0, scale: 1 });
  const viewport = shallowRef({ width: 0, height: 0, density: 1 });
  const actual = computed(() => 1 / viewport.value.density);
  const fit = computed(() => Math.min(
    Math.max(1, viewport.value.width - margin * 2) / image().width,
    Math.max(1, viewport.value.height - margin * 2) / image().height,
    actual.value * 3,
  ));
  const min = computed(() => Math.min(fit.value, actual.value * .1));
  const max = computed(() => actual.value * 8);
  const percent = computed(() => Math.round(view.value.scale / actual.value * 100) || "<1");
  let observer: ResizeObserver | undefined;
  let frame = 0;

  function place(x: number, y: number, scale: number) {
    const { width, height, density } = viewport.value;
    function position(value: number, space: number) {
      const offset = space >= 0 ? space / 2 : clamp(value, space - margin, margin);
      return Math.round(offset * density) / density;
    }
    const left = position(x, width - image().width * scale);
    const top = position(y, height - image().height * scale);
    if (view.value.x === left && view.value.y === top && view.value.scale === scale) return false;
    view.value = { x: left, y: top, scale };
    return true;
  }

  function pan(dx: number, dy: number) {
    const { x, y, scale } = view.value;
    return place(x + dx, y + dy, scale);
  }

  function zoom(value: number, pivot?: Point) {
    const { width, height } = viewport.value;
    const { x, y, scale } = view.value;
    const center = pivot ?? { x: width / 2, y: height / 2 };
    const next = clamp(value, min.value, max.value);
    place(center.x + (x - center.x) * next / scale, center.y + (y - center.y) * next / scale, next);
  }

  function reveal(box: Rect) {
    const rect = project(box, view.value);
    function shift(start: number, length: number, room: number) {
      if (start >= margin && start + length <= room - margin) return 0;
      return (room - length) / 2 - start;
    }
    pan(shift(rect.x, rect.width, viewport.value.width), shift(rect.y, rect.height, viewport.value.height));
  }

  // The preview is only a viewport-sized backing store. Draw from the export
  // canvas at its native resolution, never from a previously scaled preview.
  function paint() {
    frame = 0;
    const el = canvas.value;
    const ctx = el?.getContext("2d");
    if (!el || !ctx) return;
    const { width, height, density } = viewport.value;
    const { x, y, scale } = view.value;
    const source = image();
    const left = Math.max(0, -x / scale), top = Math.max(0, -y / scale);
    const w = Math.min(source.width, (width - x) / scale) - left;
    const h = Math.min(source.height, (height - y) / scale) - top;
    ctx.setTransform(el.width / width, 0, 0, el.height / height, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.imageSmoothingEnabled = scale * density < 2;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(source, left, top, w, h, Math.max(0, x), Math.max(0, y), w * scale, h * scale);
  }

  function initialView() {
    // Start a long scrolling capture at the top rather than shrinking it to
    // an unreadable strip. The fit button still shows the entire image.
    const { width, height } = viewport.value;
    const source = image();
    const long = source.height > 3 * source.width && source.width * fit.value < width / 3;
    const wide = source.width > 5 * source.height && source.height * fit.value < height / 3;
    const scale = long ? (width - margin * 2) / source.width : (height - margin * 2) / source.height;
    place(margin, margin, long || wide ? Math.max(fit.value, Math.min(actual.value, scale)) : fit.value);
  }

  function measure() {
    const el = canvas.value;
    if (!el || !el.clientWidth || !el.clientHeight) return;
    const width = el.clientWidth, height = el.clientHeight;
    // The HUD itself can be scaled on a second monitor.
    const rect = el.getBoundingClientRect();
    const density = (window.devicePixelRatio || 1) * rect.width / width || 1;
    const old = viewport.value;
    if (old.width === width && old.height === height && old.density === density) return;
    const fitted = view.value.scale === fit.value;
    viewport.value = { width, height, density };
    el.width = Math.round(width * density);
    el.height = Math.round(rect.height * (window.devicePixelRatio || 1));
    if (!old.width || fitted) initialView();
    else zoom(view.value.scale * old.density / density);
  }

  function point(event: MouseEvent): Point {
    const bounds = canvas.value!.getBoundingClientRect();
    return {
      x: (event.clientX - bounds.left) * viewport.value.width / bounds.width,
      y: (event.clientY - bounds.top) * viewport.value.height / bounds.height,
    };
  }

  function wheel(event: WheelEvent) {
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? viewport.value.height : 1;
    const dx = event.deltaX * unit, dy = event.deltaY * unit;
    if (dx || event.shiftKey) pan(-dx || -dy, dx ? -dy : 0);
    else zoom(view.value.scale * Math.exp(-clamp(dy, -200, 200) / 500), point(event));
  }

  function key(event: KeyboardEvent) {
    if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    switch (event.key) {
      case "ArrowLeft": pan(40, 0); break;
      case "ArrowRight": pan(-40, 0); break;
      case "ArrowUp": pan(0, 40); break;
      case "ArrowDown": pan(0, -40); break;
      default: return;
    }
    event.preventDefault();
  }

  watch(image, initialView);
  watch([image, viewport, view], () => { if (!frame) frame = requestAnimationFrame(paint); });
  onMounted(() => {
    measure();
    observer = new ResizeObserver(measure);
    observer.observe(canvas.value!);
    window.addEventListener("resize", measure);
  });
  onBeforeUnmount(() => {
    observer?.disconnect();
    window.removeEventListener("resize", measure);
    cancelAnimationFrame(frame);
  });
  return { canvas, view, viewport, percent, min, max, actual, fit, zoom, pan, reveal, point, wheel, key };
}
