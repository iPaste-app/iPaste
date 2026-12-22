import { onScopeDispose, ref, shallowRef } from "vue";
import { fitsCanvas, type Size } from "../geometry.ts";
import type { StudioImage } from "./composition";

const formats = ["image/png", "image/jpeg", "image/webp", "image/gif", "image/bmp"];
export const acceptedImages = formats.join(",");
const maxBytes = 64 * 1024 * 1024;
type ImageIssue = "count" | "format" | "bytes" | "pixels" | "decode";

// Reject enormous raster headers before asking the platform decoder to allocate.
// This is only an early out: e.g. a JPEG SOF can be beyond our bounded read, so
// always validate the real decoded dimensions too (including EXIF rotation).
async function header(blob: Blob): Promise<Size | undefined> {
  const data = new DataView(await blob.slice(0, 65536).arrayBuffer());
  if (data.byteLength < 30) return;
  const signature = data.getUint32(0);
  if (signature === 0x89504e47) return { width: data.getUint32(16), height: data.getUint32(20) };
  if (signature === 0x47494638) return { width: data.getUint16(6, true), height: data.getUint16(8, true) };
  if (data.getUint16(0) === 0x424d && data.getUint32(14, true) >= 40) {
    return { width: data.getUint32(18, true), height: Math.abs(data.getInt32(22, true)) };
  }
  if (signature === 0x52494646 && data.getUint32(12) === 0x56503858) {
    return { width: 1 + (data.getUint32(24, true) & 0xffffff), height: 1 + (data.getUint32(26, true) >>> 8) };
  }
  if (data.getUint16(0) === 0xffd8) {
    for (let i = 2; i + 9 <= data.byteLength && data.getUint8(i) === 0xff; i += 2 + data.getUint16(i + 2)) {
      const marker = data.getUint8(i + 1);
      if (marker === 0xda || marker === 0xd9) break;
      if (marker >= 0xc0 && marker <= 0xc3) return { width: data.getUint16(i + 7), height: data.getUint16(i + 5) };
    }
  }
}

function release(image: StudioImage) {
  // The original canvas is borrowed from CaptureWindow, never clear it here.
  if ("close" in image) image.close();
}

export function useStudioImages(original: HTMLCanvasElement) {
  const images = shallowRef<StudioImage[]>([original]);
  const reading = ref(false);
  const issue = ref<ImageIssue>();
  let pending: ImageBitmap[] | undefined;
  let disposed = false;

  function cancel() {
    pending?.forEach(release);
    pending = undefined;
  }

  async function addImages(blobs: Blob[]) {
    if (disposed || reading.value || !blobs.length) return;
    issue.value = undefined;
    if (images.value.length + blobs.length > 24) { issue.value = "count"; return; }
    if (blobs.some(b => !b.size || !formats.includes(b.type))) { issue.value = "format"; return; }
    if (blobs.some(b => b.size > maxBytes)) { issue.value = "bytes"; return; }
    reading.value = true;
    pending = [];
    let pixels = images.value.reduce((n, image) => n + image.width * image.height, 0);
    try {
      // Sequential decoding preserves selection order and bounds peak memory.
      // Commit the batch only once, never leaving half an import after a failure.
      for (const blob of blobs) {
        const size = await header(blob);
        if (!pending) return;
        if (size && !fitsCanvas(size, pixels)) { issue.value = "pixels"; return; }
        const bitmap = await createImageBitmap(blob);
        if (!pending) { bitmap.close(); return; }
        pending.push(bitmap);
        if (!fitsCanvas(bitmap, pixels)) { issue.value = "pixels"; return; }
        pixels += bitmap.width * bitmap.height;
      }
      images.value = [...images.value, ...pending];
      pending = undefined;
    } catch {
      if (pending) issue.value = "decode";
    } finally {
      // createImageBitmap has no abort signal. Keep the lock until even a late
      // bitmap has been closed, so rapid cancel/retry cannot queue more decodes.
      cancel();
      reading.value = false;
    }
  }

  function reorder(from: number, to: number | null) {
    const list = [...images.value];
    if (disposed || reading.value || !list[from] || (to === null ? list.length === 1 : !list[to])) return;
    const [item] = list.splice(from, 1);
    if (to === null) release(item);
    else list.splice(to, 0, item);
    images.value = list;
    issue.value = undefined;
  }

  onScopeDispose(() => {
    disposed = true;
    cancel();
    images.value.forEach(release);
  });
  return { images, reading, issue, addImages, reorder, cancel };
}
