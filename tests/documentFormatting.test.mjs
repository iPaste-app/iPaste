import assert from "node:assert/strict";
import test from "node:test";
import { Editor } from "@tiptap/core";
import { history, undo } from "@tiptap/pm/history";
import { AllSelection, TextSelection } from "@tiptap/pm/state";
import StarterKit from "@tiptap/starter-kit";
import {
  activeTextStyle,
  NoteStyleShortcuts,
  selectBlocks,
  setTextStyle,
} from "../src/documents/blockFormatting.ts";

const text = (text) => ({ type: "text", text });
const br = { type: "hardBreak" };
const paragraph = (...parts) => ({
  type: "paragraph",
  content: parts.map((part) => typeof part === "string" ? text(part) : part),
});
const heading = (level, ...parts) => ({ ...paragraph(...parts), type: "heading", attrs: { level } });

function note(...content) {
  const ed = new Editor({
    element: null,
    extensions: [StarterKit, NoteStyleShortcuts],
    content: { type: "doc", content },
  });
  ed.view.updateState(ed.state.reconfigure({ plugins: [history()] }));
  return ed;
}

function select(ed, anchor, head = anchor) {
  ed.view.dispatch(ed.state.tr.setSelection(TextSelection.create(ed.state.doc, anchor, head)));
}

function selectedText(ed) {
  const { doc, selection } = ed.state;
  return doc.textBetween(selection.from, selection.to, "\n");
}

test("a range touching either or both neighboring paragraphs only formats selected text", () => {
  for (const [from, to] of [[4, 9], [6, 11], [4, 11]]) {
    for (const backwards of [false, true]) {
      const ed = note(heading(3, "上方行"), paragraph("选中行"), paragraph("下方行"));
      select(ed, backwards ? to : from, backwards ? from : to);
      assert.equal(activeTextStyle(ed.state.selection), 0);
      assert.equal(ed.commands.command(setTextStyle(2)), true);
      assert.deepEqual(structuredClone(ed.getJSON()).content, [heading(3, "上方行"), heading(2, "选中行"), paragraph("下方行")]);
      assert.equal(selectedText(ed), "选中行");
      assert.equal(ed.state.selection.anchor > ed.state.selection.head, backwards);
      assert.equal(activeTextStyle(ed.state.selection), 2);
      ed.commands.command(setTextStyle(0));
      assert.deepEqual(structuredClone(ed.getJSON()).content, [heading(3, "上方行"), paragraph("选中行"), paragraph("下方行")]);
    }
  }
});

test("formatting across real characters on multiple lines still covers all selected blocks", () => {
  const ed = note(heading(1, "abc"), paragraph("def"), paragraph("ghi"));
  select(ed, 8, 3);
  assert.equal(activeTextStyle(ed.state.selection), undefined);
  ed.commands.command(setTextStyle(2));
  assert.deepEqual(structuredClone(ed.getJSON()).content, [heading(2, "abc"), heading(2, "def"), paragraph("ghi")]);
  assert.equal(selectedText(ed), "c\nde");
  ed.view.dispatch(ed.state.tr.setSelection(new AllSelection(ed.state.doc)));
  ed.commands.command(setTextStyle(4));
  assert.equal(activeTextStyle(ed.state.selection), 4);
});

test("a Shift+Enter line keeps its marks, selection direction and one-step undo", () => {
  const bold = { ...text("def"), marks: [{ type: "bold" }] };
  for (const [anchor, head] of [[8, 5], [9, 4], [7, 6]]) {
    const ed = note(paragraph("abc", br, bold, br, "ghi"));
    select(ed, anchor, head);
    const original = ed.state;
    ed.commands.command(setTextStyle(2));
    assert.deepEqual(structuredClone(ed.getJSON()).content, [paragraph("abc"), heading(2, bold), paragraph("ghi")]);
    assert.equal(selectedText(ed), head === 6 ? "e" : "def");
    assert.ok(ed.state.selection.anchor > ed.state.selection.head);
    assert.ok(undo(ed.state, ed.view.dispatch));
    assert.ok(ed.state.doc.eq(original.doc));
    assert.ok(ed.state.selection.eq(original.selection));
  }
});

test("the caret styles just its explicit line; repeated formatting does not unwrap a quote", () => {
  const ed = note({ type: "blockquote", content: [paragraph("abc", br, "def", br, "ghi")] });
  select(ed, 7);
  ed.commands.command(setTextStyle(3));
  assert.deepEqual(structuredClone(ed.getJSON()).content[0].content, [paragraph("abc"), heading(3, "def"), paragraph("ghi")]);
  const styled = ed.state.doc;
  ed.commands.command(setTextStyle(3));
  assert.equal(ed.state.doc, styled);
  ed.commands.command(setTextStyle(3, true));
  assert.deepEqual(structuredClone(ed.getJSON()).content[0].content, [paragraph("abc"), paragraph("def"), paragraph("ghi")]);
});

test("list, quote and code tools can share the same trimmed selection", () => {
  for (const command of ["toggleBulletList", "toggleBlockquote", "toggleCodeBlock"]) {
    const ed = note(paragraph("abc"), paragraph("def"), paragraph("ghi"));
    select(ed, 11, 4);
    ed.chain().command(selectBlocks)[command]().run();
    const nodes = structuredClone(ed.getJSON()).content;
    assert.deepEqual(nodes[0], paragraph("abc"));
    assert.notEqual(nodes[1].type, "paragraph");
    assert.deepEqual(nodes[2], paragraph("ghi"));
  }
});

test("heading shortcuts take precedence over the generic block commands", () => {
  const ed = note(paragraph("abc"), paragraph("def"), paragraph("ghi"));
  const plugins = ed.extensionManager.plugins;
  function shortcut(key) {
    const mac = /Mac/.test(navigator.platform);
    const event = { key, keyCode: key.charCodeAt(0), altKey: true, ctrlKey: !mac, metaKey: mac };
    assert.ok(plugins.some((plugin) => plugin.props.handleKeyDown?.(ed.view, event)));
  }
  select(ed, 9, 4);
  shortcut("2");
  assert.equal(ed.state.doc.child(0).type.name, "paragraph");
  assert.equal(ed.state.doc.child(1).attrs.level, 2);
  shortcut("2");
  assert.equal(activeTextStyle(ed.state.selection), 0);
  shortcut("5");
  shortcut("0");
  assert.equal(activeTextStyle(ed.state.selection), 0);
});
