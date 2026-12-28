import { frame, world } from "./geometry.ts";
import type { Mark, Point, TextMark, ToolStyle } from "./types.ts";
import { inkWeight, typefaces } from "./typefaces.ts";

const family = typefaces.system;
let metrics: CanvasRenderingContext2D | undefined;

export function font({ fontSize, bold, italic, family: face }: ToolStyle) {
  return `${italic ? "italic" : "normal"} ${bold ? 700 : 400} ${fontSize}px ${typefaces[face] ?? family}`;
}
export function contrast(color: string) {
  const channels = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((v) => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.32 ? "#101620" : "#ffffff";
}
export function textLayout(m: TextMark) {
  const size = m.style.fontSize;
  const padX = size * (m.kind === "bubble" ? 0.65 : m.style.fill ? 0.36 : 0.1);
  const padY = size * (m.kind === "bubble" ? 0.33 : m.style.fill ? 0.18 : 0.04);
  const tail = m.kind === "bubble" ? size * 0.56 : 0;
  const lineHeight = size * 1.32;
  return { padX, padY, tail, lineHeight, color: m.kind === "bubble" || m.style.fill ? contrast(m.style.color) : m.style.color };
}

// Keep the rotated top-left corner fixed as the user types or changes the font.
export function layout(m: TextMark, start?: Point): TextMark {
  metrics ??= document.createElement("canvas").getContext("2d")!;
  metrics.font = font(m.style);
  const { padX, padY, tail, lineHeight } = textLayout(m);
  const lines = m.text.split("\n");
  let widest = m.style.fontSize;
  for (const line of lines) widest = Math.max(widest, metrics.measureText(line).width);
  const width = widest + 2 * padX + 2;
  const height = lines.length * lineHeight + 2 * padY + tail;
  const anchor = start ?? world(m.frame, { x: -m.frame.width / 2, y: -m.frame.height / 2 });
  return { ...m, frame: frame(world({ ...m.frame, center: anchor }, { x: width / 2, y: height / 2 }), width, height, m.frame.angle) };
}

export function textareaStyle(m: TextMark, origin: Point, scale: number) {
  const { padX, padY, lineHeight, color } = textLayout(m);
  const { width, height, angle } = m.frame;
  const start = world(m.frame, { x: -width / 2 + padX, y: -height / 2 + padY });
  return {
    left: `${(start.x - origin.x) * scale}px`, top: `${(start.y - origin.y) * scale}px`,
    width: `${width - 2 * padX + 2}px`, height: `${m.text.split("\n").length * lineHeight + 1}px`,
    font: font(m.style), lineHeight: `${lineHeight}px`, color,
    WebkitTextStrokeWidth: `${inkWeight(m.style.family, m.style.fontSize, m.style.bold)}px`,
    textShadow: m.style.outline ? `0 0 2px ${contrast(color)}` : "none",
    transform: `rotate(${angle}rad) scale(${scale})`,
    outlineOffset: `${2 / scale}px`,
  };
}

export function paintText(ctx: CanvasRenderingContext2D, m: TextMark, editing: boolean) {
  const { padX, padY, tail, lineHeight, color } = textLayout(m);
  const { width: w, height: h } = m.frame;
  const x = -w / 2, y = -h / 2;
  if (m.kind === "bubble" || m.style.fill) {
    ctx.beginPath();
    ctx.roundRect(x, y, w, h - tail, m.style.fontSize * (tail ? 0.46 : 0.2));
    ctx.fill();
    if (tail) {
      const tip = x + Math.min(w * 0.32, tail * 2);
      ctx.beginPath();
      ctx.moveTo(tip, h / 2 - tail - 1);
      ctx.lineTo(tip - tail * 0.3, h / 2);
      ctx.lineTo(tip + tail * 1.2, h / 2 - tail - 1);
      ctx.fill();
    }
  }
  if (editing) return;
  ctx.font = font(m.style);
  ctx.textBaseline = "middle";
  ctx.fillStyle = color;
  const nib = inkWeight(m.style.family, m.style.fontSize, m.style.bold);
  m.text.split("\n").forEach((line, i) => {
    const baseline = y + padY + (i + 0.5) * lineHeight;
    if (m.style.outline) {
      ctx.strokeStyle = contrast(color);
      ctx.lineWidth = nib + Math.max(1, m.style.fontSize / 8);
      ctx.strokeText(line, x + padX, baseline);
    }
    if (nib) {
      ctx.strokeStyle = color;
      ctx.lineWidth = nib;
      ctx.strokeText(line, x + padX, baseline);
    }
    ctx.fillText(line, x + padX, baseline);
  });
}

export function paintNumber(ctx: CanvasRenderingContext2D, m: Extract<Mark, { kind: "number" }>) {
  const r = m.frame.width / 2;
  ctx.beginPath();
  ctx.arc(0, 0, r, 0, 2 * Math.PI);
  ctx.fill();
  ctx.fillStyle = contrast(m.style.color);
  ctx.font = `700 ${m.style.fontSize}px ${family}`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "center";
  // The em box includes room for descenders that most digits don't use.
  // Center the visible ink, falling back to the em midpoint on older canvases.
  const label = String(m.value);
  const metrics = ctx.measureText(label);
  const y = (metrics.actualBoundingBoxAscent - metrics.actualBoundingBoxDescent) / 2;
  ctx.fillText(label, 0, Number.isFinite(y) ? y : 0, r * 1.65);
}
