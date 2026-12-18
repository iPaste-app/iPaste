import { computed, type Ref } from "vue";
import { isActive, type Editor } from "@tiptap/core";
import { NodeSelection, type EditorState } from "@tiptap/pm/state";
import { Bold, Italic, List, ListChecks, Code2, Quote } from "lucide-vue-next";
import type { NoteAction } from "./NoteActionMenu.vue";
import { activeTextStyle, selectBlocks, setTextStyle } from "./blockFormatting";
import { textStyles } from "./headingLevels";
import { d } from "./labels";

export function useEditorTools(editor: Ref<Editor | undefined>, selecting: Ref<boolean>) {
  // Don't scan an expanding range for marks and block types on every move.
  const state = computed<EditorState | undefined>((previous) =>
    selecting.value ? previous : editor.value?.state,
  );
  const nodeSelected = computed(() => state.value?.selection instanceof NodeSelection);
  const pressed = (mark: string) => !!state.value && isActive(state.value, mark);
  const focus = () => editor.value?.chain().focus(undefined, { scrollIntoView: false });
  const blocks = () => focus()?.command(selectBlocks);
  const inline = [
    {
      key: "bold",
      mark: "bold",
      icon: Bold,
      apply: () => focus()?.toggleBold().run(),
    },
    {
      key: "italic",
      mark: "italic",
      icon: Italic,
      apply: () => focus()?.toggleItalic().run(),
    },
  ] as const;
  const tools = [
    ...inline,
    {
      key: "list",
      mark: "bulletList",
      icon: List,
      apply: () => blocks()?.toggleBulletList().run(),
    },
    {
      key: "tasks",
      mark: "taskList",
      icon: ListChecks,
      apply: () => blocks()?.toggleTaskList().run(),
    },
    {
      key: "quote",
      mark: "blockquote",
      icon: Quote,
      apply: () => blocks()?.toggleBlockquote().run(),
    },
    {
      key: "code",
      mark: "codeBlock",
      icon: Code2,
      apply: () => blocks()?.toggleCodeBlock().run(),
    },
  ] as const;
  const inlineTools = computed(() => nodeSelected.value ? [] : inline);
  const headingActions = computed<NoteAction[]>(() => {
    const active = state.value && activeTextStyle(state.value.selection);
    return textStyles.map((level) => ({
      label: level ? "H" + level : d("text"),
      checked: active === level,
      disabled: nodeSelected.value,
      run: () => focus()?.command(setTextStyle(level)).run(),
    }));
  });
  const formats = computed<NoteAction[]>(() => [
    ...tools.map((t) => ({ label: d(t.key), icon: t.icon, run: t.apply })),
    ...headingActions.value.map(({ label, run }) => ({ label, run })),
  ]);
  return { tools, inlineTools, pressed, headingActions, formats };
}
