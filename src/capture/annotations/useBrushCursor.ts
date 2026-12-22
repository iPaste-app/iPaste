import { computed, shallowRef } from "vue";
import { squareNib } from "./markers.ts";
import { styleFields } from "./styles.ts";
import type { Kind, LayerProps, Point, ToolStyle } from "./types.ts";

// This is an overlay, never a bitmap cursor. Browser cursor-size limits and
// the active monitor's HUD zoom must not change the footprint of the tool.
export function useBrushCursor(props: LayerProps, preference: (tool: Kind) => ToolStyle) {
  const position = shallowRef<{ x: number; y: number; angle: number }>();
  const nib = computed(() => {
    const tool = props.tool;
    if (tool === "none" || tool === "select") return;
    const style = preference(tool);
    if (!styleFields(tool, style).includes("width")) return;
    const square = tool === "highlight" && squareNib(style.marker);
    const color = tool === "mosaic" && style.mosaicMode !== "solid" ? "#8994a8" : style.color;
    return { square, color, size: style.width * props.scale };
  });

  function hide() { position.value = undefined; }
  function track(event: PointerEvent, point: Point, from?: Point) {
    const tip = nib.value;
    const { bounds, scale } = props;
    const x = point.x - bounds.x, y = point.y - bounds.y;
    if (!tip || event.pointerType === "touch" || x < 0 || x > bounds.width || y < 0 || y > bounds.height) return hide();
    const angle = tip.square && from ? Math.atan2(point.y - from.y, point.x - from.x) : 0;
    position.value = { x: x * scale, y: y * scale, angle };
  }

  const brush = computed(() => {
    const at = position.value, tip = nib.value;
    if (!at || !tip) return;
    const { size, square, color } = tip;
    return {
      fine: size < 7,
      center: size >= 13,
      style: {
        width: `${size}px`, height: `${size}px`,
        borderRadius: square ? "0" : "50%",
        backgroundColor: color + (size < 7 ? "e6" : "36"),
        transform: `translate3d(${at.x - size / 2}px, ${at.y - size / 2}px, 0) rotate(${at.angle}rad)`,
      },
    };
  });
  return { brush, track, hide };
}
