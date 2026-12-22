import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { ImageOcrResult } from "../../types";
import { tr } from "../text";

function png(canvas: HTMLCanvasElement) {
  return new Promise<Blob>((resolve, reject) => {
    canvas.toBlob(blob => {
      if (blob?.size && blob.type === "image/png") resolve(blob);
      else reject(new Error(tr("无法生成 PNG 图片", "Could not encode PNG")));
    }, "image/png");
  });
}

// The shared clipboard commands accept encoded sources. They own the command lock,
// watcher marker, history deduplication and (for apply_clip) previous-app activation.
function clipboardSource(blob: Blob) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = reader.onabort = () => reject(reader.error ?? new Error(tr("无法读取图片", "Could not read image")));
    reader.onload = () => resolve(String(reader.result));
    reader.readAsDataURL(blob);
  });
}

// The native stitcher already produced a PNG. Direct copy must not allocate
// a second large canvas or run the PNG encoder again.
export async function copyPng(blob: Blob) {
  const text = await clipboardSource(blob);
  await invoke("copy_clip", { clipType: "image", text });
}

export async function deliver(
  action: "copy" | "paste" | "save",
  canvas: HTMLCanvasElement,
): Promise<boolean> {
  const blob = await png(canvas);
  if (action === "save") return invoke<boolean>("save_capture_png", await blob.arrayBuffer());

  if (action === "copy") {
    await copyPng(blob);
    return true;
  }

  const text = await clipboardSource(blob);
  const win = getCurrentWindow();
  try {
    await win.hide();
    // An image always yields a new capture; the existing-row fallback id is unused.
    await invoke("apply_clip", { id: "", clipType: "image", text });
    return true;
  } catch (error) {
    await win.show();
    await win.setFocus();
    throw error;
  }
}

export async function recognize(image: HTMLCanvasElement) {
  const blob = await png(image);
  return invoke<ImageOcrResult>("recognize_capture_text", await blob.arrayBuffer());
}

export function copyText(text: string) {
  return invoke<void>("copy_clip", { clipType: "text", text });
}

export async function saveTo(mode: "category" | "document", image: HTMLCanvasElement, id: string, categoryName?: string) {
  const blob = await png(image);
  if (mode === "document" && blob.size > 12 * 1024 * 1024) {
    throw new Error(tr("轻文档的单张图片不能超过 12 MB", "Each document image must be 12 MB or smaller"));
  }
  const command = mode === "category" ? "save_capture_category" : "insert_capture_document";
  const headers: Record<string, string> = { "x-ipaste-target": id };
  if (categoryName) {
    // IPC headers must be ASCII, including for CJK category names.
    headers["x-ipaste-name"] = btoa(String.fromCharCode(...new TextEncoder().encode(categoryName)));
  }
  await invoke<void>(command, await blob.arrayBuffer(), { headers });
}
