import assert from "node:assert/strict";
import test from "node:test";
import { getSchema } from "@tiptap/core";
import { history, undo } from "@tiptap/pm/history";
import { EditorState, TextSelection } from "@tiptap/pm/state";
import { extensions } from "../src/documents/schema.ts";
import { noteMarkdown } from "../src/documents/markdown.ts";
import { createNotePasteHandler } from "../src/documents/paste.ts";

const schema = getSchema(extensions);
const table = "| 字段 | 值 |\r\n| :--- | ---: |\r\n| 条件 | `a | b` |";

function editor(doc) {
  const view = {
    state: EditorState.create({ schema, doc, plugins: [history()] }),
    dispatch: (tr) => { view.state = view.state.apply(tr); },
  };
  const images = [];
  const handle = createNotePasteHandler((files) => images.push(...files));
  function paste(text, formats = {}, files = []) {
    const data = { "text/plain": text, ...formats };
    return handle(view, { clipboardData: { getData: (type) => data[type] || "", files } });
  }
  return { view, images, paste };
}

test("Markdown paste keeps surrounding paragraphs, table alignment and code spans across reload and export", () => {
  const { paste, view } = editor();
  assert.ok(paste("查看 `config`\r\n\r\n" + table + "\r\n\r\n结束"));
  const doc = schema.nodeFromJSON(view.state.doc.toJSON());
  doc.check();
  assert.equal(doc.childCount, 3);
  assert.equal(doc.firstChild.lastChild.marks[0].type.name, "code");
  assert.equal(doc.lastChild.textContent, "结束");
  const grid = doc.child(1);
  assert.equal(grid.type.name, "table");
  assert.equal(grid.firstChild.firstChild.type.name, "tableHeader");
  const cell = grid.lastChild.lastChild;
  assert.equal(cell.type.name, "tableCell");
  assert.equal(cell.attrs.align, "right");
  assert.equal(cell.textContent, "a | b");
  assert.equal(cell.firstChild.firstChild.marks[0].type.name, "code");
  const exported = noteMarkdown.serialize(doc.toJSON());
  assert.match(exported, /`config`/);
  const imported = schema.nodeFromJSON(noteMarkdown.parse(exported));
  assert.ok(imported.child(1).eq(grid));
  assert.ok(undo(view.state, view.dispatch));
  assert.equal(view.state.doc.textContent, "");
});

test("inline Markdown replaces just the selection, including text copied in a pre wrapper", () => {
  for (const formats of [{ "text/html": "<pre>`xxxx`</pre>" }, { "text/markdown": "`xxxx`" }]) {
    const { view, paste } = editor(schema.node("doc", null, [
      schema.node("paragraph", null, schema.text("左旧右")),
    ]));
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, 2, 3)));
    assert.ok(paste("`xxxx`", formats));
    assert.equal(view.state.doc.textContent, "左xxxx右");
    assert.equal(view.state.doc.firstChild.child(1).marks[0].type.name, "code");
  }
});

test("HTML table wins over a clipboard bitmap; image-only paste still imports the file", () => {
  const { images, paste } = editor();
  const file = { type: "image/png" };
  const html = "<table><tr><td><code>x</code></td></tr></table>";
  assert.equal(paste("x", { "text/html": html }, [file]), false);
  assert.equal(images.length, 0);
  assert.ok(paste("", {}, [file]));
  assert.deepEqual(images, [file]);
});

test("rectangular tab-separated clipboard text retains empty cells without converting indentation", () => {
  const { paste, view } = editor();
  for (const text of ["a\tb", "a\tb\nc", "\tfoo\n\tbar", "a | b\nnot a table", "a | b\n--|--|--"])
    assert.equal(paste(text), false);
  assert.ok(paste("a\tb\tc\r\n1\t\t3\r\n"));
  const grid = view.state.doc.firstChild;
  assert.equal(grid.type.name, "table");
  assert.equal(grid.childCount, 2);
  assert.equal(grid.lastChild.childCount, 3);
  assert.equal(grid.lastChild.child(1).textContent, "");
  assert.equal(grid.lastChild.child(2).textContent, "3");
});

test("code blocks and native editor copies keep their original clipboard handling", () => {
  const { paste } = editor(schema.node("doc", null, [schema.node("codeBlock")]));
  assert.equal(paste(table), false);
  assert.equal(editor().paste(table, { "text/html": '<p data-pm-slice="1 1 []">x</p>' }), false);
  assert.equal(editor().paste(table, { "text/html": `<pre><code>${table}</code></pre>` }), false);
});

test("Markdown cannot turn remote image URLs into local document assets", () => {
  const { paste, view } = editor();
  const source = "![cover](https://example.org/cover.png)";
  assert.ok(paste(table + "\n\n" + source));
  assert.equal(view.state.doc.lastChild.textContent, source);
  assert.equal(view.state.doc.lastChild.type.name, "paragraph");
});
