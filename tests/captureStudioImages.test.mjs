import assert from "node:assert/strict";
import test from "node:test";
import { effectScope } from "vue";
import { useStudioImages } from "../src/capture/studio/useStudioImages.ts";

// No DOM, filesystem images, native commands or real clipboard. The decoder
// owns a closeable object so each lifetime can be checked independently.
const blob = (type = "image/png") => new Blob(["pixels"], { type });
function bitmap(width = 50, height = 32) {
  return { width, height, closed: 0, close() { this.closed++; } };
}
function importSession(t, decode) {
  const previous = globalThis.createImageBitmap;
  globalThis.createImageBitmap = decode;
  const source = { width: 100, height: 100 };
  const scope = effectScope();
  const session = scope.run(() => useStudioImages(source));
  t.after(() => {
    scope.stop();
    if (previous) globalThis.createImageBitmap = previous;
    else delete globalThis.createImageBitmap;
    assert.deepEqual(source, { width: 100, height: 100 });
  });
  return { ...session, source, stop: () => scope.stop() };
}

test("File and Blob imports preserve selection order; move, delete and disposal respect ownership", async t => {
  const inputs = [new File(["local"], "item.jpg", { type: "image/jpeg" }), blob(), blob("image/webp")];
  const decoded = [bitmap(50), bitmap(60), bitmap(70)];
  const calls = [];
  const s = importSession(t, async input => { calls.push(input); return decoded[inputs.indexOf(input)]; });
  await s.addImages(inputs);
  assert.deepEqual(calls, inputs);
  assert.deepEqual(s.images.value, [s.source, ...decoded]);
  s.reorder(3, 0);
  s.reorder(1, null);
  assert.deepEqual(s.images.value, [decoded[2], decoded[0], decoded[1]]);
  s.reorder(0, null);
  s.reorder(1, null);
  s.reorder(0, null);
  assert.deepEqual(s.images.value, [decoded[0]], "cannot delete the last image");
  assert.deepEqual(decoded.map(item => item.closed), [0, 1, 1]);
  s.stop();
  assert.deepEqual(decoded.map(item => item.closed), [1, 1, 1]);
});

test("the 24-image cap includes the source; invalid batches never start decoding", async t => {
  let calls = 0;
  const s = importSession(t, async () => { calls++; return bitmap(); });
  for (const [batch, issue] of [
    [Array(24).fill(blob()), "count"], [[blob(), blob("image/svg+xml")], "format"],
    [[new Blob([], { type: "image/png" })], "format"], [[{ size: 64 * 1024 * 1024 + 1, type: "image/png" }], "bytes"],
  ]) {
    await s.addImages(batch);
    assert.equal(s.issue.value, issue);
    assert.equal(calls, 0);
  }
  await s.addImages(Array(23).fill(blob()));
  assert.equal(s.images.value.length, 24);
  assert.equal(s.issue.value, undefined);
  await s.addImages([blob()]);
  assert.equal(s.issue.value, "count");
  assert.equal(calls, 23);
});

test("oversize raster headers fail before decoding; decoded dimensions and aggregate pixels are checked again", async t => {
  const decoded = [bitmap(32768, 1), bitmap(0, 1), bitmap(4096, 8192), bitmap(4096, 8192)];
  let calls = 0;
  const s = importSession(t, async () => decoded[calls++]);
  const png = new DataView(new ArrayBuffer(32));
  png.setUint32(0, 0x89504e47);
  png.setUint32(16, 8192);
  png.setUint32(20, 8192);
  await s.addImages([new Blob([png], { type: "image/png" })]);
  assert.equal(s.issue.value, "pixels");
  assert.equal(calls, 0);
  for (const batch of [[blob()], [blob()], [blob(), blob()]]) {
    await s.addImages(batch);
    assert.equal(s.issue.value, "pixels");
    assert.deepEqual(s.images.value, [s.source]);
  }
  assert.deepEqual(decoded.map(item => item.closed), [1, 1, 1, 1]);
});

test("a corrupt image rolls back only its own batch; retry remains possible", async t => {
  const first = bitmap(), staged = bitmap(), last = bitmap();
  const results = [first, staged, null, last];
  const s = importSession(t, async () => {
    const result = results.shift();
    if (!result) throw new Error("invalid data");
    return result;
  });
  await s.addImages([blob()]);
  await s.addImages([blob(), blob(), blob()]);
  assert.deepEqual(s.images.value, [s.source, first]);
  assert.equal(first.closed, 0);
  assert.equal(staged.closed, 1);
  assert.equal(s.issue.value, "decode");
  await s.addImages([blob()]);
  assert.equal(s.issue.value, undefined);
  assert.deepEqual(s.images.value, [s.source, first, last]);
});

for (const action of ["cancel", "stop"]) test(`${action} releases staged and late bitmaps and blocks overlapping edits`, async t => {
  const first = bitmap(), staged = bitmap(), late = bitmap();
  let finish, start;
  const decoding = new Promise(resolve => { start = resolve; });
  let calls = 0;
  const s = importSession(t, async () => {
    calls++;
    if (calls === 1) return first;
    if (calls === 2) return staged;
    return new Promise(resolve => { finish = resolve; start(); });
  });
  await s.addImages([blob()]);
  const task = s.addImages([blob(), blob(), blob()]);
  await decoding;
  assert.equal(s.reading.value, true);
  s.reorder(0, null);
  await s.addImages([blob()]);
  s[action]();
  assert.equal(staged.closed, 1);
  await s.addImages([blob()]);
  finish(late);
  await task;
  assert.equal(calls, 3);
  assert.equal(s.reading.value, false);
  assert.equal(s.issue.value, undefined);
  assert.deepEqual(s.images.value, [s.source, first]);
  assert.equal(first.closed, Number(action === "stop"));
  assert.equal(staged.closed, 1);
  assert.equal(late.closed, 1);
});
