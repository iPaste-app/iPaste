import type { Editor } from "@tiptap/core";
import {
  Bold,
  Italic,
  Heading2,
  List,
  ListChecks,
  Code2,
  Quote,
} from "lucide-vue-next";
export function editorTools(editor: () => Editor | undefined) {
  return [
    {
      key: "bold",
      icon: Bold,
      apply: () => editor()?.chain().focus().toggleBold().run(),
    },
    {
      key: "italic",
      icon: Italic,
      apply: () => editor()?.chain().focus().toggleItalic().run(),
    },
    {
      key: "heading",
      icon: Heading2,
      apply: () => editor()?.chain().focus().toggleHeading({ level: 2 }).run(),
    },
    {
      key: "list",
      icon: List,
      apply: () => editor()?.chain().focus().toggleBulletList().run(),
    },
    {
      key: "tasks",
      icon: ListChecks,
      apply: () => editor()?.chain().focus().toggleTaskList().run(),
    },
    {
      key: "quote",
      icon: Quote,
      apply: () => editor()?.chain().focus().toggleBlockquote().run(),
    },
    {
      key: "code",
      icon: Code2,
      apply: () => editor()?.chain().focus().toggleCodeBlock().run(),
    },
  ] as const;
}
