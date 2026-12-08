import type { Selection } from "@tiptap/pm/state";
import type { JSONContent } from "@tiptap/core";
// ProseMirror retains enclosing blocks and marks, but excludes text beyond the range.
export function selectedBody(selection: Selection): JSONContent | undefined {
  return selection.empty
    ? undefined
    : { type: "doc", content: selection.content().content.toJSON() };
}
