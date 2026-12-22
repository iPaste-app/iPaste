import assert from "node:assert/strict";
import test from "node:test";
import { characterAt, extendSelection, highlight, hitWord, indexWords, reviseWords } from "../src/capture/outputs/ocrLayout.ts";

const size = { width: 500, height: 300 };
const word = (text, left, width = 20, top = 20, height = 20) => ({ text, left, width, top, height, confidence: 88 });
const strings = (text, boxes) => boxes.map(b => text.slice(b.start, b.end));

test("native UTF-16 offsets preserve repeated words, punctuation, spacing and lines without positions", () => {
  const text = "同同  A-1!\n\n漏掉的行\n  A-1!\t同";
  const boxes = indexWords(text, [word("同", -30), word("同", 30), word("A-1!", 62, 70),
    word("A-1!", 40, 70, 110), word("同", 120, 20, 110)], size);
  assert.deepEqual(strings(text, boxes), ["同", "A-1!", "A-1!", "同"]);
  assert.equal(boxes[0].start, 1);
  const reverse = extendSelection(boxes[3], boxes[1]);
  assert.equal(reverse.backward, true);
  assert.equal(text.slice(reverse.start, reverse.end), "A-1!\n\n漏掉的行\n  A-1!\t同");
  assert.deepEqual(extendSelection(boxes[1], boxes[3]), { start: reverse.start, end: reverse.end });
});

test("invalid or unmatched coordinates never become targets; a partial edge box is clipped", () => {
  const text = "abcdef";
  const boxes = indexWords(text, [word("a", NaN), word("b", 0, Infinity), word("c", 20, 0),
    word("missing", 90), word("d", 80, 10, 600), word("e", -5), word("f", 492, 30, 287)], size);
  assert.deepEqual(strings(text, boxes), ["e", "f"]);
  assert.equal(boxes[0].x, 0);
  assert.equal(boxes[0].width, 15);
  assert.equal(boxes[1].width, 8);
  assert.equal(boxes[1].height, 13);
  assert.equal(hitWord(boxes, { x: 75, y: 100 }), undefined);
  assert.equal(hitWord(boxes, { x: 75, y: 100 }, Infinity), boxes[0]);
  assert.deepEqual(indexWords(text, [], size), []);
});

test("a repeated Vision fallback rectangle is partitioned, including spaces", () => {
  const text = "你 好x";
  const boxes = indexWords(text, ["你", "好", "x"].map(s => word(s, 20, 120)), size);
  assert.deepEqual(boxes.map(b => [b.x, b.width]), [[20, 30], [80, 30], [110, 30]]);
  assert.equal(hitWord(boxes, { x: 96, y: 26 }), boxes[1]);
  assert.equal(hitWord(boxes, { x: 64, y: 26 }), undefined);
});

test("line hints distinguish identical lines; sparse Vision observation indices are not text offsets", () => {
  const text = "Hello\nHello\n世界";
  const located = indexWords(text, [{ ...word("Hello", 20, 80), lineIndex: 1 }], size);
  assert.equal(located[0].start, 6);
  const sparse = indexWords(text, [{ ...word("Hello", 5, 80), lineIndex: 1 },
    { ...word("Hello", 5, 80, 50), lineIndex: 4 }, { ...word("世界", 10, 40, 90), lineIndex: 6 }], size);
  assert.deepEqual(sparse.map(box => box.start), [0, 6, 12]);
  const overlap = indexWords("甲乙", [word("甲", 10, 60), word("乙", 40, 25)], size);
  assert.equal(hitWord(overlap, { x: 58, y: 25 }), overlap[1]);
});

test("a partial drag uses graphemes, not halves of surrogate pairs, combining marks or ZWJ emoji", () => {
  const family = "👩‍👧";
  const text = `a${family}e\u0301b`;
  const [box] = indexWords(text, [word(text, 10, 160)], size);
  const part = characterAt(box, { x: 75, y: 25 });
  assert.equal(text.slice(part.start, part.end), family);
  assert.deepEqual(highlight(box, part), { x: 50, y: 20, width: 40, height: 20 });
  assert.deepEqual(highlight(box, { start: 2, end: 4 }), highlight(box, part));
  const next = characterAt(box, { x: 95, y: 25 });
  assert.equal(text.slice(next.start, next.end), "e\u0301");
  assert.deepEqual(extendSelection(next, part), { start: 1, end: text.length - 1, backward: true });
  assert.equal(highlight(box, { start: 0, end: 0 }), undefined);
});

test("vertical Paddle tokens hit and highlight on the original Y axis", () => {
  const [box] = indexWords("ABCD", [word("ABCD", 50, 22, 15, 80)], size);
  assert.deepEqual(characterAt(box, { x: 70, y: 43 }), { start: 1, end: 2 });
  assert.deepEqual(highlight(box, { start: 2, end: 4 }), { x: 50, y: 55, width: 22, height: 40 });
  assert.deepEqual(characterAt(box, { x: 70, y: 200 }), { start: 3, end: 4 });
});

test("proofreading adjusts following offsets, preserves an edited word and drops ambiguous targets", () => {
  const text = "aab 你 好";
  const boxes = indexWords(text, [word("aab", 10, 60), word("你", 80), word("好", 120)], size);
  const corrected = "a👂ab 你 好";
  const changed = reviseWords(boxes, text, corrected, 3);
  assert.deepEqual(strings(corrected, changed), ["a👂ab", "你", "好"]);
  assert.deepEqual(characterAt(changed[0], { x: 28, y: 22 }), { start: 1, end: 3 });
  const replaced = "a👂ab 您 好";
  const after = reviseWords(changed, corrected, replaced, 7);
  assert.deepEqual(strings(replaced, after), ["a👂ab", "您", "好"]);
  assert.deepEqual(strings("首行\n好", reviseWords(after, replaced, "首行\n好", 3)), ["好"]);
  assert.deepEqual(reviseWords(boxes, text, "", 0), []);
  assert.deepEqual(strings(text, boxes), ["aab", "你", "好"], "restore source stays immutable");
});
