import test from "node:test";
import assert from "node:assert/strict";
import { groupDocuments } from "../src/documents/folderTree.ts";

const folders = [
  { id: "work", name: "工作" },
  { id: "empty", name: "资料" },
];
const notes = [
  { id: "a", folder: "work" },
  { id: "b", folder: null },
  { id: "c", folder: "removed" },
  { id: "d", folder: "work" },
];
const shape = (groups) => groups.map((g) => [g.id, g.entries.map((e) => e.id)]);

test("folder branches keep document order and include unfiled notes and empty folders", () => {
  assert.deepEqual(shape(groupDocuments(folders, notes, "未归类", false)), [
    [null, ["b", "c"]],
    ["work", ["a", "d"]],
    ["empty", []],
  ]);
});

test("search retains the folder path of hits without showing unrelated branches", () => {
  assert.deepEqual(shape(groupDocuments(folders, [notes[0]], "未归类", true)), [
    ["work", ["a"]],
  ]);
  assert.deepEqual(groupDocuments(folders, [], "未归类", true), []);
});
