import { invoke } from "@tauri-apps/api/core";

function hasLayout(canvas: HTMLCanvasElement) {
  if (!canvas.isConnected || !canvas.width || !canvas.height) return false;
  const image = canvas.getBoundingClientRect();
  const shade = canvas.closest(".surface")?.querySelector(".shade")?.getBoundingClientRect();
  return image.width > 0 && image.height > 0 && !!shade && shade.width > 0 && shade.height > 0;
}

function drawable(canvas: HTMLCanvasElement) {
  return document.visibilityState === "visible" && document.hasFocus() && hasLayout(canvas);
}

// This runs after the native show, with a protected window region. Rust retires
// that window independently if this renderer stops responding.
export function guardPreview(ticket: number, canvas: HTMLCanvasElement, close: () => Promise<void>) {
  let frame = 0;
  let timer: number | undefined;
  let frames = 0;
  let ticks = 0;
  let stopped = false;
  let enabled = false;
  let interacted = false;

  function stop() {
    stopped = true;
    cancelAnimationFrame(frame);
    clearTimeout(timer);
    window.removeEventListener("pointerdown", onInput, true);
    window.removeEventListener("keydown", onInput, true);
  }
  function fail() {
    if (stopped) return;
    stop();
    void close();
  }
  function onInput(event: Event) {
    // Repeated launch keys, Alt and the Windows key are not editor actions.
    if (event.type === "keydown" && !["Enter", " "].includes((event as KeyboardEvent).key)) return;
    interacted = true;
    if (enabled) acknowledge();
  }
  function acknowledge() {
    if (stopped) return;
    // No ongoing timer or watchdog during edits, native dialogs, or recording.
    if (interacted) stop();
    void invoke("capture_responsive", { ticket, interacted }).catch(fail);
  }
  function scheduleCheck() {
    if (!stopped) timer = window.setTimeout(() => {
      frame = requestAnimationFrame(() => {
        if (stopped) return;
        if (drawable(canvas)) acknowledge();
        scheduleCheck();
      });
    }, 750);
  }
  async function preview() {
    if (stopped) return;
    ticks++;
    frames = drawable(canvas) ? frames + 1 : 0;
    if (frames < 2) {
      frame = requestAnimationFrame(preview);
      return;
    }
    clearTimeout(timer);
    try {
      if (!await invoke<boolean>("capture_painted", { ticket })) return fail();
      if (stopped) return;
      enabled = true;
      if (interacted) acknowledge();
      else scheduleCheck();
    } catch { fail(); }
  }

  window.addEventListener("pointerdown", onInput, true);
  window.addEventListener("keydown", onInput, true);
  // This timer is deliberately independent of rAF. It can ask for keyboard
  // focus inside an already-foreground owner, but can never grant input.
  timer = window.setTimeout(() => {
    if (stopped || enabled) return;
    void invoke("capture_preview_status", {
      ticket, frames: ticks, visible: document.visibilityState === "visible",
      focused: document.hasFocus(), layout: hasLayout(canvas),
    }).catch(() => { /* The native deadline owns the failed-preview path. */ });
  }, 160);
  frame = requestAnimationFrame(preview);
  return stop;
}
