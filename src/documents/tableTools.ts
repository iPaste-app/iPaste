import { computed, ref, type Ref } from "vue";
import { isNodeEmpty, type Command, type Editor } from "@tiptap/core";
import { closeHistory } from "@tiptap/pm/history";
import { NodeSelection, TextSelection, type EditorState } from "@tiptap/pm/state";
import { CellSelection, cellAround, isInTable, rowIsHeader, selectedRect } from "@tiptap/pm/tables";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";
import {
  ArrowUpFromLine, ArrowDownFromLine, ArrowLeftFromLine, ArrowRightFromLine,
  Columns2, PanelTop, Rows2, Table2, Trash2,
} from "lucide-vue-next";
import type { NoteAction } from "./NoteActionMenu.vue";
import { d } from "./labels";

export type TableSize = { rows: number; cols: number; withHeaderRow: boolean };

// Keep the target visible when the menu takes focus away from the caret.
export function activeTableCell({ doc, selection }: EditorState) {
  if (!(selection instanceof TextSelection)) return null;
  const cell = cellAround(selection.$head);
  if (!cell?.nodeAfter) return null;
  return DecorationSet.create(doc, [
    Decoration.node(cell.pos, cell.pos + cell.nodeAfter.nodeSize, { class: "note-active-cell" }),
  ]);
}

// TableKit turns a table node selection into a full cell selection and handles
// the next Delete/Backspace. Holding the first key must not confirm deletion.
export function handleTableDelete(view: EditorView, event: KeyboardEvent) {
  if (event.key !== "Backspace" && event.key !== "Delete") return false;
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return false;
  const { doc, selection } = view.state;
  if (selection instanceof CellSelection) return event.repeat && selection.isRowSelection() && selection.isColSelection();
  if (!(selection instanceof TextSelection) || !selection.$cursor) return false;
  const cursor = selection.$cursor;
  const back = event.key === "Backspace";
  if (cursor.parent.type.name !== "paragraph") return false;
  if (cursor.parentOffset !== (back ? 0 : cursor.parent.content.size)) return false;

  const edge = doc.resolve(back ? cursor.before() : cursor.after());
  const adjacent = back ? edge.nodeBefore : edge.nodeAfter;
  let pos: number;
  if (adjacent?.type.name === "table") {
    pos = back ? edge.pos - adjacent.nodeSize : edge.pos;
  } else {
    // An empty grid may be the only block. Don't hijack editing within a cell.
    if (cursor.parent.content.size) return false;
    const cell = cellAround(cursor);
    if (!cell || cell.nodeAfter?.childCount !== 1 || cell.nodeAfter.firstChild !== cursor.parent) return false;
    if (!isNodeEmpty(cell.node(-1))) return false;
    pos = cell.before(-1);
  }
  view.dispatch(closeHistory(view.state.tr).setSelection(NodeSelection.create(doc, pos)).scrollIntoView());
  return true;
}

const deleteWholeTable: Command = ({ commands, tr }) => {
  // Deleting a just-inserted table should still be undoable in one step.
  closeHistory(tr);
  return commands.deleteTable();
};

// The generic header toggle preserves a presumed header column, which leaves
// the top-left cell behind when the entire table is a single header row.
const toggleFirstRow: Command = ({ state, tr }) => {
  if (!isInTable(state)) return false;
  const { map, table, tableStart } = selectedRect(state);
  const type = rowIsHeader(map, table, 0) ? state.schema.nodes.tableCell : state.schema.nodes.tableHeader;
  table.firstChild?.forEach((cell, offset) => {
    tr.setNodeMarkup(tableStart + 1 + offset, type, cell.attrs);
  });
  return true;
};

export function useTableTools(editor: Ref<Editor | undefined>, state: Readonly<Ref<EditorState | undefined>>) {
  const tableOpen = ref(false);
  const inTable = computed(() => !!state.value && isInTable(state.value));
  const tableAction = computed<NoteAction>(() => ({
    label: d(inTable.value ? "tableOptions" : "insertTable"),
    icon: Table2,
    disabled: !inTable.value && !state.value?.selection.empty,
    run: () => { tableOpen.value = true; },
  }));

  function insertTable(size: TableSize) {
    tableOpen.value = false;
    const ed = editor.value;
    if (!ed || !ed.state.selection.empty || isInTable(ed.state)) return;
    ed.chain().focus().insertTable(size).run();
  }

  const focus = () => editor.value?.chain().focus();
  const tableActions = computed<NoteAction[]>(() => {
    if (!tableOpen.value || !inTable.value || !state.value) return [];
    const { top, bottom, left, right, map, table } = selectedRect(state.value);
    return [
      { label: d("rowAbove"), icon: ArrowUpFromLine, run: () => focus()?.addRowBefore().run() },
      { label: d("rowBelow"), icon: ArrowDownFromLine, run: () => focus()?.addRowAfter().run() },
      { label: d("columnLeft"), icon: ArrowLeftFromLine, run: () => focus()?.addColumnBefore().run() },
      { label: d("columnRight"), icon: ArrowRightFromLine, run: () => focus()?.addColumnAfter().run() },
      {
        label: d(rowIsHeader(map, table, 0) ? "removeHeader" : "addHeader"),
        icon: PanelTop, divider: true, run: () => focus()?.command(toggleFirstRow).run(),
      },
      {
        label: d("deleteRow"), icon: Rows2, divider: true,
        disabled: bottom - top === map.height, run: () => focus()?.deleteRow().run(),
      },
      {
        label: d("deleteColumn"), icon: Columns2,
        disabled: right - left === map.width, run: () => focus()?.deleteColumn().run(),
      },
      { label: d("deleteTable"), icon: Trash2, danger: true, run: () => focus()?.command(deleteWholeTable).run() },
    ];
  });

  return { tableOpen, inTable, tableAction, tableActions, insertTable };
}
