import { computed, onBeforeUnmount, ref, shallowReactive, shallowRef, watch } from "vue";
import { clamp, type Point } from "../../geometry";
import type { Effects } from "../options";
import { PointerMotion, PreviewCamera } from "../previewMotion";

export const home = { x: .52, y: .47 };

export function usePreviewMotion(effects: () => Effects) {
  const scene = ref<HTMLElement>();
  const inside = ref(false);
  const zooming = ref(false);
  const point = shallowRef(home);
  const strokes = shallowReactive<{ id: number; from: Point; to: Point }[]>([]);
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  // When the scene moves, a single simulated system cursor stays attached to
  // the same content as the halo. Otherwise let the OS draw its own cursor.
  const native = computed(() => effects().mouse === "system" && !zooming.value && inside.value);
  const smoothing = computed(() => effects().smooth && effects().mouse !== "system");
  let pointer = new PointerMotion(home);
  let camera: PreviewCamera | undefined;
  let press: Point | undefined;
  let target = home;
  let aspect = 9 / 16;
  let frame = 0;
  let previous = 0;
  let serial = 0;

  // Always measure the stationary viewport, never the transformed scene.
  function locate(event: PointerEvent): Point {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    aspect = box.height / Math.max(1, box.width);
    return {
      x: clamp((event.clientX - box.left) / Math.max(1, box.width), 0, 1),
      y: clamp((event.clientY - box.top) / Math.max(1, box.height), 0, 1),
    };
  }

  function snap(at: Point) {
    target = point.value = at;
    pointer = new PointerMotion(at);
  }
  function stopZoom() {
    camera = undefined;
    press = undefined;
    zooming.value = false;
    scene.value?.style.removeProperty("transform");
    if (!inside.value) snap(home);
  }
  function schedule() {
    if (frame) return;
    previous = performance.now();
    frame = requestAnimationFrame(tick);
  }
  function tick() {
    frame = 0;
    // A pointer event may arrive after this refresh's rAF timestamp. Use
    // the same monotonic clock as schedule() so we don't skip that refresh.
    const time = performance.now();
    const dt = (time - previous) / 1000;
    previous = time;
    const from = point.value;
    if (inside.value && from !== target) {
      if (smoothing.value && !reduced.matches && dt < .12) point.value = pointer.sample(target, aspect, dt);
      else snap(target);
      if (effects().trail && !reduced.matches) {
        strokes.push({ id: ++serial, from, to: point.value });
        if (strokes.length > 128) strokes.shift();
      }
    }
    if (camera && scene.value) {
      const view = camera.sample(dt, inside.value ? target : undefined, press);
      if (view) scene.value.style.transform = `translate3d(${view.x * 100}%,${view.y * 100}%,0) scale(${view.scale})`;
      else if (press) camera = new PreviewCamera(press);
      else stopZoom();
      press = undefined;
    }
    if (camera || (inside.value && point.value !== target)) frame = requestAnimationFrame(tick);
  }
  function move(event: PointerEvent) {
    target = locate(event);
    if (!inside.value) {
      inside.value = true;
      snap(target);
    } else schedule();
  }
  function leave() {
    inside.value = false;
    strokes.length = 0;
    if (!camera) snap(home);
  }
  function focus(event?: PointerEvent) {
    const at = event ? locate(event) : point.value;
    snap(at);
    if (effects().zoom && !reduced.matches) {
      if (camera) press = at;
      else camera = new PreviewCamera(at);
      zooming.value = true;
      schedule();
    }
    return at;
  }
  function reset() {
    cancelAnimationFrame(frame);
    frame = 0;
    stopZoom();
    snap(target);
    strokes.length = 0;
  }

  watch(() => effects().trail, () => { strokes.length = 0; });
  watch(() => effects().zoom, enabled => {
    if (!enabled) stopZoom();
    else if (!inside.value) focus();
  });
  watch(smoothing, () => snap(target));
  reduced.addEventListener("change", reset);
  onBeforeUnmount(() => {
    reduced.removeEventListener("change", reset);
    cancelAnimationFrame(frame);
  });
  return { scene, point, native, inside, strokes, reduced, move, leave, focus };
}
