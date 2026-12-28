import { invoke } from "@tauri-apps/api/core";
import { computed, ref, shallowRef, watch, type Ref } from "vue";
import type { FrameInfo } from "./frame";
import { clamp, contains, offset, type Point, type Rect } from "./geometry";

function encloses(outer: Rect, inner: Rect) {
  return inner.x >= outer.x && inner.y >= outer.y &&
    inner.x + inner.width <= outer.x + outer.width && inner.y + inner.height <= outer.y + outer.height;
}

// Z-order is resolved BEFORE looking at children. A small browser behind a
// dialog must never steal that dialog's click, even after a late UIA reply.
export function useWindowSnap(
  frame: Ref<FrameInfo | undefined>, pixel: Ref<Point>, display: Ref<Rect>, enabled: Ref<boolean>,
) {
  const groups = computed(() => new Map(frame.value?.windowRegions?.map(group => [group.index, {
    areas: shallowRef(group.areas), probe: group.probe,
  }])));
  const hit = computed(() => {
    const info = frame.value;
    if (!enabled.value || !info) return;
    const at = { x: pixel.value.x + info.bounds.x, y: pixel.value.y + info.bounds.y };
    const index = info.windows.findIndex(r => contains(r, at));
    return { info, at, index, group: groups.value.get(index) };
  });

  // Only a hovered window without usable child HWNDs needs a native probe.
  // Each frame owns its map, so a retake cannot inherit old coordinates.
  watch(() => hit.value?.group, (group, _, onCleanup) => {
    const current = hit.value;
    if (!group?.probe || !current || current.info.frameId == null) return;
    const { info, index } = current;
    const timer = window.setTimeout(() => {
      group.probe = false;
      void invoke<Rect[]>("capture_regions", { frameId: info.frameId, index }).then(areas => {
        if (frame.value === info && areas?.length) group.areas.value = areas;
      }).catch(() => { /* Keep the frozen top-level frame when the provider is unavailable. */ });
    }, 40);
    onCleanup(() => clearTimeout(timer));
  });

  const chain = computed(() => {
    const target = hit.value;
    if (!target || target.index < 0) return [];
    const parent = target.info.windows[target.index];
    const matches = (target.group?.areas.value ?? []).filter(r => contains(r, target.at) && encloses(parent, r))
      .sort((a, b) => a.width * a.height - b.width * b.height);
    const levels: Rect[] = [];
    for (const area of [...matches, parent]) {
      const child = levels[levels.length - 1];
      if (!child || (encloses(area, child) && (area.width > child.width || area.height > child.height))) levels.push(area);
    }
    return levels;
  });
  const level = ref(0);
  // References are stable while moving within the same content pane.
  watch(() => chain.value[0], () => { level.value = 0; }, { flush: "sync" });
  const hover = computed(() => {
    if (!hit.value) return null;
    const area = chain.value[level.value] ?? chain.value[0];
    return area ? offset(area, hit.value.info.bounds, -1) : display.value;
  });
  function step(deltaY: number) {
    if (!deltaY || chain.value.length < 2) return;
    level.value = clamp(level.value - Math.sign(deltaY), 0, chain.value.length - 1);
  }
  return { hover, step };
}
