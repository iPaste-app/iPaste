export type AnnotationTool =
  | "none" | "select" | "rect" | "ellipse" | "arrow" | "line" | "pen" | "highlight"
  | "text" | "number" | "mosaic" | "magnify" | "spotlight" | "bubble" | "measure";

export interface Point { x: number; y: number }
export interface Bounds extends Point { width: number; height: number }
export interface LayerProps {
  source: HTMLCanvasElement;
  tool: AnnotationTool;
  bounds: Bounds;
  scale: number;
  /** DPI correction for editor handles and pointer tolerance only. */
  controlZoom?: number;
}
export interface AnnotationChange { undo: boolean; redo: boolean; hasSelection: boolean }

// World space is always the original bitmap. Rotation is about the center, in radians.
export interface Frame { center: Point; width: number; height: number; angle: number }
export type Kind = Exclude<AnnotationTool, "none" | "select">;
export type DragTool = Exclude<Kind, "text" | "bubble" | "number">;
export type MarkerStyle = "chisel" | "soft" | "brush" | "flat" | "wash" | "felt";
export interface Style {
  marker: MarkerStyle;
  color: string;
  width: number;
  fill: boolean;
  dashed: boolean;
  bothEnds: boolean;
  corner: boolean;
  elbow: boolean;
  outline: boolean;
  family: import("./typefaces.ts").Typeface;
  fontSize: number;
  bold: boolean;
  italic: boolean;
  opacity: number;
  zoom: number;
  blockSize: number;
  mosaicMode: "pixelate" | "blur" | "solid";
  brush: boolean;
  round: boolean;
}

// Only highlights store a marker key. Other tools and older snapshots omit it.
export type ToolStyle = Omit<Style, "marker"> & { marker?: MarkerStyle };
interface BaseMark { id: number; frame: Frame; style: ToolStyle }
export type TextMark = BaseMark & { kind: "text" | "bubble"; text: string };
export type Mark = TextMark | BaseMark & (
  | { kind: "number"; value: number }
  | { kind: "pen" | "highlight" | "mosaic"; points?: readonly Point[] }
  | { kind: "rect" | "ellipse" | "arrow" | "line" | "measure" | "spotlight" | "magnify" }
);
export interface Scene { items: readonly Mark[]; selected: readonly number[] }
export type Order = "front" | "up" | "down" | "back";

export interface Inspector {
  kind: AnnotationTool | "mixed";
  style: ToolStyle;
  fields: (keyof Style)[];
  number: number;
  count: number;
  total: number;
  canRaise: boolean;
  canLower: boolean;
}

/** Public, unwrapped Vue template ref; the options bar only needs this contract. */
export interface AnnotationLayerApi {
  prepareExit(): boolean;
  undo(): void;
  redo(): void;
  remove(): void;
  duplicate(): void;
  clear(): void;
  render(): HTMLCanvasElement;
  readonly inspector: Inspector;
  setStyle(patch: Partial<Style>): void;
  setNumber(value: number): void;
  order(direction: Order): void;
  selectAll(): void;
  editText(): void;
}
