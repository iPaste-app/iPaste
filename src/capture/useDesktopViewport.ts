import { computed, onBeforeUnmount, onMounted, ref, shallowRef, type Ref } from "vue";
import type { FrameInfo } from "./frame";
import { full, offset, project, type Transform } from "./geometry";

// Windows has one WebView with ONE devicePixelRatio even when its HWND spans
// monitors. The native bitmap is already in physical pixels. Dividing by an
// individual monitor DPI here (or fitting to a transient innerWidth) zooms it.
export function desktopTransform(info: FrameInfo | undefined, width: number, dpr: number): Transform {
  const physical = info?.monitorScales !== undefined;
  const scale = physical ? 1 / dpr : info && width ? width / info.bounds.width : 1;
  return { x: 0, y: 0, scale };
}

export function useDesktopViewport(frame: Ref<FrameInfo | undefined>, onResize: (relativeScale: number) => void) {
  const display = ref(0);
  const viewport = shallowRef(full({ width: innerWidth, height: innerHeight }));
  const ratio = ref(devicePixelRatio || 1);
  const desktopView = computed(() => desktopTransform(frame.value, viewport.value.width, ratio.value));
  const monitors = computed(() => {
    const info = frame.value;
    if (!info?.monitors.length) return [viewport.value];
    return info.monitors.map(r => project(offset(r, info.bounds, -1), desktopView.value));
  });
  const monitor = computed(() => monitors.value[display.value] ?? viewport.value);
  const displayRect = computed(() => {
    if (!frame.value) return viewport.value;
    const { bounds, monitors } = frame.value;
    return offset(monitors[display.value] ?? bounds, bounds, -1);
  });

  // Only the floating controls follow the DPI of the display being used. The
  // backdrop, annotation geometry, selection and the export never use this zoom.
  const hud = computed(() => {
    const dpi = frame.value?.monitorScales?.[display.value] || ratio.value;
    const zoom = dpi / ratio.value;
    const basis = { x: 0, y: 0, scale: 1 / zoom };
    return {
      zoom, basis, monitor: project(monitor.value, basis),
      style: {
        width: `${viewport.value.width / zoom}px`, height: `${viewport.value.height / zoom}px`,
        transform: `scale(${zoom})`,
      },
    };
  });

  let media: MediaQueryList | undefined;
  function trackDpi() {
    media?.removeEventListener("change", resize);
    media = window.matchMedia?.(`(resolution: ${ratio.value}dppx)`);
    media?.addEventListener("change", resize);
  }
  function resize() {
    const scale = desktopView.value.scale;
    const old = ratio.value;
    ratio.value = devicePixelRatio || 1;
    viewport.value = full({ width: innerWidth, height: innerHeight });
    if (old !== ratio.value) trackDpi();
    onResize(desktopView.value.scale / scale);
  }
  onMounted(() => {
    trackDpi();
    window.addEventListener("resize", resize);
  });
  onBeforeUnmount(() => {
    media?.removeEventListener("change", resize);
    window.removeEventListener("resize", resize);
  });
  return { display, desktopView, monitors, monitor, displayRect, viewport, ratio, hud, resize };
}
