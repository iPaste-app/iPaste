import { MarkdownManager } from "@tiptap/markdown";
import { Slice, type Schema } from "@tiptap/pm/model";
import { extensions } from "./schema.ts";

export const noteMarkdown = new MarkdownManager({
  extensions,
  markedOptions: { breaks: true },
});

export function markdownSlice(schema: Schema, text: string, html: string, explicit: boolean) {
  // StarterKit handles single backticks in ordinary prose, but not inside a <pre> wrapper.
  const table = text.includes("|") && /^[ \t:|]*-[ \t:|-]*$/m.test(text);
  const code = text.includes("``") || (/<pre\b/i.test(html) && /`[^`\r\n]+`/.test(text));
  if (!explicit && !table && !code) return;

  try {
    const body = noteMarkdown.parse(text);
    // Tiptap unwraps standalone images, but NoteImage preserves their source as text.
    body.content = body.content?.map((node) =>
      node.type === "text" ? { type: "paragraph", content: [node] } : node,
    );
    const doc = schema.nodeFromJSON(body);
    const hasBlock = body.content?.some(({ type }) => type === "table" || type === "codeBlock");
    if (!explicit && !hasBlock && !doc.rangeHasMark(0, doc.content.size, schema.marks.code)) return;
    doc.check();
    return Slice.maxOpen(doc.content, false);
  } catch {
    // Unsupported markup must not block the editor's normal clipboard fallback.
    return;
  }
}
