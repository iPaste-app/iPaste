import { invoke } from "@tauri-apps/api/core";
import { onBeforeUnmount, shallowReactive, type ObjectDirective, type Ref } from "vue";

const workers = 2;
const cacheSize = 24;
const formats: Record<number, string> = { 0x89: "png", 0xff: "jpeg", 0x47: "gif", 0x52: "webp", 0x42: "bmp" };
export const tooLarge = "CAPTURE_CLIPBOARD_TOO_LARGE";

export async function readClipboardImage(id: string, limit: number, thumbnail: boolean, maxBytes = 0) {
  if (!thumbnail && !maxBytes) throw tooLarge;
  const bytes = await invoke<ArrayBuffer>("capture_clipboard_image", { id, limit, thumbnail, maxBytes });
  if (!thumbnail && bytes.byteLength > maxBytes) throw tooLarge;
  // The native reader validates the encoded format. These formats have distinct
  // first bytes, so Studio can receive a typed Blob without a base64 round trip.
  const format = formats[new Uint8Array(bytes)[0]];
  if (!format) throw new Error("Unsupported image");
  return new Blob([bytes], { type: `image/${format}` });
}

export function useClipboardThumbnails(limit: Ref<number>, unavailable: (id: string) => void) {
  const urls = shallowReactive(new Map<string, string>());
  const visible = new Set<string>();
  const pending = new Set<string>();
  let generation = 0;

  function evict(id: string) {
    const url = urls.get(id);
    if (url) URL.revokeObjectURL(url);
    urls.delete(id);
  }

  async function load(id: string, request: number) {
    pending.add(id);
    try {
      const blob = await readClipboardImage(id, limit.value, true);
      if (request !== generation || !visible.has(id)) return;
      urls.set(id, URL.createObjectURL(blob));
      for (const key of urls.keys()) {
        if (urls.size <= cacheSize) break;
        if (!visible.has(key)) evict(key);
      }
    } catch {
      if (request === generation) {
        visible.delete(id);
        unavailable(id);
      }
    } finally {
      pending.delete(id);
      pump();
    }
  }

  // The visible set *is* the queue: scrolling away drops work before it reaches IPC.
  function pump() {
    for (const id of visible) {
      if (pending.size >= workers) break;
      if (!pending.has(id) && !urls.has(id)) void load(id, generation);
    }
  }

  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      const id = (entry.target as HTMLElement).dataset.id!;
      if (entry.isIntersecting) visible.add(id);
      else visible.delete(id);
    }
    pump();
  });
  const vThumbnail: ObjectDirective<HTMLElement> = {
    mounted(el) { observer.observe(el); },
    beforeUnmount(el) {
      observer.unobserve(el);
      visible.delete(el.dataset.id!);
    },
  };

  function reset() {
    generation++;
    visible.clear();
    observer.takeRecords();
    observer.disconnect();
  }

  function retain(ids: string[]) {
    for (const id of urls.keys()) if (!ids.includes(id)) evict(id);
  }

  onBeforeUnmount(() => {
    reset();
    retain([]);
  });
  return { urls, vThumbnail, reset, retain };
}
