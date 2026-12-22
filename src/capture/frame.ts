import { invoke } from "@tauri-apps/api/core";
import { enclosing, fitsCanvas, type Point, type Rect, type Size } from "./geometry";
import { tr } from "./text";

export interface FrameInfo {
  bounds: Rect;
  monitors: Rect[];
  monitorScales?: number[];
  windows: Rect[];
  cursor: [number, number];
  includeCursor: boolean;
  imageSize: [number, number] | null;
}

export type SelectionMode = "region" | "multi" | "lasso" | "picker";
export type LiveMode = "scroll" | "video" | "gif";
export type DialogMode = "category" | "document" | "ocr" | "style" | "join";
export type EditorAction = LiveMode | DialogMode | "copy" | "save" | "paste" | "pin" | "reselect" | "exit";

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

function rgbaCanvas(size: Size, bytes: ArrayBuffer) {
  const canvas = newCanvas(size);
  context(canvas).putImageData(new ImageData(new Uint8ClampedArray(bytes), size.width, size.height), 0, 0);
  return canvas;
}

export interface CaptureRequest {
  ticket: number;
  info: FrameInfo;
}

export async function loadFrame(request: CaptureRequest, retry?: { delay: number; cursor: boolean }) {
  const { ticket } = request;
  const info = retry ? await invoke<FrameInfo>("retake_capture", { ticket, ...retry }) : request.info;
  const size = info.imageSize ? { width: info.imageSize[0], height: info.imageSize[1] } : info.bounds;
  const source = rgbaCanvas(size, await invoke<ArrayBuffer>("capture_pixels", { ticket }));
  return { info, source };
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
