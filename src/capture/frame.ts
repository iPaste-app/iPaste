import { invoke } from "@tauri-apps/api/core";
import { enclosing, fitsCanvas, type Point, type Rect, type Size } from "./geometry";
import { tr } from "./text";
import { sharedPixels } from "./sharedPixels";

export interface FrameInfo {
  bounds: Rect;
  monitors: Rect[];
  monitorScales?: number[];
  frameId?: number;
  windowRegions?: { index: number; areas: Rect[]; probe: boolean }[];
  windows: Rect[];
  cursor: [number, number];
  includeCursor: boolean;
  imageSize: [number, number] | null;
}

export type SelectionMode = "region" | "multi" | "lasso" | "picker";
export type LiveMode = "scroll" | "video" | "gif";
export type DialogMode = "category" | "document" | "ocr" | "style" | "join";
export type EditorAction = LiveMode | DialogMode | "copy" | "save" | "pin" | "reselect" | "exit";

export function newCanvas({ width, height }: Size) {
  if (!fitsCanvas({ width, height })) {
    throw new Error(tr("图片超出可编辑尺寸", "Image exceeds the canvas size limit"));
  }
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

export function context(canvas: HTMLCanvasElement) {
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error(tr("无法创建画布", "Canvas unavailable"));
  return ctx;
}

function rgbaCanvas(size: Size, bytes: ArrayBuffer, desktop: boolean) {
  const canvas = newCanvas(size);
  // A frozen desktop is opaque and the loupe reads from it on every move.
  // History images can contain transparency and must keep their alpha channel.
  const ctx = desktop ? canvas.getContext("2d", { alpha: false, willReadFrequently: true }) : context(canvas);
  if (!ctx) throw new Error(tr("无法创建画布", "Canvas unavailable"));
  ctx.putImageData(new ImageData(new Uint8ClampedArray(bytes), size.width, size.height), 0, 0);
  return canvas;
}

export interface CaptureRequest {
  ticket: number;
  info: FrameInfo;
}

export type FinishCapture = (state?: "parked") => Promise<void>;

export type LoadedFrame = Awaited<ReturnType<typeof loadFrame>>;

export async function loadFrame(request: CaptureRequest, retry?: { delay: number; cursor: boolean }) {
  const { ticket } = request;
  const info = retry ? await invoke<FrameInfo>("retake_capture", { ticket, ...retry }) : request.info;
  const size = info.imageSize ? { width: info.imageSize[0], height: info.imageSize[1] } : info.bounds;
  const { frameId } = info;
  const start = performance.now();
  function write(bytes: ArrayBuffer, shared: boolean) {
    const received = performance.now();
    const source = rgbaCanvas(size, bytes, !info.imageSize && frameId != null);
    const written = performance.now();
    return { info, source, written, shared, transferMs: Math.round(received - start), canvasMs: Math.round(written - received) };
  }
  if (frameId != null) {
    const lease = await sharedPixels(ticket, frameId);
    if (lease) {
      let loaded;
      try {
        if (lease.bytes.byteLength === size.width * size.height * 4) loaded = write(lease.bytes, true);
      } catch { /* An older WebView may reject the mapped buffer in ImageData. */ }
      finally { lease.release(); }
      if (loaded) {
        // The first frame is acknowledged by present_capture itself. A retake
        // reuses the mounted editor and has no second presentation handshake.
        if (!retry) return loaded;
        try { await invoke("accept_capture_pixels", { ticket, frameId }); }
        catch (cause) { loaded.source.width = 0; throw cause; }
        return loaded;
      }
    }
  }
  const args = frameId == null ? { ticket } : { ticket, frameId };
  return write(await invoke<ArrayBuffer>("capture_pixels", args), false);
}

export function maskImage(source: HTMLCanvasElement, rects: Rect[], points?: Point[]) {
  const box = enclosing(rects);
  const canvas = newCanvas(box);
  const ctx = context(canvas);
  ctx.translate(-box.x, -box.y);
  ctx.beginPath();
  if (points) {
    for (const { x, y } of points) ctx.lineTo(x, y);
    ctx.closePath();
  } else {
    for (const r of rects) ctx.rect(r.x, r.y, r.width, r.height);
  }
  ctx.clip();
  ctx.drawImage(source, 0, 0);
  return canvas;
}
