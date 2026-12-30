import { computed, type Ref } from "vue";
import { isActive, type Editor } from "@tiptap/core";
import { NodeSelection, type EditorState } from "@tiptap/pm/state";
import { Bold, Italic, List, ListChecks, CodeXml, SquareCode, Quote } from "lucide-vue-next";
import type { NoteAction } from "./NoteActionMenu.vue";
import { activeTextStyle, selectBlocks, setTextStyle } from "./blockFormatting";
import { textStyles } from "./headingLevels";
import { d } from "./labels";
import { useTableTools } from "./tableTools";
import { desktopPlatform } from "../lib/platform";

export function useEditorTools(editor: Ref<Editor | undefined>, selecting: Ref<boolean>) {
  // Don't scan an expanding range for marks and block types on every move.
  const state = computed<EditorState | undefined>((previous) =>
    selecting.value ? previous : editor.value?.state,
  );
  const nodeSelected = computed(() => state.value?.selection instanceof NodeSelection);
  const table = useTableTools(editor, state);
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
    {
      key: "inlineCode",
      mark: "code",
      icon: CodeXml,
      apply: () => focus()?.toggleCode().run(),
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
      icon: SquareCode,
      apply: () => blocks()?.toggleCodeBlock().run(),
    },
  ] as const;
  const inlineDisabled = computed(() => nodeSelected.value || pressed("codeBlock"));
  const inlineTools = computed(() => inlineDisabled.value ? [] : inline);
  const { isMacOs } = desktopPlatform();
  const mod = isMacOs ? "⌘" : "Ctrl+";
  const modShift = isMacOs ? "⇧⌘" : "Ctrl+Shift+";
  const modAlt = isMacOs ? "⌥⌘" : "Ctrl+Alt+";
  const shortcuts = {
    bold: mod + "B",
    italic: mod + "I",
    inlineCode: mod + "E",
    list: modShift + "8",
    tasks: modShift + "9",
    quote: modShift + "B",
    code: modAlt + "C",
    close: mod + "W",
  };
  const withShortcut = (label: string, shortcut: string) => `${label} (${shortcut})`;
  const toolTitle = (key: keyof typeof shortcuts) => withShortcut(d(key), shortcuts[key]);

  function disabled(mark: string) {
    return inlineDisabled.value && inline.some((tool) => tool.mark === mark);
  }
  const headingActions = computed<NoteAction[]>(() => {
    const active = state.value && activeTextStyle(state.value.selection);
    return textStyles.map((level) => {
      const label = level ? "H" + level : d("text");
      return {
        label,
        title: withShortcut(label, modAlt + level),
        checked: active === level,
        disabled: nodeSelected.value,
        run: () => focus()?.command(setTextStyle(level)).run(),
      };
    });
  });
  const formats = computed<NoteAction[]>(() => [
    table.tableAction.value,
    ...tools.map((t) => ({
      label: d(t.key), title: toolTitle(t.key), icon: t.icon, run: t.apply, disabled: disabled(t.mark),
    })),
    ...headingActions.value.map(({ label, title, run }) => ({ label, title, run })),
  ]);
  return { tools, inlineTools, pressed, disabled, toolTitle, headingActions, formats, ...table };
}
