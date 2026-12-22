import { computed, shallowRef, watch } from "vue";
import { groupFrame } from "./geometry.ts";
import { append, createHistory, reorder, selection } from "./history.ts";
import { layout } from "./labels.ts";
import { fitNewText, numberMark, restyle, textMark, translated } from "./marks.ts";
import { composite } from "./render.ts";
import { sanitize, styleFields, usePreferences } from "./styles.ts";
import type { Inspector, LayerProps, Mark, Order, Point, Style, TextMark } from "./types.ts";

export function useEditor(props: LayerProps, requestSelect: () => void) {
  const history = createHistory();
  const { scene } = history;
  const prefs = usePreferences();
  const selected = computed(() => selection(scene.value));
  const nextNumber = shallowRef<number>();
  let serial = 0;
  const newId = () => ++serial;
  const editingId = shallowRef<number>();
  const editing = computed(() => {
    const id = editingId.value;
    if (id !== undefined) return scene.value.items.find((m): m is TextMark => m.id === id && "text" in m);
  });
  let originalText: TextMark | undefined;

  const sequence = computed(() => {
    let last: Extract<Mark, { kind: "number" }> | undefined;
    for (const m of scene.value.items) {
      if (m.kind === "number" && (!last || m.id > last.id)) last = m;
    }
    return nextNumber.value ?? (last ? last.value + 1 : 1);
  });

  const inspector = computed<Inspector>(() => {
    const list = selected.value;
    const first = list[0];
    const kind = !first ? props.tool : list.every((m) => m.kind === first.kind) ? first.kind : "mixed";
    const tool = props.tool;
    const style = first?.style ?? prefs.get(tool === "none" || tool === "select" ? "rect" : tool);
    const shared = list.map((m) => styleFields(m.kind, m.style));
    const fields = first
      ? shared[0].filter((k) => shared.every((keys) => keys.includes(k)))
      : tool === "none" || tool === "select" ? [] : styleFields(tool, style);
    return {
      kind, style, fields,
      number: first?.kind === "number" ? first.value : sequence.value,
      count: list.length, total: scene.value.items.length,
      canRaise: !!first && reorder(scene.value, "up") !== scene.value.items,
      canLower: !!first && reorder(scene.value, "down") !== scene.value.items,
    };
  });

  function beginText(m: TextMark, existing = false) {
    originalText = existing ? m : undefined;
    editingId.value = m.id;
    history.preview(existing ? { ...scene.value, selected: [m.id] } : append(scene.value, [m]));
  }
  function inputText(text: string) {
    const m = editing.value;
    if (!m) return;
    const next = layout({ ...m, text });
    if (!originalText) fitNewText(next, props.bounds);
    history.preview({ ...scene.value, items: scene.value.items.map((item) => item.id === m.id ? next : item) });
  }
  function finishText() {
    const m = editing.value;
    if (!m) return;
    editingId.value = undefined;
    if (!m.text.trim()) {
      history.cancel();
      if (originalText) history.commit({ items: scene.value.items.filter((item) => item.id !== m.id), selected: [] });
    } else if (m.text === originalText?.text && m.style === originalText.style) {
      history.cancel();
      history.select([m.id]);
    } else {
      history.commit();
    }
    originalText = undefined;
  }
  function setStyle(input: Partial<Style>) {
    const { kind, fields } = inspector.value;
    const patch = sanitize(input, fields);
    const keys = Object.keys(patch) as (keyof Style)[];
    if (!keys.length || kind === "none" || kind === "select") return;
    // Brush / area is a mode for the *next* mosaic, not a destructive conversion.
    if (patch.brush !== undefined) {
      finishText();
      history.select([]);
      prefs.remember("mosaic", { brush: patch.brush });
      prefs.persist();
      return;
    }
    const ids = new Set(scene.value.selected);
    if (!ids.size) {
      if (kind !== "mixed") prefs.remember(kind, patch);
    } else {
      for (const type of new Set(selected.value.map((m) => m.kind))) prefs.remember(type, patch);
      let changed = false;
      const items = scene.value.items.map((m) => {
        if (!ids.has(m.id) || keys.every((k) => patch[k] === m.style[k])) return m;
        changed = true;
        return restyle(m, patch);
      });
      if (changed) {
        // A preset is one undo step, except while composing a single text edit.
        const next = { ...scene.value, items };
        if (editing.value) history.preview(next);
        else history.commit(next);
      }
    }
    prefs.persist();
  }

  function setNumber(n: number) {
    if (!Number.isFinite(n)) return;
    finishText();
    const value = Math.max(1, Math.min(9999, Math.round(n)));
    const m = selected.value[0];
    if (!m) nextNumber.value = value;
    else if (m.kind === "number" && m.value !== value) {
      history.commit({ ...scene.value, items: scene.value.items.map((item) => item.id === m.id ? { ...m, value } : item) });
    }
  }
  function placeNumber(at: Point) {
    const m = numberMark(newId(), sequence.value, prefs.get("number"), at);
    nextNumber.value = undefined;
    history.commit(append(scene.value, [m]));
  }
  function placeText(kind: TextMark["kind"], at: Point) {
    history.select([]);
    beginText(textMark(newId(), kind, prefs.get(kind), at, props.bounds));
  }
  function editText() {
    finishText();
    const m = selected.value[0];
    if (m && "text" in m) beginText(m, true);
  }
  function selectAll() {
    finishText();
    history.select(scene.value.items.map((m) => m.id));
    requestSelect();
  }
  function remove() {
    finishText();
    const ids = new Set(scene.value.selected);
    if (ids.size) history.commit({ items: scene.value.items.filter((m) => !ids.has(m.id)), selected: [] });
  }
  function duplicate() {
    finishText();
    if (!selected.value.length) return;
    const { center } = groupFrame(selected.value);
    const { x, y, width, height } = props.bounds;
    const offset = Math.min(12 / props.scale, width / 4, height / 4);
    const delta = { x: center.x + offset < x + width ? offset : -offset, y: center.y + offset < y + height ? offset : -offset };
    const copies = selected.value.map((m) => translated({ ...m, id: newId() }, delta));
    history.commit(append(scene.value, copies));
  }
  function clear() {
    finishText();
    if (scene.value.items.length) history.commit({ items: [], selected: [] });
  }
  function order(direction: Order) {
    finishText();
    history.commit({ ...scene.value, items: reorder(scene.value, direction) });
  }
  function step(action: "undo" | "redo") {
    finishText();
    history[action]();
    if (props.tool !== "select" && selected.value.some((m) => m.kind !== props.tool)) history.select([]);
  }
  function render() {
    const empty = editing.value && !editing.value.text.trim() ? editing.value.id : undefined;
    const items = empty ? scene.value.items.filter((m) => m.id !== empty) : scene.value.items;
    return composite(props.source, props.bounds, items);
  }

  watch(() => props.source, () => {
    editingId.value = undefined;
    nextNumber.value = undefined;
    originalText = undefined;
    history.reset();
  });
  watch(() => props.tool, (tool) => {
    finishText();
    if (tool !== "select") history.select([]);
  });

  const api = {
    inspector, setStyle, setNumber, order, selectAll, editText,
    undo: () => step("undo"), redo: () => step("redo"), remove, duplicate, clear, render,
  };
  return { api, history, selected, editing, beginText, inputText, finishText, placeText, placeNumber, prefs, newId };
}
