export const recordingStorage = "ipaste.capture.recording.v1";
export type RecordingMode = "gif" | "video";
export type Quality = "low" | "standard" | "high" | "ultra";
export type Preset = "original" | "demo" | "tutorial" | "custom";
export type Format = "gif" | "mp4" | "avi";

export interface Effects {
  mouse: "system" | "white" | "black" | "accent" | "dot" | "hidden";
  scale: number;
  color: string;
  halo: boolean;
  haloColor: string;
  haloRadius: number;
  haloOpacity: number;
  click: "off" | "ripple" | "ring" | "fade";
  leftColor: string;
  rightColor: string;
  middleColor: string;
  smooth: boolean;
  trail: boolean;
  trailColor: string;
  trailLength: number;
  spotlight: boolean;
  spotRadius: number;
  zoom: boolean;
  keys: boolean;
}

interface Encoding { fps: number; edge: number; quality: Quality }
export interface RecordingSettings {
  preset: Preset;
  countdown: 0 | 3 | 5 | 10;
  gif: Encoding;
  video: Encoding;
  effects: Effects;
  customEffects?: Effects;
}
export interface RecordingPlan extends Encoding { format: Format; effects: Effects }

function effectsFor(preset: Preset): Effects {
  const tutorial = preset === "tutorial";
  const original = preset === "original";
  return {
    mouse: original ? "system" : tutorial ? "accent" : "white",
    scale: original ? 1 : 1.5, color: "#3779f5",
    halo: !original, haloColor: tutorial ? "#ffbf32" : "#528aff", haloRadius: 30, haloOpacity: 26,
    click: original ? "off" : tutorial ? "ring" : "ripple",
    leftColor: "#3d83ff", rightColor: "#fa637a", middleColor: "#13ba99",
    smooth: !original, trail: false, trailColor: "#528aff", trailLength: 300,
    spotlight: false, spotRadius: 160, zoom: tutorial, keys: false,
  };
}

export function defaultRecordingSettings(): RecordingSettings {
  return {
    preset: "demo", countdown: 3, effects: effectsFor("demo"),
    gif: { fps: 10, edge: 1080, quality: "standard" },
    video: { fps: 30, edge: 0, quality: "high" },
  };
}

export function applyPreset(settings: RecordingSettings, preset: Preset): RecordingSettings {
  // Trying a built-in look should never destroy the user's last custom one.
  const custom = settings.preset === "custom" ? settings.effects : settings.customEffects;
  return {
    ...settings, preset,
    ...(custom && { customEffects: custom }),
    effects: preset === "custom" ? { ...(custom ?? settings.effects) } : effectsFor(preset),
  };
}

function choice<T extends number | string>(value: unknown, choices: readonly T[], fallback: T): T {
  return choices.find(item => item === value) ?? fallback;
}
function range(value: unknown, min: number, max: number, fallback: number) {
  return typeof value === "number" && Number.isFinite(value) ? Math.max(min, Math.min(max, Math.round(value))) : fallback;
}
function normalizeEffects(raw: Partial<Effects>, defaults: Effects): Effects {
  const next = { ...defaults };
  for (const key of ["halo", "smooth", "trail", "spotlight", "zoom", "keys"] as const) {
    if (typeof raw[key] === "boolean") next[key] = raw[key];
  }
  for (const key of ["color", "haloColor", "leftColor", "rightColor", "middleColor", "trailColor"] as const) {
    const color = raw[key];
    if (typeof color === "string" && /^#[0-9a-f]{6}$/i.test(color)) next[key] = color;
  }
  next.mouse = choice(raw.mouse, ["system", "white", "black", "accent", "dot", "hidden"], next.mouse);
  next.click = choice(raw.click, ["off", "ripple", "ring", "fade"], next.click);
  next.scale = choice(raw.scale, [1, 1.5, 2, 3], next.scale);
  next.haloRadius = range(raw.haloRadius, 12, 72, next.haloRadius);
  next.haloOpacity = range(raw.haloOpacity, 10, 80, next.haloOpacity);
  next.trailLength = range(raw.trailLength, 100, 800, next.trailLength);
  next.spotRadius = range(raw.spotRadius, 60, 320, next.spotRadius);
  return next;
}

export function loadRecordingSettings(): RecordingSettings {
  const defaults = defaultRecordingSettings();
  try {
    const raw: Partial<RecordingSettings> = JSON.parse(localStorage.getItem(recordingStorage) || "{}");
    const preset = choice(raw.preset, ["original", "demo", "tutorial", "custom"], defaults.preset);
    return {
      preset, countdown: choice(raw.countdown, [0, 3, 5, 10], defaults.countdown),
      gif: {
        fps: choice(raw.gif?.fps, [5, 8, 10, 15, 20], defaults.gif.fps),
        edge: choice(raw.gif?.edge, [0, 1080, 720, 480], defaults.gif.edge),
        quality: choice(raw.gif?.quality, ["low", "standard", "high"], defaults.gif.quality),
      },
      video: {
        fps: choice(raw.video?.fps, [15, 24, 30, 60], defaults.video.fps),
        edge: choice(raw.video?.edge, [0, 3840, 2560, 1920, 1280], defaults.video.edge),
        quality: choice(raw.video?.quality, ["low", "standard", "high", "ultra"], defaults.video.quality),
      },
      effects: normalizeEffects(raw.effects ?? {}, effectsFor(preset)),
      ...(raw.customEffects && { customEffects: normalizeEffects(raw.customEffects, effectsFor("custom")) }),
    };
  } catch { return defaults; }
}

export function saveRecordingSettings(settings: RecordingSettings) {
  try { localStorage.setItem(recordingStorage, JSON.stringify(settings)); }
  catch { /* Storage disabled: settings still apply to this recording. */ }
}

// Match the native encoder: never upscale, align H.264 frames to chroma pairs.
export function outputSize({ width, height }: { width: number; height: number }, edge: number, format: Format) {
  const max = Math.max(width, height);
  const fit = (value: number) => {
    const size = edge && max > edge ? Math.max(1, Math.floor(value * edge / max)) : value;
    return format === "mp4" ? size - size % 2 : size;
  };
  return { width: fit(width), height: fit(height) };
}
