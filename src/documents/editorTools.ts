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
      mark: "bold",
      icon: Bold,
      apply: () => editor()?.chain().focus().toggleBold().run(),
    },
    {
      key: "italic",
      mark: "italic",
      icon: Italic,
      apply: () => editor()?.chain().focus().toggleItalic().run(),
    },
    {
      key: "heading",
      mark: "heading",
      icon: Heading2,
      apply: () => editor()?.chain().focus().toggleHeading({ level: 2 }).run(),
    },
    {
      key: "list",
      mark: "bulletList",
      icon: List,
      apply: () => editor()?.chain().focus().toggleBulletList().run(),
    },
    {
      key: "tasks",
      mark: "taskList",
      icon: ListChecks,
      apply: () => editor()?.chain().focus().toggleTaskList().run(),
    },
    {
      key: "quote",
      mark: "blockquote",
      icon: Quote,
      apply: () => editor()?.chain().focus().toggleBlockquote().run(),
    },
    {
      key: "code",
      mark: "codeBlock",
      icon: Code2,
      apply: () => editor()?.chain().focus().toggleCodeBlock().run(),
    },
  ] as const;
}
