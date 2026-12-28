import { invoke } from "@tauri-apps/api/core";
import type { AnnotationLayerApi } from "../annotations/types";
import { context } from "../frame";
import type { Rect } from "../geometry";
import { png } from "../outputs/actions";
import { sharedPixels } from "../sharedPixels";

export interface PinInfo {
  rgba: [number, number] | null;
  index: number;
}

// Bound raw IPC allocations for particularly tall stitches. Even the encoded
// fallback is binary, not a synchronous PNG + Base64 + JSON round trip.
const MAX_RAW_BYTES = 64 * 1024 * 1024;

export async function pinSelection(ticket: number, source: HTMLCanvasElement, bounds: Rect, layer: AnnotationLayerApi) {
  const started = performance.now();
  const { width, height } = bounds;
  const raw = width * height * 4 <= MAX_RAW_BYTES;
  // The usual unmarked crop needs no intermediate canvas at all. Marked
  // crops still use the same full-resolution compositor as Copy and Save.
  const image = raw && !layer.inspector.total ? source : layer.render();
  const headers: Record<string, string> = { "x-ipaste-ticket": String(ticket) };
  let bytes: ArrayBuffer;
  try {
    if (raw) {
      const { x, y } = image === source ? bounds : { x: 0, y: 0 };
      bytes = context(image).getImageData(x, y, width, height).data.buffer;
      headers["x-ipaste-width"] = String(width);
      headers["x-ipaste-height"] = String(height);
    } else {
      bytes = await (await png(image)).arrayBuffer();
    }
  } finally {
    if (image !== source) image.width = 0;
  }
  headers["x-ipaste-export-ms"] = String(Math.round(performance.now() - started));
  headers["x-ipaste-sent-at"] = String(Date.now());
  return invoke<boolean>("pin_capture_pixels", bytes, { headers });
}

export async function writePinPixels(canvas: HTMLCanvasElement) {
  const { width, height } = canvas;
  const ctx = context(canvas);
  function write(bytes: ArrayBuffer) {
    ctx.putImageData(new ImageData(new Uint8ClampedArray(bytes), width, height), 0, 0);
  }
  // Each pin WebView receives only one image. The native side retains the
  // bytes until Ready so fallback doesn't need to render the selection twice.
  const lease = await sharedPixels(0, 0, "share_pin_pixels");
  if (lease) {
    try {
      if (lease.bytes.byteLength === width * height * 4) return write(lease.bytes);
    } catch { /* Fall through to ordinary binary IPC on older renderers. */ }
    finally { lease.release(); }
  }
  write(await invoke<ArrayBuffer>("take_capture_pin"));
}
