import { Extension, type Command } from "@tiptap/core";
import type { Node, ResolvedPos } from "@tiptap/pm/model";
import { NodeSelection, Selection, TextSelection, type Transaction } from "@tiptap/pm/state";
import { canSplit } from "@tiptap/pm/transform";
import { textStyles, type TextStyle } from "./headingLevels.ts";

function trimRange(selection: TextSelection, from: number, to: number) {
  const { $from, anchor, head } = selection;
  if (from === selection.from && to === selection.to) return selection;
  if (from > to) return TextSelection.create($from.doc, anchor);
  return anchor < head
    ? TextSelection.create($from.doc, from, to)
    : TextSelection.create($from.doc, to, from);
}

// A range can touch a paragraph separator without selecting any text on the
// other side. Block commands would otherwise visit both paragraphs.
function blockSelection(selection: Selection) {
  if (!(selection instanceof TextSelection) || selection.empty) return selection;
  const { $from, $to } = selection;
  const { doc } = $from;
  let from = $from.pos, to = $to.pos;
  if ($from.parentOffset === $from.parent.content.size)
    from = Selection.findFrom(doc.resolve($from.after()), 1, true)?.from ?? from;
  if ($to.parentOffset === 0)
    to = Selection.findFrom(doc.resolve($to.before()), -1, true)?.to ?? to;
  return trimRange(selection, from, to);
}

export const selectBlocks: Command = ({ tr }) => {
  const selection = blockSelection(tr.selection);
  if (selection !== tr.selection) tr.setSelection(selection);
  return true;
};

function styleOf(node: Node): TextStyle | undefined {
  if (node.type.name === "paragraph") return 0;
  if (node.type.name === "heading") return node.attrs.level;
}

export function activeTextStyle(selection: Selection): TextStyle | undefined {
  const { $from, to } = blockSelection(selection);
  let result: TextStyle | undefined;
  let mixed = false;
  $from.doc.nodesBetween($from.pos, to, (node) => {
    if (mixed) return false;
    if (!node.isTextblock) return;
    const style = styleOf(node);
    if (style === undefined || (result !== undefined && result !== style)) mixed = true;
    result = style;
    return false;
  });
  return mixed ? undefined : result;
}

function adjacentBreak($pos: ResolvedPos, side: -1 | 1, target: TextStyle) {
  if (styleOf($pos.parent) === target) return;
  let found: number | undefined;
  $pos.parent.forEach((child, offset) => {
    if (child.type.name !== "hardBreak") return;
    if (side === -1 && offset < $pos.parentOffset) found = $pos.start() + offset;
    if (side === 1 && offset >= $pos.parentOffset) found ??= $pos.start() + offset;
  });
  return found;
}

// Shift+Enter keeps explicit lines in one textblock. Split only at the outer
// boundaries of the requested lines, never at visual word wraps.
function isolateLines(tr: Transaction, target: TextStyle) {
  if (!(tr.selection instanceof TextSelection)) return;
  if (!tr.selection.empty) {
    const { $from, $to } = tr.selection;
    const from = $from.nodeAfter?.type.name === "hardBreak" ? $from.pos + 1 : $from.pos;
    const to = $to.nodeBefore?.type.name === "hardBreak" ? $to.pos - 1 : $to.pos;
    const trimmed = trimRange(tr.selection, from, to);
    if (trimmed !== tr.selection) tr.setSelection(trimmed);
  }
  const before = adjacentBreak(tr.selection.$from, -1, target);
  const after = adjacentBreak(tr.selection.$to, 1, target);
  // Work backwards so the earlier cut stays valid. Mapping through the split
  // keeps both the selection direction and marks on either side intact.
  for (const pos of [after, before]) {
    if (pos !== undefined && canSplit(tr.doc, pos + 1))
      tr.split(pos + 1).delete(pos, pos + 1);
  }
}

export function setTextStyle(level: TextStyle, toggle = false): Command {
  return (props) => {
    if (props.tr.selection instanceof NodeSelection) return true;
    selectBlocks(props);
    const active = activeTextStyle(props.tr.selection);
    const target = toggle && active === level ? 0 : level;
    if (active === target) return true;
    isolateLines(props.tr, target);
    const chain = props.chain();
    return target ? chain.setHeading({ level: target }).run() : chain.setParagraph().run();
  };
}

export const NoteStyleShortcuts = Extension.create({
  name: "noteStyleShortcuts",
  priority: 1100, // Run before StarterKit's paragraph and heading shortcuts.
  addKeyboardShortcuts() {
    return Object.fromEntries(textStyles.map((level) => [
      `Mod-Alt-${level}`,
      () => this.editor.commands.command(setTextStyle(level, true)),
    ]));
  },
});
