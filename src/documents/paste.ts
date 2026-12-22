import { Fragment, Slice, type Schema } from "@tiptap/pm/model";
import { handlePaste as pasteIntoTable } from "@tiptap/pm/tables";
import type { EditorView } from "@tiptap/pm/view";
import { markdownSlice } from "./markdown.ts";

// Clipboard history can retain just the tab-separated text of a spreadsheet range.
function spreadsheetSlice(schema: Schema, text: string) {
  if (!text.includes("\t")) return;
  const rows = text.replace(/\r?\n$/, "").split(/\r?\n/).map((line) => line.split("\t"));
  const width = rows[0].length;
  if (rows.length < 2 || width < 2 || rows.some((row) => row.length !== width)) return;
  if (rows.every((row) => !row[0].trim())) return;

  const { table, tableRow, tableCell, paragraph } = schema.nodes;
  const content = rows.map((row) => {
    const cells = row.map((value) => {
      const line = paragraph.create(null, value ? schema.text(value) : null);
      return tableCell.create(null, line);
    });
    return tableRow.create(null, cells);
  });
  return new Slice(Fragment.from(table.create(null, content)), 0, 0);
}

export function createNotePasteHandler(insertImages: (files: File[]) => void) {
  return (view: EditorView, event: ClipboardEvent) => {
    const data = event.clipboardData;
    if (!data) return false;
    const html = data.getData("text/html");
    // Spreadsheets often supply a bitmap alongside the editable HTML table.
    if (/<table\b|data-pm-slice=/i.test(html)) return false;

    const { schema, selection } = view.state;
    if (!selection.$from.parent.type.spec.code && !/<code\b/i.test(html)) {
      const markdown = data.getData("text/markdown");
      const text = markdown || data.getData("text/plain");
      const slice = markdownSlice(schema, text, html, !!markdown)
        ?? (html ? undefined : spreadsheetSlice(schema, text));
      if (slice?.size) {
        if (pasteIntoTable(view, event, slice)) return true;
        view.dispatch(view.state.tr.replaceSelection(slice).setMeta("paste", true).scrollIntoView());
        return true;
      }
    }

    const files = Array.from(data.files).filter((file) => file.type.startsWith("image/"));
    if (!files.length) return false;
    insertImages(files);
    return true;
  };
}
