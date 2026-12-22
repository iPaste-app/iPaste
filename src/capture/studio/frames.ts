import type { Rect } from "../geometry";

export type FrameKind = "plain" | "glass" | "light" | "dark";
type Context = CanvasRenderingContext2D;

// Insets are outside the bitmap. Even the title bar never covers screenshot pixels.
export function frameInset(width: number, frame: FrameKind = "plain") {
  if (frame === "plain") return { rim: 0, bar: 0 };
  if (frame === "glass") return { rim: Math.max(2, Math.min(48, Math.round(width * .018))), bar: 0 };
  const bar = Math.max(1, Math.min(120, Math.round(width * .055), Math.floor(width / 4)));
  return { rim: Math.max(1, Math.round(bar / 24)), bar };
}

function shadow(ctx: Context, box: Rect, radius: number | number[], blur: number, scale: number) {
  if (!blur) return;
  const { x, y, width, height } = box;
  // Cut out the inside rather than putting a white plate behind transparent PNGs.
  ctx.save();
  ctx.beginPath();
  ctx.rect(x - 3 * blur, y - 3 * blur, width + 6 * blur, height + 6 * blur);
  ctx.roundRect(x, y, width, height, radius);
  ctx.clip("evenodd");
  ctx.beginPath();
  ctx.roundRect(x, y, width, height, radius);
  ctx.shadowColor = "rgba(9, 15, 39, .4)";
  // The shadow API is in backing-store pixels, not transformed user coordinates.
  ctx.shadowBlur = blur * scale;
  ctx.shadowOffsetY = blur * scale * .36;
  ctx.fillStyle = "#131c34";
  ctx.fill();
  ctx.restore();
}

function trafficLights(ctx: Context, { x, y, width }: Rect, bar: number, dark: boolean) {
  const r = Math.min(bar * .145, width / 16);
  for (const [i, color] of ["#ff625a", "#ffbd44", "#28c941"].entries()) {
    ctx.beginPath();
    ctx.arc(x + r * (3.5 + i * 3.18), y + bar / 2, r, 0, 2 * Math.PI);
    ctx.fillStyle = color;
    ctx.fill();
  }
  ctx.fillStyle = dark ? "#0005" : "#16223a20";
  ctx.fillRect(x, y + bar - Math.min(1, bar * .04), width, Math.min(1, bar * .04));
}

// The caller owns save/restore. On return only the image opening is writable.
export function clipFrame(ctx: Context, image: Rect, frame: FrameKind, radius: number, blur: number, scale: number) {
  const { x, y, width, height } = image;
  const { rim, bar } = frameInset(width, frame);
  const box = { x: x - rim, y: y - rim - bar, width: width + rim * 2, height: height + rim * 2 + bar };
  const inner = Math.min(radius, width / 2, height / 2);
  const edge = radius ? inner + rim : 0;
  const top = Math.min(edge, bar + rim);
  const outer = bar ? [top, top, edge, edge] : edge;
  const corners = bar ? [0, 0, inner, inner] : inner;
  shadow(ctx, box, outer, blur, scale);
  if (rim) {
    ctx.beginPath();
    ctx.roundRect(box.x, box.y, box.width, box.height, outer);
    ctx.roundRect(x, y, width, height, corners);
    const wash = ctx.createLinearGradient(box.x, box.y, box.x + box.width * .4, box.y + box.height);
    if (bar) {
      wash.addColorStop(0, frame === "dark" ? "#363846" : "#fff");
      wash.addColorStop(1, frame === "dark" ? "#20222c" : "#e6e9f2");
    } else {
      wash.addColorStop(0, "#ffffffac");
      wash.addColorStop(.6, "#ffffff38");
      wash.addColorStop(1, "#ffffff7e");
    }
    ctx.fillStyle = wash;
    ctx.fill("evenodd");
    ctx.beginPath();
    ctx.roundRect(box.x, box.y, box.width, box.height, outer);
    ctx.clip();
    ctx.lineWidth = Math.max(1, rim * .18);
    ctx.strokeStyle = frame === "dark" ? "#ffffff52" : "#ffffffb3";
    ctx.stroke();
    if (bar) trafficLights(ctx, { ...image, y: y - bar }, bar, frame === "dark");
  }
  if (inner) {
    ctx.beginPath();
    ctx.roundRect(x, y, width, height, corners);
    ctx.clip();
  }
}
