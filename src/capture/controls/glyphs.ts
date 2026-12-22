import { icon } from "../glyphs";

// Companion shapes for the 16px inspectors. Use the same 20-unit grid as the
// main dock so a tool keeps its weight as it moves between panels and menus.
const plate = "M4.8 7.6h5.6q1.9 0 1.9 1.9v5.6q0 1.9-1.9 1.9H4.8q-1.9 0-1.9-1.9V9.5q0-1.9 1.9-1.9Z";
const layers = `${plate}M7.7 4.75q0-1.85 1.85-1.85h5.6q1.95 0 1.95 1.95v5.6q0 1.85-1.9 1.85`;
const arrow = "M10 17V3.1M4.9 8.2 10 3.1l5.1 5.1";
const box = "M4.7 2.7h10.6q2 0 2 2v10.6q0 2-2 2H4.7q-2 0-2-2V4.7q0-2 2-2Z";
const lock = "M5.8 8.35h8.4q2.1 0 2.1 2.1v5.1q0 2.1-2.1 2.1H5.8q-2.1 0-2.1-2.1v-5.1q0-2.1 2.1-2.1ZM10 12v2.1";
const circle = "M10 2.6a7.4 7.4 0 1 0 0 14.8 7.4 7.4 0 1 0 0-14.8Z";
const magnifier = "M8.5 2.4a6.1 6.1 0 1 0 0 12.2 6.1 6.1 0 1 0 0-12.2ZM13 13l4.6 4.6";

export const controlGlyph = {
  // Stroke and text properties
  opacity: icon(`${circle}M10 2.6v14.8`, { tint: "M10 2.6a7.4 7.4 0 0 0 0 14.8Z" }),
  blur: icon("M10 5.2a5.4 5.4 0 1 0 0 9.6 5.4 5.4 0 1 0 0-9.6ZM10 5.2q5.6 4.8 0 9.6-5.6-4.8 0-9.6Z"),
  fill: icon("M8 3.3 16 11l-6.15 6.1q-1.15 1.1-2.3 0l-5.1-5.05q-1.15-1.15 0-2.3l6.1-6M5.1 1.75l5.65 5.65M2.5 11h13.3", {
    tint: "M2 11h14l-7.25 6.8Z", fill: "M16.7 12.85q3.85 5.1 0 5.1t0-5.1Z",
  }),
  bold: icon("M5.7 3.4h5.1c4.9 0 4.9 6.25 0 6.25H5.7Zm0 6.25h6.1c5.15 0 5.15 6.95 0 6.95H5.7Z", { weight: 2.45 }),
  italic: icon("M8.6 3.6h7.3M4.1 16.4h7.3M12.25 3.6l-4.5 12.8", { weight: 1.9 }),
  outline: icon("M2.7 3.35h14.6v4.1h-5.4v9.2H8.1v-9.2H2.7Z"),
  hash: icon("M8.15 2.75 5.65 17.25M14.35 2.75l-2.5 14.5M3.45 7.45h14.1M2.45 12.55h14.1"),
  dashed: icon("M5.55 2.8H4.7q-1.9 0-1.9 1.9v.85M8.8 2.8h2.4m3.25 0h.85q1.9 0 1.9 1.9v.85M17.2 8.8v2.4m0 3.25v.85q0 1.9-1.9 1.9h-.85M11.2 17.2H8.8m-3.25 0H4.7q-1.9 0-1.9-1.9v-.85M2.8 11.2V8.8"),
  corner: icon("M3.2 17V9.8a6.6 6.6 0 0 1 6.6-6.6H17M7.1 11h1.1m2.8 0h.05M11 8.2V7.1"),
  elbow: icon("M3.15 3v7.75q0 2.05 2.05 2.05H17m-4.15-4.15L17 12.8l-4.15 4.15"),
  bothEnds: icon("M2.1 10h15.8M6.1 6l-4 4 4 4m7.8-8 4 4-4 4"),
  round: icon(circle),
  square: icon(box),

  // Arrangement and layers
  front: icon(layers, { tint: plate }),
  back: icon(layers, { tint: plate, transform: "rotate(180 10 10)" }),
  raise: icon(arrow),
  lower: icon(arrow, { transform: "rotate(180 10 10)" }),
  copy: icon("M5.2 7.1h5.7q2 0 2 2v6.6q0 2-2 2H5.2q-2 0-2-2V9.1q0-2 2-2ZM7.1 4.25q0-1.95 2-1.95h5.7q2 0 2 2v6.6q0 2-1.5 2"),
  remove: icon("M2.9 5.2h14.2M7 5.1l.5-1.9q.2-.8 1.05-.8h2.9q.85 0 1.05.8l.5 1.9M4.35 5.2l.9 10.2q.2 2 2.25 2h5q2.05 0 2.25-2l.9-10.2M8.15 8.7l.25 5.1M11.85 8.7l-.25 5.1"),
  rows: icon(`${box}M3 10h14`),
  columns: icon(`${box}M10 3v14`),
  lock: icon(`${lock}M6.3 8.3V6a3.7 3.7 0 1 1 7.4 0v2.3`),
  unlock: icon(`${lock}M6.3 8.3V6a3.7 3.7 0 0 1 7.25-1`),
  clickThrough: icon("M2.15 2.15 17.85 17.85M5.85 9.2l3.1 7.5 1.55-4.1M9.2 5.85l7.5 3.1-4.1 1.55"),

  // Outputs and status
  search: icon(magnifier),
  folder: icon("M2.15 5.45q0-2 2-2h3.1q.8 0 1.35.6l1.6 1.8h5.65q2 0 2 2v6.8q0 2-2 2H4.15q-2 0-2-2ZM2.3 8.65h15.4"),
  newDocument: icon("M4.1 4q0-1.7 1.7-1.7h5.6l4.5 4.5v9.1q0 1.8-1.8 1.8H5.9q-1.8 0-1.8-1.8ZM11.15 2.5V6q0 1.1 1.1 1.1h3.45M10 9.25v5.15m-2.55-2.58h5.1"),
  selectText: icon("M2.5 6.5V4.6q0-2.1 2.1-2.1h1.9m7 0h1.9q2.1 0 2.1 2.1v1.9M2.5 13.5v1.9q0 2.1 2.1 2.1h1.9m7 0h1.9q2.1 0 2.1-2.1v-1.9M6.35 8h7.3m-7.3 4h5.1"),
  alert: icon(`${circle}M10 6.15v4.5M10 13.9v.1`, { weight: 1.7 }),
  busy: icon("M10 2.6a7.4 7.4 0 1 0 7.4 7.4", { weight: 1.9 }),
};
