import { enclosure } from "./geometry.ts";
import { path } from "./paths.ts";
import type { Mark } from "./types.ts";

export function isMask(m: Mark) {
  return m.kind === "mosaic" && m.style.mosaicMode === "solid";
}

export function paintMask(ctx: CanvasRenderingContext2D, m: Mark) {
  const f = m.frame;
  ctx.fillStyle = m.style.color;
  if (f.angle !== 0 || (m.kind === "mosaic" && m.points)) {
    path(ctx, m);
    ctx.fill();
  } else {
    const { x, y, width, height } = enclosure(f);
    ctx.fillRect(Math.floor(x), Math.floor(y), Math.ceil(x + width) - Math.floor(x), Math.ceil(y + height) - Math.floor(y));
  }
}

// Two separable [1, 2, 1] passes over the small sample grid. Clamp at image
// edges to avoid transparent fringes; no dependency on WebView filter support.
function soften(ctx: CanvasRenderingContext2D) {
  const { width, height } = ctx.canvas;
  const image = ctx.getImageData(0, 0, width, height);
  const pixels = image.data, row = width * 4;
  const temp = new Uint8ClampedArray(pixels.length);
  for (let i = 0; i < pixels.length; i++) {
    const x = i % row;
    const left = x < 4 ? i : i - 4, right = x >= row - 4 ? i : i + 4;
    temp[i] = (pixels[left] + 2 * pixels[i] + pixels[right]) / 4;
  }
  for (let i = 0; i < pixels.length; i++) {
    const top = i < row ? i : i - row, bottom = i + row >= pixels.length ? i : i + row;
    pixels[i] = (temp[top] + 2 * temp[i] + temp[bottom]) / 4;
  }
  ctx.putImageData(image, 0, 0);
}

/** Both effects sample original coordinates, not the previous preview. Mask the
 * sampling plane too: a magnifier must not expose pixels behind a solid mask. */
export function createSamples() {
  let source: HTMLCanvasElement | undefined;
  let masks: Mark[] = [];
  let masked: HTMLCanvasElement | undefined;
  const tiles = new Map<string, HTMLCanvasElement>();

  function prepare(image: HTMLCanvasElement, items: readonly Mark[]) {
    const next = items.filter(isMask);
    if (source === image && next.length === masks.length && next.every((m, i) => m === masks[i])) return;
    source = image;
    masks = next;
    tiles.clear();
    if (!masks.length) {
      masked = undefined;
      return;
    }
    masked ??= document.createElement("canvas");
    masked.width = image.width;
    masked.height = image.height;
    const ctx = masked.getContext("2d")!;
    ctx.drawImage(image, 0, 0);
    for (const m of masks) paintMask(ctx, m);
  }

  function magnify(ctx: CanvasRenderingContext2D, m: Mark) {
    const { x, y } = m.frame.center;
    ctx.save();
    ctx.clip();
    ctx.translate(x, y);
    ctx.scale(m.style.zoom, m.style.zoom);
    ctx.drawImage((masked ?? source)!, -x, -y);
    ctx.restore();
    ctx.stroke();
  }

  function mosaic(ctx: CanvasRenderingContext2D, m: Mark) {
    const image = (masked ?? source)!;
    const block = m.style.blockSize;
    const blur = m.style.mosaicMode === "blur";
    const key = `${m.style.mosaicMode}:${block}`;
    let small = tiles.get(key);
    if (!small) {
      small = document.createElement("canvas");
      small.width = Math.ceil(image.width / block);
      small.height = Math.ceil(image.height / block);
      const sample = small.getContext("2d")!;
      sample.imageSmoothingQuality = "high";
      sample.drawImage(image, 0, 0, small.width, small.height);
      if (blur) soften(sample);
      if (tiles.size >= 4) tiles.delete(tiles.keys().next().value!);
      tiles.set(key, small);
    }
    // Some Canvas backends interpolate scaled patterns even with smoothing off.
    // Upscale explicitly inside the area or brush clip to keep hard pixel edges.
    ctx.clip();
    ctx.imageSmoothingEnabled = blur;
    ctx.drawImage(small, 0, 0, image.width, image.height);
  }
  return { prepare, magnify, mosaic };
}
