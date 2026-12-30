import assert from "node:assert/strict";
import test from "node:test";
import { Editor, getSchema } from "@tiptap/core";
import { EditorState, NodeSelection, TextSelection } from "@tiptap/pm/state";
import StarterKit from "@tiptap/starter-kit";
import Image from "@tiptap/extension-image";
import { createWritingSelection } from "../src/documents/writingSelection.ts";
import { insertPendingImages } from "../src/documents/selection.ts";

const schema = getSchema([StarterKit, Image]);
const doc = schema.node("doc", null, [
  schema.node("paragraph", null, schema.text("tab2：预警信息")),
  schema.node("paragraph", null, schema.text("下一段")),
  schema.node("image", { src: "asset" }),
]);

// Exercise real editor state and pointer event order with a deterministic
// viewport/clock. No WebView or native window is needed for these checks.
function fixture() {
  let id = 0, time = 0, capture;
  const frames = new Map();
  const win = Object.assign(new EventTarget(), {
    getComputedStyle: () => ({ paddingLeft: "16px" }),
    requestAnimationFrame(fn) { frames.set(++id, fn); return id; },
    cancelAnimationFrame(id) { frames.delete(id); },
  });
  const dom = Object.assign(new EventTarget(), {
    ownerDocument: { defaultView: win },
    closest: () => null,
    setPointerCapture(id) { capture = id; },
    hasPointerCapture: (id) => capture === id,
    releasePointerCapture() { capture = undefined; },
  });
  const writing = {
    getBoundingClientRect: () => ({ left: 0, right: 350, top: 100, bottom: 245 }),
    scrollTop: 350,
  };
  const menu = createWritingSelection(() => writing);
  const messages = [], hits = [];
  const view = {
    dom, editable: true, hasFocus: () => true,
    state: EditorState.create({ doc }),
    posAtCoords(coords) {
      hits.push(coords);
      if (coords.left < 0 || coords.left > 350) return null;
      return { pos: coords.left < 18 ? 1 : 10 };
    },
    dispatch(tr) {
      if (tr.getMeta(menu.pluginKey)) messages.push(tr.getMeta(menu.pluginKey));
      view.state = view.state.apply(tr);
    },
  };
  function frame() {
    const pending = [...frames.values()];
    frames.clear();
    time += 16;
    for (const fn of pending) fn(time);
  }
  function select(anchor, head = anchor) {
    view.dispatch(view.state.tr.setSelection(TextSelection.create(doc, anchor, head)));
  }
  function fire(type, clientX = 100, clientY = 160, pointerId = 1) {
    const event = Object.assign(new Event(type), { pointerId, clientX, clientY, buttons: 1 });
    (type === "lostpointercapture" || type === "dragstart" ? dom : win).dispatchEvent(event);
  }
  function press(anchor = 10, detail = 1) {
    menu.handleDOMEvents.pointerdown(view, {
      pointerId: 1, pointerType: "mouse", target: dom, isPrimary: true, button: 0, clientX: 105, clientY: 160,
    });
    select(anchor);
    const event = Object.assign(new Event("mousedown", { cancelable: true }), { detail });
    event.preventDefault(); // ProseMirror consumed the mouse press for selection.
    dom.dispatchEvent(event);
  }
  return { view, writing, menu, messages, hits, frame, select, fire, press };
}

test("column resizing and table cell drags do not get captured as text selections", () => {
  const { view, menu, press, fire, frame } = fixture();
  view.dom.closest = selector => selector.includes(".resize-cursor") ? view.dom : null;
  press();
  assert.equal(menu.selecting.value, false);
  assert.equal(view.dom.hasPointerCapture(1), false);
  view.dom.closest = selector => selector.includes(".tableWrapper") ? view.dom : null;
  press();
  assert.equal(view.dom.hasPointerCapture(1), false);
  fire("pointerup");
  frame();
  assert.equal(menu.selecting.value, false);
});

test("dragging rapidly beyond the left gutter includes the first character and waits for release", () => {
  const { view, menu, frame, select, press, fire, messages, writing } = fixture();
  select(2, 6);
  assert.ok(menu.shouldShow({ view }));
  press();
  assert.ok(view.dom.hasPointerCapture(1));
  select(10, 3); // Last in-bounds mousemove missed the first two characters.
  fire("pointermove", -140);
  for (let i = 0; i < 60; i++) frame();
  assert.equal(view.state.selection.head, 1);
  assert.equal(view.state.selection.anchor, 10);
  assert.equal(menu.shouldShow({ view }), false);
  assert.equal(menu.handleScrollToSelection(), true);
  assert.deepEqual(messages, ["hide"]);
  fire("pointerup", -150);
  fire("lostpointercapture");
  frame();
  assert.equal(writing.scrollTop, 350);
  assert.equal(view.dom.hasPointerCapture(1), false);
  assert.equal(menu.handleScrollToSelection(), false);
  assert.deepEqual(messages, ["hide", "show", "updatePosition"]);
});

test("fast release with no intermediate move still reaches either edge", () => {
  for (const [start, x, end] of [[1, 600, 10], [10, -600, 1]]) {
    const { view, press, fire, frame, writing } = fixture();
    press(start);
    fire("pointerup", x);
    frame();
    assert.equal(view.state.selection.head, end);
    assert.equal(writing.scrollTop, 350);
  }
});

test("only vertical overshoot scrolls, at a bounded speed, and scrolling stops on release", () => {
  const { writing, press, frame, fire, hits } = fixture();
  press();
  fire("pointermove", 50, 2000);
  frame();
  assert.ok(writing.scrollTop > 350 && writing.scrollTop <= 366);
  assert.equal(hits.at(-1).top, 244);
  frame();
  const bottom = writing.scrollTop;
  assert.ok(bottom > 366 && bottom <= 382);
  fire("pointermove", 50, 0);
  frame();
  assert.ok(writing.scrollTop < bottom);
  assert.equal(hits.at(-1).top, 101);
  const offset = writing.scrollTop;
  fire("pointerup", 50, 0);
  frame();
  frame();
  assert.equal(writing.scrollTop, offset);
});

test("lost capture, cancelled drags and window blur cannot leave a stuck drag or queued popup", () => {
  for (const type of ["lostpointercapture", "pointercancel", "blur", "dragstart"]) {
    const { menu, messages, press, fire, frame, writing } = fixture();
    press();
    fire("pointermove", -30, 350);
    fire(type);
    fire("pointerup", -30, 350);
    frame();
    assert.equal(menu.selecting.value, false);
    assert.equal(writing.scrollTop, 350);
    assert.deepEqual(messages, []);
  }
});

test("word selection survives pointerup; keyboard selections and image sharing stay available", () => {
  const { menu, view, messages, press, frame, fire, select } = fixture();
  press(1, 2);
  select(1, 5);
  fire("pointerup", 200, 160, 2);
  frame();
  assert.equal(menu.shouldShow({ view }), false);
  fire("pointerup", 200);
  frame();
  assert.equal(view.state.selection.head, 5);
  assert.deepEqual(messages, ["show", "updatePosition"]);
  select(10, 12); // paragraph separator only
  assert.equal(menu.shouldShow({ view }), false);
  select(12, 15);
  assert.ok(menu.shouldShow({ view }));
  view.composing = true;
  assert.equal(menu.shouldShow({ view }), false);
  view.composing = false;
  view.dispatch(view.state.tr.setSelection(NodeSelection.create(doc, doc.content.size - 1)));
  assert.ok(menu.shouldShow({ view }));
});

const incoming = [{ type: "image", attrs: { src: "incoming" } }];
const editor = () => new Editor({ element: null, extensions: [StarterKit, Image], content: doc.toJSON() });

test("an image import follows its original location and never replaces a newer selection", async () => {
  const ed = editor();
  ed.commands.setTextSelection(10);
  const insert = insertPendingImages(ed, Promise.resolve(incoming));
  ed.view.dispatch(ed.state.tr.insertText("start ", 1));
  ed.commands.setTextSelection({ from: 18, to: 21 });
  await insert;
  const { doc, selection } = ed.state;
  assert.equal(doc.child(0).textContent, "start tab2：预警信息");
  assert.equal(doc.child(1).attrs.src, "incoming");
  assert.equal(doc.textBetween(selection.from, selection.to), "下一段");
});

test("an import replaces the intended selection only when its text is still unchanged", async () => {
  for (const edited of [true, false]) {
    const ed = editor();
    ed.commands.setTextSelection({ from: 1, to: 10 });
    const insert = insertPendingImages(ed, Promise.resolve(incoming));
    if (edited) ed.view.dispatch(ed.state.tr.insertText("new ", 3));
    await insert;
    assert.equal(ed.state.doc.firstChild.attrs.src, "incoming");
    assert.equal(ed.state.doc.textContent, edited ? "tanew b2：预警信息下一段" : "下一段");
  }
});

test("a pending drop can target the gap between blocks without selecting a neighbor", async () => {
  const ed = editor();
  ed.commands.setTextSelection({ from: 1, to: 4 });
  await insertPendingImages(ed, Promise.resolve(incoming), 11);
  assert.equal(ed.state.doc.child(1).attrs.src, "incoming");
  assert.equal(ed.state.doc.textContent, doc.textContent);
});
