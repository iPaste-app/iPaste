import test from "node:test";
import assert from "node:assert/strict";
import { createRenderer } from "vue";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { duration, useLiveCapture } from "../src/capture/live/useLiveCapture.ts";
import { defaultRecordingSettings } from "../src/capture/recording/options.ts";

const renderer = createRenderer({
  createComment: () => ({}), insert() {}, remove() {}, parentNode: () => null,
});
const flush = () => new Promise(resolve => setImmediate(resolve));
const area = { x: -1200, y: -80, width: 680, height: 540 };

function mount(t, mode, intercept = () => undefined, copy, countdown = 0) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  globalThis.window = {};
  const calls = [];
  const events = [];
  const settings = defaultRecordingSettings();
  const options = { mode, area };
  if (mode !== "scroll") {
    options.recording = { ...settings[mode], format: mode === "gif" ? "gif" : "mp4", effects: settings.effects };
  }
  mockIPC(async (cmd, args) => {
    const name = cmd === "live_step" ? args.action : cmd;
    calls.push(name);
    if (cmd === "live_start") assert.deepEqual(args, options);
    else if (cmd === "save_capture_png") {
      assert.ok(args instanceof ArrayBuffer);
      assert.equal(args.byteLength, 42);
    } else if (cmd !== "restore_capture") assert.equal(args.id, 73);
    const response = await intercept(name);
    if (response !== undefined) return response;
    if (cmd === "live_start") return 73;
    if (cmd === "live_image") return new ArrayBuffer(42);
    if (cmd === "live_step") {
      return {
        preview: name === "sample" ? "preview" : null,
        paused: ["pause", "undo", "stop"].includes(name),
        finished: name === "stop" && mode !== "scroll",
      };
    }
  });
  let live;
  const app = renderer.createApp({
    setup() {
      live = useLiveCapture({ ...options, countdown }, async bytes => ({ pixels: bytes.byteLength }),
        image => events.push(image ?? "close"), copy);
      return () => null;
    },
  });
  app.mount({});
  let mounted = true;
  const unmount = () => {
    if (mounted) app.unmount();
    mounted = false;
  };
  t.after(async () => {
    unmount();
    await flush();
    clearMocks();
    delete globalThis.window;
  });
  async function tick(ms = 500) {
    await flush();
    t.mock.timers.tick(ms);
    await flush();
  }
  return { ...live, calls, events, unmount, tick };
}

test("cancelling a countdown never requests a desktop frame", async t => {
  const live = mount(t, "gif", undefined, undefined, 3);
  await live.tick(1000);
  assert.equal(live.remaining.value, 2);
  await live.control("cancel");
  await live.tick(5000);
  assert.deepEqual(live.calls, ["live_start", "live_cancel"]);
});

test("video only starts after countdown; pausing retires the active ink tool", async t => {
  const live = mount(t, "video", undefined, undefined, 3);
  await live.tick(1000);
  await live.tick(1000);
  assert.deepEqual(live.calls, ["live_start"]);
  await live.tick(1000);
  assert.deepEqual(live.calls, ["live_start", "sample"]);
  await live.toggleInk("pen");
  assert.equal(live.ink.value, "pen");
  await live.control("pause");
  assert.equal(live.ink.value, "off");
  await live.toggleInk("rectangle");
  assert.deepEqual(live.calls.slice(-2), ["live_ink", "pause"]);
});

test("undo freezes sampling; returning an image releases the bar before notifying the editor", async t => {
  const f = mount(t, "scroll");
  await f.tick();
  await f.control("undo");
  await f.tick();
  assert.deepEqual(f.calls, ["live_start", "sample", "undo"]);
  assert.equal(f.preview.value, "preview");
  await f.control("resume");
  await f.tick();
  await f.control("stop");
  assert.deepEqual(f.calls.slice(3), ["resume", "sample", "stop", "live_image", "restore_capture", "live_cancel"]);
  assert.deepEqual(f.events, [{ pixels: 42 }]);
});

test("a failed window restore keeps the long image available to retry", async t => {
  let failed = false;
  const f = mount(t, "scroll", action => {
    if (action === "restore_capture" && !failed) {
      failed = true;
      throw new Error("display");
    }
  });
  await f.tick();
  await f.control("stop");
  assert.match(f.error.value, /display/);
  assert.ok(!f.calls.includes("live_cancel"));
  assert.deepEqual(f.events, []);
  await f.control("stop");
  assert.deepEqual(f.events, [{ pixels: 42 }]);
  assert.deepEqual(f.calls.slice(-2), ["restore_capture", "live_cancel"]);
});

test("cancelling video bypasses an outstanding heartbeat and ignores its late result", async t => {
  const heartbeat = Promise.withResolvers();
  const f = mount(t, "video", action => action === "sample" ? heartbeat.promise : undefined);
  await f.tick();
  const cancel = f.control("cancel");
  await flush();
  assert.deepEqual(f.calls, ["live_start", "sample", "live_cancel"]);
  assert.deepEqual(f.events, ["close"]);
  heartbeat.resolve();
  await cancel;
  await f.tick();
  assert.equal(f.status.value, undefined);
  assert.equal(f.calls.length, 3);
});

test("pause waits for the in-flight sample and prevents another frame", async t => {
  const deferred = Promise.withResolvers();
  const f = mount(t, "video", action => action === "sample" ? deferred.promise : undefined);
  await f.tick();
  const pause = f.control("pause");
  await f.tick();
  assert.deepEqual(f.calls, ["live_start", "sample"]);
  deferred.resolve();
  await pause;
  await f.tick();
  await f.control("cancel");
  assert.deepEqual(f.calls.slice(2), ["pause", "live_cancel"]);
  assert.deepEqual(f.events, ["close"]);
});

test("dismissed save dialog and a failed write both allow retry without re-encoding", async t => {
  let tries = 0;
  const f = mount(t, "gif", action => {
    if (action !== "live_save") return;
    if (++tries === 2) throw new Error("write");
    return tries === 3;
  });
  await f.tick();
  await f.control("stop");
  assert.ok(f.status.value.finished);
  await f.control("save");
  assert.equal(f.error.value, "save");
  assert.equal(f.events.length, 0);
  await f.tick();
  await f.control("save");
  assert.deepEqual(f.calls, ["live_start", "sample", "stop", "live_save", "live_save", "live_save", "live_cancel"]);
  assert.deepEqual(f.events, ["close"]);
});

test("an unmounted controller cleans up a late start exactly once", async t => {
  const deferred = Promise.withResolvers();
  const f = mount(t, "video", action => action === "live_start" ? deferred.promise : undefined);
  f.unmount();
  deferred.resolve(73);
  await f.tick();
  assert.deepEqual(f.calls, ["live_start", "live_cancel"]);
  assert.deepEqual(f.events, []);
});

test("time readout keeps full hours", () => {
  assert.equal(duration(61_999), "01:01");
  assert.equal(duration(3_600_001), "01:00:00");
});

test("one-click finish sends the existing PNG once; a failed copy stays retryable without restoring the editor", async t => {
  const seen = [];
  const f = mount(t, "scroll", undefined, async blob => {
    seen.push([blob.type, blob.size]);
    if (seen.length === 1) throw new Error("busy");
  });
  await f.tick();
  await f.control("copy");
  assert.deepEqual(f.events, []);
  assert.equal(f.error.value, "copy");
  assert.equal(f.status.value.paused, true);
  assert.ok(!f.calls.includes("live_cancel"));
  await f.tick();
  await f.control("copy");
  assert.deepEqual(seen, [["image/png",42],["image/png",42]]);
  assert.deepEqual(f.calls, ["live_start", "sample", "stop", "live_image", "pause", "stop", "live_image", "live_cancel"]);
  assert.deepEqual(f.events, ["close"]);
});

test("save uses the final PNG directly; dismissing the chooser restores the running capture", async t => {
  let saves = 0;
  const f = mount(t, "scroll", cmd => {
    if (cmd === "save_capture_png") return ++saves === 2;
  });
  await f.tick();
  await f.control("save");
  assert.equal(f.status.value.paused, false);
  assert.deepEqual(f.events, []);
  assert.deepEqual(f.calls, ["live_start", "sample", "stop", "live_image", "save_capture_png", "resume"]);
  await f.tick();
  await f.control("save");
  assert.deepEqual(f.calls.slice(6), ["sample", "stop", "live_image", "save_capture_png", "live_cancel"]);
  assert.deepEqual(f.events, ["close"]);
});

test("a dismissed save after undo stays paused, and a failed write never discards the image", async t => {
  let count = 0;
  const f = mount(t, "scroll", cmd => {
    if (cmd === "save_capture_png" && ++count === 2) throw new Error("write");
  });
  await f.tick();
  await f.control("undo");
  await f.control("save");
  await f.tick();
  assert.equal(f.status.value.paused, true);
  assert.ok(!f.calls.includes("resume"));
  await f.control("save");
  assert.equal(f.error.value, "save");
  assert.ok(!f.calls.includes("live_cancel"));
  await f.control("stop");
  assert.deepEqual(f.events, [{ pixels: 42 }]);
});

test("revisiting the stitched interior moves the viewport with no replacement JPEG", async t => {
  let tick = 0;
  const f = mount(t, "scroll", name => {
    if (name === "sample") return { height: 1200, viewportTop: ++tick === 1 ? 660 : 326, preview: tick === 1 ? "still" : null };
  });
  await f.tick(50);
  assert.equal(f.preview.value, "still");
  await f.tick();
  assert.equal(f.status.value.viewportTop, 326);
  assert.equal(f.preview.value, "still");
});

test("moving the controls after an obstructed first frame retries only that session", async t => {
  let attempts = 0;
  const f = mount(t, "scroll", action => {
    if (action === "sample" && ++attempts === 1) throw "overlap";
  });
  await f.tick();
  assert.equal(f.error.value, "overlap");
  assert.equal(f.canRetry.value, true);
  await f.tick();
  assert.equal(attempts, 1);
  await f.control("retry");
  assert.equal(f.canRetry.value, false);
  assert.equal(f.preview.value, "preview");
  await f.tick();
  await f.control("cancel");
  assert.deepEqual(f.calls, ["live_start", "sample", "sample", "sample", "live_cancel"]);
});

test("a failed native start cannot retry a non-existent session", async t => {
  const f = mount(t, "gif", name => { if (name === "live_start") throw "area"; });
  await f.tick();
  assert.equal(f.canRetry.value, false);
  await f.control("retry");
  await f.tick();
  await f.control("cancel");
  assert.deepEqual(f.calls, ["live_start"]);
  assert.deepEqual(f.events, ["close"]);
});
