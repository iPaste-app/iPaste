import assert from "node:assert/strict";
import test from "node:test";
import {
  applyPreset, defaultRecordingSettings, loadRecordingSettings, outputSize, recordingStorage, saveRecordingSettings,
} from "../src/capture/recording/options.ts";

test("presets change effects, never encoding settings or the countdown", () => {
  const settings = defaultRecordingSettings();
  settings.video.fps = 60;
  settings.gif.edge = 480;
  settings.countdown = 0;
  for (const preset of ["demo", "tutorial", "original"]) {
    const next = applyPreset(settings, preset);
    assert.equal(next.video.fps, 60);
    assert.equal(next.gif.edge, 480);
    assert.equal(next.countdown, 0);
    assert.equal(next.effects.keys, false);
  }
  const original = applyPreset(settings, "original");
  assert.equal(original.effects.mouse, "system");
  assert.equal(original.effects.click, "off");
  assert.equal(original.effects.halo, false);
  assert.notEqual(settings.effects.mouse, "system");
  const customized = applyPreset(settings, "custom");
  customized.effects.leftColor = "#005500";
  const restored = applyPreset(applyPreset(customized, "tutorial"), "custom");
  assert.equal(restored.effects.leftColor, "#005500");
});

test("preferences validate type, supported rates, colors, range and explicit shortcut opt-in", t => {
  const storage = new Map();
  Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
    getItem: key => storage.get(key), setItem: (key, value) => storage.set(key, value),
  } });
  t.after(() => { delete globalThis.localStorage; });
  storage.set(recordingStorage, "invalid");
  assert.deepEqual(loadRecordingSettings(), defaultRecordingSettings());
  storage.set(recordingStorage, JSON.stringify({
    gif: { fps: 60, quality: "ultra", edge: 480 }, video: { fps: 15, edge: 1080 },
    effects: { keys: "true", haloRadius: 9999, trailLength: -1, scale: 1.5, leftColor: "red", rightColor: "#ffe100" },
  }));
  const settings = loadRecordingSettings();
  assert.deepEqual(settings.gif, { fps: 10, quality: "standard", edge: 480 });
  assert.deepEqual(settings.video, { fps: 15, quality: "high", edge: 0 });
  assert.equal(settings.effects.keys, false);
  assert.equal(settings.effects.scale, 1.5);
  assert.equal(settings.effects.haloRadius, 72);
  assert.equal(settings.effects.trailLength, 100);
  assert.equal(settings.effects.leftColor, defaultRecordingSettings().effects.leftColor);
  assert.equal(settings.effects.rightColor, "#ffe100");
  settings.effects.keys = true;
  saveRecordingSettings(settings);
  assert.deepEqual(loadRecordingSettings(), settings);
});

test("only H.264 output is even-aligned; scaled regions never grow", () => {
  const area = { width: 1919, height: 1079 };
  assert.deepEqual(outputSize(area, 0, "mp4"), { width: 1918, height: 1078 });
  assert.deepEqual(outputSize(area, 3840, "avi"), area);
  assert.deepEqual(outputSize(area, 0, "gif"), area);
  assert.deepEqual(outputSize({ width: 2160, height: 3840 }, 720, "gif"), { width: 405, height: 720 });
  assert.deepEqual(outputSize({ width: 3840, height: 2160 }, 1920, "mp4"), { width: 1920, height: 1080 });
});
