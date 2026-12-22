/// <reference lib="es2022.intl" />
import type { ImageOcrWord } from "../../types";
import type { Point, Rect, Size } from "../geometry";

// All offsets are half-open UTF-16 ranges, just like textarea.selectionStart/End.
export type Span = { start: number; end: number };
export type TextSelection = Span & { backward?: boolean };
export type WordBox = Rect & Span & { vertical: boolean; stops?: number[] };

const segmenter = typeof Intl.Segmenter === "function" ? new Intl.Segmenter() : null;

// Most native tokens are a single CJK character or ASCII. Only allocate a
// boundary table when a grapheme actually occupies more than one code unit.
function boundaries(token: string) {
  if (token.length <= 1 || /^[\x00-\x7f]+$/.test(token)) return;
  const stops = [0];
  for (const part of segmenter?.segment(token) ?? token) {
    stops.push(stops[stops.length - 1] + (typeof part === "string" ? part : part.segment).length);
  }
  return stops.length === token.length + 1 ? undefined : stops;
}

function portion(box: WordBox, from: number, to: number): Rect {
  const { x, y, width, height } = box;
  return box.vertical
    ? { x, y: y + height * from, width, height: height * (to - from) }
    : { x: x + width * from, y, width: width * (to - from), height };
}

// Vision can fall back to the very same line rectangle for several tokens.
// Share its extent instead of stacking unreachable hit targets on top of it.
function splitSharedRects(boxes: WordBox[]) {
  for (let i = 0; i < boxes.length;) {
    const first = boxes[i];
    let j = i + 1;
    while (j < boxes.length && boxes[j].x === first.x && boxes[j].y === first.y &&
      boxes[j].width === first.width && boxes[j].height === first.height) j++;
    if (j > i + 1) {
      const length = boxes[j - 1].end - first.start;
      for (let k = i; k < j; k++) {
        const box = boxes[k];
        const rect = portion(first, (box.start - first.start) / length, (box.end - first.start) / length);
        boxes[k] = { ...box, ...rect };
      }
    }
    i = j;
  }
}

export function indexWords(text: string, words: ImageOcrWord[], size: Size): WordBox[] {
  const boxes: WordBox[] = [];
  const lines = [0];
  for (let i = 0; i < text.length; i++) if (text[i] === "\n") lines.push(i + 1);
  // Vision's observation indices can have gaps. Only use them as line hints
  // when they fit the returned transcript (e.g. repeated, unlocated lines).
  const indexed = words.every(w => w.lineIndex === undefined || w.lineIndex < lines.length);
  let cursor = 0;
  // Both engines emit tokens in reading order. The native text, not a join of
  // those tokens, owns punctuation, spacing, missing boxes and line breaks.
  for (const word of words) {
    const token = word.text.trim();
    if (!token) continue;
    let start = text.indexOf(token, cursor);
    if (start < 0) continue;
    const line = word.lineIndex;
    if (indexed && line !== undefined && lines[line] > start) {
      const match = text.indexOf(token, lines[line]);
      if (match >= 0 && match < (lines[line + 1] ?? text.length)) start = match;
    }
    cursor = start + token.length;
    const { left, top, width, height } = word;
    if (![left, top, width, height].every(Number.isFinite)) continue;
    const x = Math.max(0, left), y = Math.max(0, top);
    const right = Math.min(size.width, left + width), bottom = Math.min(size.height, top + height);
    if (right <= x || bottom <= y) continue;
    boxes.push({
      start, end: cursor, x, y, width: right - x, height: bottom - y,
      vertical: height > width * 1.2, stops: boundaries(token),
    });
  }
  splitSharedRects(boxes);
  return boxes;
}

// Keep unaffected offsets through proofreading. A correction within one word
// retains its box; never guess positions for a pasted or rewritten paragraph.
export function reviseWords(boxes: WordBox[], before: string, after: string, caret: number) {
  if (before === after || !boxes.length) return boxes;
  let start = 0, end = before.length;
  const delta = after.length - before.length;
  while (start < caret && before[start] === after[start]) start++;
  while (end > start && end + delta > caret && before[end - 1] === after[end + delta - 1]) end--;
  const revised: WordBox[] = [];
  for (const box of boxes) {
    if (box.end <= start) revised.push(box);
    else if (box.start >= end) revised.push({ ...box, start: box.start + delta, end: box.end + delta });
    else if (box.start <= start && box.end >= end && box.end + delta > box.start) {
      const token = after.slice(box.start, box.end + delta);
      if (!token.includes("\n")) revised.push({ ...box, end: box.end + delta, stops: boundaries(token) });
    }
  }
  return revised;
}

export function hitWord(boxes: WordBox[], point: Point, tolerance = 2) {
  let closest: WordBox | undefined;
  let distance = tolerance ** 2;
  for (const box of boxes) {
    const dx = Math.max(box.x - point.x, point.x - box.x - box.width, 0);
    const dy = Math.max(box.y - point.y, point.y - box.y - box.height, 0);
    const d = dx * dx + dy * dy;
    // A full-line fallback must not swallow a more precise overlapping box.
    if (d < distance || (d === distance && (!closest || box.width * box.height < closest.width * closest.height))) {
      closest = box;
      distance = d;
    }
  }
  return closest;
}

function length(box: WordBox) {
  return box.stops ? box.stops.length - 1 : box.end - box.start;
}

export function characterAt(box: WordBox, point: Point): Span {
  const ratio = box.vertical ? (point.y - box.y) / box.height : (point.x - box.x) / box.width;
  const count = length(box);
  const index = Math.max(0, Math.min(count - 1, Math.floor(ratio * count)));
  return { start: box.start + (box.stops?.[index] ?? index), end: box.start + (box.stops?.[index + 1] ?? index + 1) };
}

export function extendSelection(anchor: Span, target: Span): TextSelection {
  return target.start < anchor.start
    ? { start: target.start, end: anchor.end, backward: true }
    : { start: anchor.start, end: target.end };
}

export function highlight(box: WordBox, span: Span) {
  const start = Math.max(0, span.start - box.start);
  const end = Math.min(span.end, box.end) - box.start;
  if (end <= start) return;
  if (!start && end === box.end - box.start) return box;
  const count = length(box);
  const from = box.stops ? box.stops.findIndex(offset => offset > start) - 1 : start;
  const to = box.stops ? box.stops.findIndex(offset => offset >= end) : end;
  return portion(box, from / count, to / count);
}
