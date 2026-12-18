import type { Selection } from "@tiptap/pm/state";
import type { Editor, EditorEvents, JSONContent } from "@tiptap/core";

// ProseMirror retains enclosing blocks and marks, but excludes text beyond the range.
export function selectedBody(selection: Selection): JSONContent | undefined {
  return selection.empty
    ? undefined
    : { type: "doc", content: selection.content().content.toJSON() };
}

// File reads and image storage may finish after the user has started another
// selection. Map the original target through edits, not through mouse moves.
export async function insertPendingImages(
  editor: Editor,
  pending: Promise<JSONContent[]>,
  dropPos?: number,
) {
  const { view } = editor;
  const original = view.state.selection;
  let target = original;
  function follow({ transaction, appendedTransactions }: EditorEvents["transaction"]) {
    for (const tr of [transaction, ...appendedTransactions]) {
      if (!tr.docChanged) continue;
      target = target.map(tr.doc, tr.mapping);
      if (dropPos !== undefined) dropPos = tr.mapping.map(dropPos);
    }
  }
  editor.on("transaction", follow);
  try {
    const images = await pending;
    if (!images.length || view.isDestroyed || target.$from.doc !== view.state.doc) return;
    // Never replace text that was edited while the import was in flight.
    const replace = !target.empty && original.content().eq(target.content());
    const range = replace ? { from: target.from, to: target.to } : target.from;
    editor.commands.insertContentAt(dropPos ?? range, images, {
      updateSelection: target.eq(view.state.selection),
    });
  } finally {
    editor.off("transaction", follow);
  }
}
