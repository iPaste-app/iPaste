import { computed, shallowReactive, shallowRef } from "vue";
import type { AnnotationChange, Mark, Order, Scene } from "./types.ts";

const empty = (): Scene => ({ items: [], selected: [] });

export function selection(scene: Scene): Mark[] {
  const ids = new Set(scene.selected);
  return scene.items.filter((item) => ids.has(item.id));
}

/** Snapshot arrays share unchanged objects, including ink paths.
 * A drag or a text editing session owns just one pending snapshot. */
export function createHistory(limit = 80) {
  const scene = shallowRef(empty());
  const pending = shallowRef<Scene>();
  const past = shallowReactive<Scene[]>([]);
  const future = shallowReactive<Scene[]>([]);
  const change = computed<AnnotationChange>(() => ({
    undo: !!past.length || !!pending.value,
    redo: !!future.length && !pending.value,
    hasSelection: !!scene.value.selected.length,
  }));

  function preview(next: Scene) {
    pending.value ??= scene.value;
    scene.value = next;
  }
  function cancel() {
    if (pending.value) scene.value = pending.value;
    pending.value = undefined;
  }
  function commit(next: Scene = scene.value) {
    const before = pending.value ?? scene.value;
    pending.value = undefined;
    if (before.items !== next.items) {
      past.push(before);
      if (past.length > limit) past.shift();
      future.length = 0;
    }
    scene.value = next;
  }
  function select(selected: readonly number[]) {
    scene.value = { ...scene.value, selected };
  }
  function step(from: Scene[], to: Scene[]) {
    cancel();
    const snapshot = from.pop();
    if (!snapshot) return;
    to.push(scene.value);
    scene.value = snapshot;
  }
  function reset() {
    past.length = future.length = 0;
    pending.value = undefined;
    scene.value = empty();
  }
  return { scene, change, preview, commit, cancel, select, reset, undo: () => step(past, future), redo: () => step(future, past) };
}

export function reorder(scene: Scene, direction: Order): readonly Mark[] {
  const ids = new Set(scene.selected);
  const items = [...scene.items];
  const up = direction === "front" || direction === "up";
  const delta = up ? 1 : -1;
  let changed = false;
  for (let i = up ? items.length - 1 : 0; i >= 0 && i < items.length; i -= delta) {
    if (!ids.has(items[i].id)) continue;
    let at = i;
    while (items[at + delta]) {
      const neighbor = items[at + delta];
      if (ids.has(neighbor.id)) break;
      [items[at], items[at + delta]] = [neighbor, items[at]];
      changed = true;
      at += delta;
      if (direction === "up" || direction === "down") break;
    }
  }
  return changed ? items : scene.items;
}

export function append(scene: Scene, added: readonly Mark[], select = true): Scene {
  return {
    items: [...scene.items, ...added],
    selected: select ? added.map((m) => m.id) : [],
  };
}
