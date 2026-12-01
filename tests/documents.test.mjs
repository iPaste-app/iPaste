import assert from "node:assert/strict";
import test from "node:test";
import { createAutosave } from "../src/documents/autosave.ts";

test("edits during an in-flight write are flushed in order before switching notes", async () => {
  let value = "one",
    release,
    started;
  const writes = [];
  const pending = new Promise((resolve) => {
    started = resolve;
  });
  const gate = new Promise((resolve) => {
    release = resolve;
  });
  const saver = createAutosave(
    async () => {
      const next = value;
      if (next === "one") {
        started();
        await gate;
      }
      writes.push(next);
    },
    assert.fail,
    () => {},
  );
  saver.touch();
  const closing = saver.flush();
  await pending;
  value = "two";
  saver.touch();
  release();
  await closing;
  assert.deepEqual(writes, ["one", "two"]);
  saver.dispose();
});
test("failed writes remain dirty and can be retried without losing edits", async () => {
  let attempts = 0,
    dirty = false;
  const saver = createAutosave(
    async () => {
      if (!attempts++) throw Error("disk full");
    },
    assert.fail,
    (v) => {
      dirty = v;
    },
  );
  saver.touch();
  await assert.rejects(saver.flush(), /disk full/);
  assert.equal(dirty, true);
  await saver.flush();
  assert.equal(dirty, false);
  saver.dispose();
});
import { getSchema } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import Image from "@tiptap/extension-image";
import { TextSelection, NodeSelection } from "@tiptap/pm/state";
import { selectedBody } from "../src/documents/selection.ts";
test("sharing a text range excludes unselected text and keeps formatting; a caret shares nothing", () => {
  const schema = getSchema([StarterKit, Image]);
  const doc = schema.node("doc", null, [
    schema.node("paragraph", null, [
      schema.text("private "),
      schema.text("public", [schema.mark("bold")]),
      schema.text(" private"),
    ]),
  ]);
  assert.equal(selectedBody(TextSelection.create(doc, 1)), undefined);
  const range = selectedBody(TextSelection.create(doc, 9, 15));
  assert.deepEqual(range.content[0].content, [
    { type: "text", marks: [{ type: "bold" }], text: "public" },
  ]);
});
test("an image selection includes only that image", () => {
  const s = getSchema([StarterKit, Image]);
  const doc = s.node("doc", null, [
    s.node("image", { src: "chosen" }),
    s.node("image", { src: "other" }),
  ]);
  const result = selectedBody(NodeSelection.create(doc, 0));
  assert.equal(result.content.length, 1);
  assert.equal(result.content[0].attrs.src, "chosen");
});

test("editor heading levels H1–H5 survive document and Markdown round trips", async () => {
  const { headingLevels } = await import("../src/documents/headingLevels.ts");
  const { MarkdownManager } = await import("@tiptap/markdown");
  assert.deepEqual(headingLevels, [1, 2, 3, 4, 5]);
  const extensions = [
    StarterKit.configure({ heading: { levels: [...headingLevels] } }),
  ];
  const manager = new MarkdownManager({ extensions });
  const schema = getSchema(extensions);
  for (const level of headingLevels) {
    const markdown = "#".repeat(level) + " Title";
    const body = schema.nodeFromJSON(manager.parse(markdown));
    assert.equal(body.firstChild.attrs.level, level);
    assert.equal(
      schema.nodes.heading.spec.toDOM(body.firstChild)[0],
      "h" + level,
    );
    assert.equal(manager.serialize(body.toJSON()).trim(), markdown);
  }
});
