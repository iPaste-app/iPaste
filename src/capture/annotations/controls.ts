import { selection } from "./history.ts";
import { controls } from "./transform.ts";
import type { Bounds, Frame } from "./types.ts";
import type { Preview } from "./usePointer.ts";

/** Preview chrome only. Dimensions are expressed in screen pixels. */
export function paintControls(ctx: CanvasRenderingContext2D, view: Preview, bounds: Bounds, scale: number, accent: string) {
  const unit = 1 / scale;
  const items = selection(view.scene);
  ctx.save();
  ctx.translate(-bounds.x, -bounds.y);
  function stroke() {
    ctx.lineWidth = 2.5 * unit;
    ctx.strokeStyle = "rgba(255,255,255,.9)";
    ctx.stroke();
    ctx.lineWidth = 1.25 * unit;
    ctx.strokeStyle = accent;
    ctx.stroke();
  }
  function outline(box: Frame) {
    ctx.save();
    ctx.translate(box.center.x, box.center.y);
    ctx.rotate(box.angle);
    ctx.beginPath();
    ctx.rect(-box.width / 2, -box.height / 2, box.width, box.height);
    stroke();
    ctx.restore();
  }
  if (items.length) {
    const { border, rotation, handles } = controls(items, bounds, scale);
    if (items.length > 1) {
      ctx.globalAlpha = 0.6;
      ctx.setLineDash([4 * unit, 3 * unit]);
      items.forEach((m) => outline(m.frame));
      ctx.setLineDash([]);
      ctx.globalAlpha = 1;
    }
    outline(border);
    ctx.beginPath();
    ctx.moveTo(rotation.from.x, rotation.from.y);
    ctx.lineTo(rotation.point.x, rotation.point.y);
    stroke();
    for (const { point, type } of handles) {
      ctx.beginPath();
      ctx.arc(point.x, point.y, (type === "rotate" ? 5 : 3.6) * unit, 0, 2 * Math.PI);
      ctx.fillStyle = type === "rotate" ? accent : "white";
      ctx.strokeStyle = type === "rotate" ? "white" : accent;
      ctx.lineWidth = 1.5 * unit;
      ctx.fill();
      ctx.stroke();
    }
  }
  if (view.marquee) {
    const { x, y, width, height } = view.marquee;
    ctx.beginPath();
    ctx.rect(x, y, width, height);
    ctx.fillStyle = accent;
    ctx.globalAlpha = 0.13;
    ctx.fill();
    ctx.globalAlpha = 1;
    ctx.setLineDash([5 * unit, 3 * unit]);
    stroke();
  }
  ctx.restore();
}
