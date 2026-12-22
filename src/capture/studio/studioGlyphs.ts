import { icon } from "../glyphs";

const box = "M4 3.5h12q2 0 2 2v9q0 2-2 2H4q-2 0-2-2v-9q0-2 2-2Z";
const glass = "M5 6h10q.5 0 .5.5v7q0 .5-.5.5H5q-.5 0-.5-.5v-7q0-.5.5-.5Z";
const bar = "M2 7.9h16";
const lights = "M4.5 5.7h.1m1.85 0h.1m1.85 0h.1";
const start = "M3 2.8v14.4M6.2 5.4h10.5v3.1H6.2ZM6.2 11.5h6.4v3.1H6.2Z";
const center = "M10 2v3M10 8.4v3.2M10 15v3M2.5 5.2h15v3.2h-15ZM5.2 11.6h9.6v3.2H5.2Z";

export const studioGlyph = {
  plain: icon(box, { weight: 1.25 }),
  glass: icon(box + glass, { weight: 1.15, tint: box + glass }),
  light: icon(box + bar + lights, { weight: 1.2, tint: "M2 8h16v7H2Z" }),
  dark: icon(box + bar + lights, { weight: 1.2, fill: "M2 8h16v6.5q0 2-2 2H4q-2 0-2-2Z" }),
  grid: icon("M4.6 2.8h10.8q1.8 0 1.8 1.8v10.8q0 1.8-1.8 1.8H4.6q-1.8 0-1.8-1.8V4.6q0-1.8 1.8-1.8ZM3 10h14M10 3v14"),
  left: icon(start, { tint: start }),
  middle: icon(center, { tint: center }),
  right: icon(start, { tint: start, transform: "rotate(180 10 10)" }),
  top: icon(start, { tint: start, transform: "rotate(90 10 10)" }),
  center: icon(center, { tint: center, transform: "rotate(90 10 10)" }),
  bottom: icon(start, { tint: start, transform: "rotate(-90 10 10)" }),
};
