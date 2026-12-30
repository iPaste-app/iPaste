import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import test from "node:test";
import { compileScript, parse } from "@vue/compiler-sfc";
import { build } from "esbuild";
import { createRenderer, nextTick, ref, shallowRef, triggerRef } from "vue";

// Use the same ProseMirror module instance for the command chains and selections.
const require = createRequire(import.meta.url);
const { Editor } = require("@tiptap/core");
const { undo } = require("@tiptap/pm/history");
const { CellSelection, selectedRect } = require("@tiptap/pm/tables");
const filename = "src/documents/NoteTablePicker.vue";
const { descriptor } = parse(await readFile(filename, "utf8"), { filename });
const script = compileScript(descriptor, { id: filename, inlineTemplate: true });
const bundle = await build({
  stdin: { resolveDir: "src/documents", loader: "ts", contents: `${script.content}
    export { useEditorTools } from './editorTools';
    export { activeTableCell, handleTableDelete } from './tableTools';
    export { extensions, isNoteBodyEmpty } from './schema';` },
  platform: "node", format: "cjs", bundle: true, packages: "external", write: false,
});
const mod = { exports: {} };
const desktop = { os: "windows" };
new Function("module", "require", "localStorage", "document", "window", bundle.outputFiles[0].text)(
  mod, require, { getItem: () => "zh-CN" }, { documentElement: {} }, { __IPASTE_DESKTOP__: desktop },
);
const { default: Picker, extensions, isNoteBodyEmpty, activeTableCell, handleTableDelete, useEditorTools } = mod.exports;

function fixture(text = "") {
  const paragraph = { type: "paragraph", content: text ? [{ type: "text", text }] : [] };
  const ed = new Editor({ element: null, extensions, content: { type: "doc", content: [paragraph] } });
  ed.view.updateState(ed.state.reconfigure({ plugins: ed.extensionManager.plugins }));
  const editor = shallowRef(ed);
  ed.on("transaction", () => triggerRef(editor));
  const ui = useEditorTools(editor, ref(false));
  function action(label) {
    ui.tableAction.value.run();
    const command = ui.tableActions.value.find(a => a.label === label);
    assert.ok(command, `missing table action: ${label}`);
    return command;
  }
  return { ed, ui, action };
}

test("toolbar and menu hints match the editor bindings on Windows and macOS", t => {
  const { ed, ui } = fixture();
  desktop.os = "macos";
  t.after(() => { desktop.os = "windows"; });
  const mac = useEditorTools(shallowRef(ed), ref(false));
  const prefixes = {
    Mod: ["Ctrl+", "⌘"],
    "Mod-Shift": ["Ctrl+Shift+", "⇧⌘"],
    "Mod-Alt": ["Ctrl+Alt+", "⌥⌘"],
  };
  for (const { key, mark, icon } of ui.tools) {
    const extension = ed.extensionManager.extensions.find(e => e.name === mark);
    const keys = Object.keys(extension.config.addKeyboardShortcuts());
    const parts = keys.find(k => k.startsWith("Mod-")).split("-");
    const letter = parts.pop().toUpperCase();
    const [winPrefix, macPrefix] = prefixes[parts.join("-")];
    for (const [tools, prefix] of [[ui, winPrefix], [mac, macPrefix]]) {
      const action = tools.formats.value.find(a => a.icon === icon);
      assert.equal(tools.toolTitle(key), `${action.label} (${prefix}${letter})`);
      assert.equal(action.title, tools.toolTitle(key));
    }
  }
  for (const [level, action] of ui.headingActions.value.entries()) {
    assert.equal(action.title, `${action.label} (Ctrl+Alt+${level})`);
    assert.equal(ui.formats.value.find(a => a.label === action.label).title, action.title);
    assert.equal(mac.headingActions.value[level].title, `${action.label} (⌥⌘${level})`);
  }
  assert.equal(ui.toolTitle("close"), "隐藏 (Ctrl+W)");
  assert.equal(mac.toolTitle("close"), "隐藏 (⌘W)");
});

test("the grid previews the chosen rectangle and inserts the keyboard selection from the slash menu", async t => {
  const { ed, ui } = fixture();
  assert.ok(isNoteBodyEmpty(ed.state.doc));
  ui.formats.value.find(a => a.label === "插入表格").run();
  assert.ok(ui.tableOpen.value);
  const elements = [];
  const renderer = createRenderer({
    createElement(tag) {
      const el = Object.assign(new EventTarget(), { tag, props: {}, focus() { this.focused = true; } });
      elements.push(el);
      return el;
    },
    createText: () => ({}), createComment: () => ({}),
    patchProp(el, name, _, value) { el.props[name] = value; },
    setElementText(el, text) { el.text = text; },
    insert() {}, remove() {}, parentNode() {}, nextSibling() {},
  });
  const app = renderer.createApp(Picker, { onInsert: ui.insertTable });
  app.mount({});
  t.after(() => app.unmount());
  const grid = elements.find(e => e.props.role === "grid");
  const cells = elements.filter(e => e.props.role === "gridcell");
  assert.ok(grid.focused);
  cells.find(e => e.props["aria-label"] === "2 行 × 4 列").props.onPointerenter();
  await nextTick();
  assert.equal(cells.filter(e => e.props["aria-selected"]).length, 8);
  const header = elements.find(e => e.tag === "input");
  assert.equal(header.checked, true);
  header.checked = false;
  header.dispatchEvent(new Event("change"));
  for (const key of ["ArrowDown", "ArrowLeft", "Enter"]) grid.props.onKeydown({ key, preventDefault() {} });
  assert.equal(ui.tableOpen.value, false);
  assert.ok(ui.inTable.value);
  const { table, map, top, left } = selectedRect(ed.state);
  assert.deepEqual([map.height, map.width, top, left], [3, 3, 0, 0]);
  assert.equal(table.firstChild.firstChild.type.name, "tableCell");
  assert.ok(activeTableCell(ed.state).find().length);
  assert.ok(!isNoteBodyEmpty(ed.state.doc));
  assert.ok(undo(ed.state, ed.view.dispatch));
  assert.ok(isNoteBodyEmpty(ed.state.doc));
});

test("table actions use the current cell, preserve widths and protect the last row and column", () => {
  const { ed, ui, action } = fixture("左右");
  ed.commands.setTextSelection(2);
  const size = { rows: 1, cols: 1, withHeaderRow: true };
  ui.insertTable(size);
  assert.equal(ed.state.doc.childCount, 3);
  assert.equal(ui.tableAction.value.label, "表格操作");
  assert.equal(ed.extensionManager.extensions.find(e => e.name === "table").options.resizable, true);
  const original = ed.state.doc;
  ui.insertTable(size);
  assert.equal(ed.state.doc, original);
  assert.ok(action("删除行").disabled && action("删除列").disabled);
  ed.commands.setCellAttribute("colwidth", [120]);
  action("取消表头样式").run();
  assert.equal(selectedRect(ed.state).table.firstChild.firstChild.type.name, "tableCell");
  action("将首行设为表头").run();
  const restored = ed.schema.nodeFromJSON(ed.getJSON()).child(1).firstChild.firstChild;
  assert.equal(restored.type.name, "tableHeader");
  assert.deepEqual(restored.attrs.colwidth, [120]);
  for (const label of ["在下方插入行", "在右侧插入列", "在上方插入行", "在左侧插入列"]) action(label).run();
  const { map, top, left } = selectedRect(ed.state);
  assert.deepEqual([map.height, map.width, top, left], [3, 3, 1, 1]);
  action("删除列").run();
  action("删除行").run();
  assert.equal(selectedRect(ed.state).map.width, 2);
  assert.equal(selectedRect(ed.state).map.height, 2);
  action("删除表格").run();
  assert.equal(ui.inTable.value, false);
  assert.equal(ed.state.doc.textContent, "左右");
  ed.state.doc.check();
});

function pressDelete(ed, key, repeat = false) {
  const event = { key, keyCode: key === "Backspace" ? 8 : 46, repeat };
  return handleTableDelete(ed.view, event) || ed.state.plugins.some(p => p.props.handleKeyDown?.(ed.view, event));
}

test("deleting a newly inserted table from the menu is a separate undo step", () => {
  for (const selectAll of [false, true]) {
    const { ed, ui, action } = fixture();
    ui.insertTable({ rows: 1, cols: 1, withHeaderRow: true });
    if (selectAll) ed.commands.setNodeSelection(0);
    const original = ed.state.doc;
    const remove = action("删除表格");
    assert.ok(!remove.disabled);
    ui.tableOpen.value = false;
    remove.run();
    assert.ok(isNoteBodyEmpty(ed.state.doc));
    assert.ok(ed.state.selection.$head.parent.isTextblock);
    assert.ok(undo(ed.state, ed.view.dispatch));
    assert.ok(original.eq(ed.state.doc));
  }
});

test("deletion beside a table or in a blank grid selects first and ignores key repeats", () => {
  for (const key of ["Backspace", "Delete"]) {
    for (const blank of [false, true]) {
      const { ed, ui } = fixture(blank ? "" : "左右");
      if (!blank) ed.commands.setTextSelection(2);
      ui.insertTable({ rows: 2, cols: 3, withHeaderRow: true });
      if (!blank) {
        ed.view.dispatch(ed.state.tr.insertText("数据"));
        assert.equal(handleTableDelete(ed.view, { key }), false);
        ed.commands.setTextSelection(key === "Backspace" ? ed.state.doc.content.size - 2 : 2);
      }
      const original = ed.state.doc;
      assert.equal(handleTableDelete(ed.view, { key, ctrlKey: true }), false);
      assert.ok(pressDelete(ed, key));
      assert.ok(ed.state.selection instanceof CellSelection);
      assert.equal(ed.state.selection.ranges.length, 6);
      assert.ok(pressDelete(ed, key, true));
      assert.equal(ed.state.doc, original);
      assert.ok(pressDelete(ed, key));
      assert.equal(ed.state.doc.textContent, blank ? "" : "左右");
      assert.ok(ed.getJSON().content.every(node => node.type === "paragraph"));
      assert.ok(undo(ed.state, ed.view.dispatch));
      assert.ok(ed.state.doc.eq(original));
    }
  }
});

test("Delete clears a partial cell selection without removing the table", () => {
  const { ed, ui } = fixture();
  ui.insertTable({ rows: 2, cols: 2, withHeaderRow: false });
  ed.view.dispatch(ed.state.tr.insertText("内容"));
  const { map, tableStart } = selectedRect(ed.state);
  ed.commands.setCellSelection({ anchorCell: tableStart + map.map[0], headCell: tableStart + map.map[1] });
  assert.ok(pressDelete(ed, "Delete"));
  assert.equal(ed.state.doc.textContent, "");
  assert.equal(selectedRect(ed.state).map.map.length, 4);
});

test("toolbar, bubble and slash menu toggle inline code independently of code blocks", () => {
  const { ed, ui } = fixture("左hello右");
  ed.commands.setTextSelection({ from: 2, to: 7 });
  ui.inlineTools.value.find(tool => tool.key === "inlineCode").apply();
  assert.equal(ed.state.doc.firstChild.child(1).text, "hello");
  assert.ok(ui.pressed("code"));
  assert.ok(!ui.pressed("codeBlock"));
  ui.tools.find(tool => tool.key === "inlineCode").apply();
  assert.equal(ed.state.doc.firstChild.childCount, 1);
  ed.commands.setTextSelection(1);
  ui.formats.value.find(a => a.label === "行内代码").run();
  ed.view.dispatch(ed.state.tr.insertText("x"));
  assert.equal(ed.state.doc.firstChild.firstChild.marks[0].type.name, "code");
  ui.tools.find(tool => tool.key === "code").apply();
  assert.ok(ui.pressed("codeBlock") && ui.disabled("code"));
});
