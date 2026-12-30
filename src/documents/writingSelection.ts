import type { ResolvedPos } from "@tiptap/pm/model";
import { PluginKey, TextSelection } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";
import { ref } from "vue";

interface BubbleContext {
  view: EditorView;
  element?: HTMLElement;
}

// ProseMirror handles in-bounds movement. Outside the editor posAtCoords can
// return null, so hit-test the same visual line just inside the text gutter.
function textDrag(
  view: EditorView,
  writing: HTMLElement,
  down: PointerEvent,
  anchor: ResolvedPos,
  inset: number,
) {
  let clamped = false;
  let lastScroll = 0;
  return (point: PointerEvent, now: number, released: boolean) => {
    if (view.isDestroyed || anchor.doc !== view.state.doc || !view.hasFocus()) return false;
    const { clientX: x, clientY: y } = point;
    if (!clamped && Math.hypot(x - down.clientX, y - down.clientY) < 3) return false;
    const bounds = writing.getBoundingClientRect();
    const left = Math.max(bounds.left + inset + 0.5, Math.min(x, bounds.right - inset - 0.5));
    const top = Math.max(bounds.top + 1, Math.min(y, bounds.bottom - 1));
    const outside = x !== left || y !== top;
    if (!outside && !clamped && !released) return false;
    clamped = outside;

    // Only scroll while held past a vertical edge. Bound speed and elapsed
    // time so a distant pointer or a slow frame cannot skip a page.
    const dy = y - Math.max(bounds.top, Math.min(bounds.bottom, y));
    const previous = writing.scrollTop;
    if (dy && !released) {
      const elapsed = lastScroll ? Math.min(32, now - lastScroll) : 16;
      const speed = Math.min(1, (Math.abs(dy) + 5) / 80);
      writing.scrollTop += Math.sign(dy) * Math.max(1, speed * elapsed);
    }
    lastScroll = dy ? now : 0;

    const hit = view.posAtCoords({ left, top });
    if (hit) {
      const range = TextSelection.between(anchor, anchor.doc.resolve(hit.pos));
      if (!range.eq(view.state.selection))
        view.dispatch(view.state.tr.setSelection(range).setMeta("pointer", true));
    }
    return writing.scrollTop !== previous;
  };
}

export function createWritingSelection(viewport: () => HTMLElement | undefined) {
  const pluginKey = new PluginKey("noteBubble");
  const selecting = ref(false);
  let cancel: (() => void) | undefined;

  function shouldShow({ view, element }: BubbleContext) {
    if (selecting.value || !view.editable || view.composing || view.dragging) return false;
    if (!view.hasFocus() && !element?.contains(view.dom.ownerDocument.activeElement)) return false;
    const { doc, selection } = view.state;
    if (selection.empty) return false;
    return !(selection instanceof TextSelection) || doc.textBetween(selection.from, selection.to).length > 0;
  }

  function hide(view: EditorView) {
    if (!view.state.selection.empty) view.dispatch(view.state.tr.setMeta(pluginKey, "hide"));
  }

  function show(view: EditorView) {
    if (view.isDestroyed || !shouldShow({ view })) return;
    // BubbleMenu's `show` attaches the element; position it after attachment.
    view.dispatch(view.state.tr.setMeta(pluginKey, "show"));
    view.dispatch(view.state.tr.setMeta(pluginKey, "updatePosition"));
  }

  function pointerdown(view: EditorView, down: PointerEvent) {
    const writing = viewport();
    const { dom } = view;
    const win = dom.ownerDocument.defaultView;
    if (!writing || !win || !view.editable || !down.isPrimary || down.button !== 0) return false;
    const target = down.target as Element;
    if (target.closest("input, button, label, [contenteditable='false'], .resize-cursor")) return false;

    cancel?.();
    selecting.value = true;
    hide(view);
    const controller = new AbortController();
    const { signal } = controller;
    const id = down.pointerId;
    let extend: ReturnType<typeof textDrag> | undefined;
    let point = down, frame = 0, released = false;

    const stop = () => {
      controller.abort();
      win.cancelAnimationFrame(frame);
      if (dom.hasPointerCapture(id)) dom.releasePointerCapture(id);
      selecting.value = false;
      cancel = undefined;
    };
    cancel = stop;

    // Read the actual anchor *after* ProseMirror's mousedown, including Shift.
    // It leaves the default action intact for selected text and draggable nodes.
    dom.addEventListener("mousedown", (event) => {
      if (released || down.pointerType !== "mouse" || !event.defaultPrevented || event.detail !== 1) return;
      // Table editing owns drags across cells; pointer capture would turn them into text ranges.
      if (target.closest(".tableWrapper")) return;
      const { selection } = view.state;
      if (!(selection instanceof TextSelection) || (!selection.empty && !event.shiftKey)) return;
      const inset = parseFloat(win.getComputedStyle(dom).paddingLeft);
      extend = textDrag(view, writing, down, selection.$anchor, inset);
      dom.setPointerCapture(id);
    }, { once: true, signal });

    const update = (now: number) => {
      const scrolling = extend?.(point, now, released);
      frame = scrolling ? win.requestAnimationFrame(update) : 0;
      if (released) {
        stop();
        show(view);
      }
    };
    win.addEventListener("pointermove", (event) => {
      if (event.pointerId !== id || released) return;
      if (!(event.buttons & 1)) return stop();
      point = event;
      if (extend && !frame) frame = win.requestAnimationFrame(update);
    }, { signal });
    win.addEventListener("pointerup", (event) => {
      if (event.pointerId !== id) return;
      // Wait for ProseMirror's mouseup, then use the release coordinates even
      // when a fast drag delivered no intermediate move at the final position.
      released = true;
      point = event;
      if (!frame) frame = win.requestAnimationFrame(update);
    }, { signal });
    win.addEventListener("pointercancel", (e) => { if (e.pointerId === id) stop(); }, { signal });
    dom.addEventListener("lostpointercapture", (e) => {
      if (e.pointerId === id && !released) stop();
    }, { signal });
    dom.addEventListener("dragstart", stop, { signal });
    win.addEventListener("blur", stop, { signal });
    return false;
  }

  return {
    pluginKey, selecting, shouldShow, hide,
    handleDOMEvents: { pointerdown },
    handleScrollToSelection: () => selecting.value,
    cancel: () => cancel?.(),
  };
}
