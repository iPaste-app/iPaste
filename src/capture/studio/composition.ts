import { fitsCanvas, type Rect, type Size } from "../geometry.ts";
import { paintBackground } from "./backgrounds.ts";
import { clipFrame, frameInset, type FrameKind } from "./frames.ts";

export type StudioImage = HTMLCanvasElement | ImageBitmap;
export const ratios = ["auto", "1:1", "4:3", "3:4", "16:9", "9:16"] as const;
export interface Layout {
  direction: "vertical" | "horizontal" | "grid";
  padding: number;
  gap: number;
  align?: "start" | "center" | "end";
  equal?: boolean;
  columns?: number;
  crop?: boolean;
  ratio?: typeof ratios[number];
  frame?: FrameKind;
}
export interface Style extends Required<Layout> {
  radius: number;
  shadow: number;
  background: string;
}

export function defaults(image: Size, join: boolean): Style {
  const edge = Math.min(image.width, image.height);
  return {
    direction: "vertical", align: "center", equal: false, columns: 2, crop: false,
    gap: 0, ratio: "auto", frame: "plain", background: join ? "transparent" : "iris",
    padding: join ? 0 : Math.min(480, Math.round(edge * .15)),
    radius: join ? 0 : Math.min(96, Math.round(edge * .028)),
    shadow: join ? 0 : Math.min(160, Math.round(edge * .066)),
  };
}

function strip(images: readonly Size[], { direction, equal, gap, align }: Layout) {
  const vertical = direction === "vertical";
  const breadth = Math.max(...images.map(image => vertical ? image.width : image.height));
  let length = 0;
  const frames = images.map(image => {
    const cross = vertical ? image.width : image.height;
    const main = vertical ? image.height : image.width;
    const size = equal ? Math.round(main * breadth / cross) : main;
    const space = equal ? 0 : breadth - cross;
    const across = align === "start" ? 0 : align === "end" ? space : Math.floor(space / 2);
    const along = length;
    length += size + gap;
    return vertical
      ? { x: across, y: along, width: breadth - space, height: size }
      : { x: along, y: across, width: size, height: breadth - space };
  });
  length -= gap;
  return { frames, width: vertical ? breadth : length, height: vertical ? length : breadth };
}

function grid(images: readonly Size[], { columns = 2, crop, gap }: Layout) {
  const cols = Math.min(images.length, Math.max(1, Math.trunc(columns)));
  const rows = Math.ceil(images.length / cols);
  const w = Math.max(...images.map(image => image.width));
  const h = Math.max(...images.map(image => image.height));
  const frames = images.map((image, index) => {
    const scale = Math.min(w / image.width, h / image.height);
    const width = crop ? w : Math.round(image.width * scale);
    const height = crop ? h : Math.round(image.height * scale);
    return {
      x: index % cols * (w + gap) + Math.floor((w - width) / 2),
      y: Math.floor(index / cols) * (h + gap) + Math.floor((h - height) / 2),
      width, height,
    };
  });
  return { frames, width: cols * (w + gap) - gap, height: rows * (h + gap) - gap };
}

export function arrange(images: readonly Size[], layout: Layout) {
  if (!images.length) return { width: 0, height: 0, frames: [] };
  const body = layout.direction === "grid" ? grid(images, layout) : strip(images, layout);
  const { rim, bar } = frameInset(body.width, layout.frame);
  let width = body.width + 2 * (layout.padding + rim);
  let height = body.height + 2 * (layout.padding + rim) + bar;
  if (layout.ratio && layout.ratio !== "auto") {
    // Expand, never crop or stretch the screenshot to force the aspect ratio.
    const [a, b] = layout.ratio.split(":").map(Number);
    const unit = Math.ceil(Math.max(width / a, height / b));
    width = unit * a;
    height = unit * b;
  }
  const left = Math.floor((width - body.width) / 2);
  const top = Math.floor((height - body.height - bar) / 2) + bar;
  const frames = body.frames.map(f => ({ ...f, x: left + f.x, y: top + f.y }));
  return { width, height, frames };
}

function drawImage(ctx: CanvasRenderingContext2D, image: StudioImage, box: Rect, crop: boolean) {
  const { x, y, width, height } = box;
  if (!crop) return ctx.drawImage(image, x, y, width, height);
  const factor = Math.min(image.width / width, image.height / height);
  const w = width * factor, h = height * factor;
  ctx.drawImage(image, (image.width - w) / 2, (image.height - h) / 2, w, h, x, y, width, height);
}

// The preview only allocates the visible rectangle, even at 1:1 on a tall join.
// x/y are offsets into the scaled document, in backing-store pixels.
export interface Viewport extends Rect { scale: number }

export function paint(canvas: HTMLCanvasElement, images: readonly StudioImage[], style: Style, view?: Viewport) {
  const layout = arrange(images, style);
  const { x, y, width, height, scale } = view ?? { ...layout, x: 0, y: 0, scale: 1 };
  if (!fitsCanvas({ width, height })) throw new RangeError("Invalid canvas size");
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas unavailable");
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.setTransform(scale, 0, 0, scale, -x, -y);
  ctx.imageSmoothingQuality = "high";
  paintBackground(ctx, layout, style.background);
  layout.frames.forEach((frame, index) => {
    const { rim, bar } = frameInset(frame.width, style.frame);
    const margin = (style.shadow * 3 + rim + bar) * scale;
    if ((frame.x + frame.width) * scale < x - margin || frame.x * scale > x + width + margin ||
        (frame.y + frame.height) * scale < y - margin || frame.y * scale > y + height + margin) return;
    ctx.save();
    try {
      clipFrame(ctx, frame, style.frame, style.radius, style.shadow, scale);
      const image = images[index];
      // Some Skia backends apply a cubic filter even to a 1:1 copy. Never
      // soften one-pixel text stems when no resampling is needed.
      ctx.imageSmoothingEnabled = scale < 1 || image.width !== frame.width || image.height !== frame.height;
      drawImage(ctx, image, frame, style.direction === "grid" && style.crop);
    } finally { ctx.restore(); }
  });
}
