import { defineComponent, h, markRaw } from "vue";

type GlyphDetails = {
  weight?: number;
  tint?: string;
  fill?: string;
  transform?: string;
};

// Draw on the dock's native 20 px grid. Strokes, solid details and washes
// share the button's currentColor, including pressed and disabled states.
export function icon(outline: string, { weight = 1.5, tint, fill, transform }: GlyphDetails = {}) {
  return markRaw(defineComponent({
    name: "CaptureGlyph",
    props: { size: { type: [String, Number], default: 20 } },
    render() {
      const paths = [];
      if (tint) paths.push(h("path", { d: tint, fill: "currentColor", "fill-opacity": 0.14, "fill-rule": "evenodd", stroke: "none" }));
      if (outline) paths.push(h("path", { d: outline }));
      if (fill) paths.push(h("path", { d: fill, fill: "currentColor", stroke: "none" }));
      return h("svg", {
        xmlns: "http://www.w3.org/2000/svg", width: this.size, height: this.size, viewBox: "0 0 20 20",
        fill: "none", stroke: "currentColor", "stroke-width": weight, "stroke-linecap": "round", "stroke-linejoin": "round",
        "aria-hidden": "true", focusable: "false",
      }, transform ? [h("g", { transform }, paths)] : paths);
    },
  }));
}

function dot(x: number, y: number, r: number) {
  return `M${x} ${y}m-${r} 0a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 -${2 * r} 0Z`;
}

const frame = "M4.5 3.8h11a2.2 2.2 0 0 1 2.2 2.2v8a2.2 2.2 0 0 1-2.2 2.2h-11A2.2 2.2 0 0 1 2.3 14V6a2.2 2.2 0 0 1 2.2-2.2Z";
const corners = "M2.5 6.5v-2a2 2 0 0 1 2-2h2m7 0h2a2 2 0 0 1 2 2v2M2.5 13.5v2a2 2 0 0 0 2 2h2m7 0h2a2 2 0 0 0 2-2v-2";
const pointer = "M3.15 2.9 17 8.8l-6.1 2.1L8.55 17Z";
const pinHead = "M6.5 2.4h7a.5.5 0 0 1 .5.5v.2q0 .9-1.7 1.6v2.15c0 1.8 3.15 2.2 3.15 4.65H4.55c0-2.45 3.15-2.85 3.15-4.65V4.7Q6 4 6 3.1v-.2a.5.5 0 0 1 .5-.5Z";
const rewind = "M2.75 3.45v4.4h4.4M3 7.65a7.2 7.2 0 1 1 .3 5.35";

export const glyph = {
  // Markup
  crop: icon("M5.4 1.9v11.25q0 1.45 1.45 1.45H18.1M1.9 5.4h11.25q1.45 0 1.45 1.45V18.1"),
  pointer: icon(`${pointer}M10.95 10.95l5.8 5.8`, { tint: pointer }),
  rect: icon(frame),
  ellipse: icon("M17.75 10a7.75 6.55 0 1 1-15.5 0 7.75 6.55 0 1 1 15.5 0Z"),
  arrow: icon("", {
    fill: "M2.55 16.5 11 6.9 8.6 5.15q-.65-.52.18-.78l8.05-1.95q.93-.22.71.71l-1.95 8.05q-.26.83-.78.18L13.06 9l-9.6 8.45c-.66.55-1.46-.28-.91-.95Z",
  }),
  pen: icon("M2.65 17.35l1.18-4.65 9.5-9.5q1.3-1.3 2.6 0l.87.87q1.3 1.3 0 2.6l-9.5 9.5ZM11.55 5l3.45 3.45", {
    fill: "M2.65 17.35l.83-3.3 2.47 2.47Z",
  }),
  marker: icon("M4.35 10.55 12.1 2.8a1.65 1.65 0 0 1 2.34 0l2.76 2.76a1.65 1.65 0 0 1 0 2.34l-7.75 7.75-1.08-2.23-1.79-1.79ZM6.45 8.45l5.1 5.1", {
    weight: 1.45, tint: "M6.45 8.45 12.1 2.8q1.17-1.17 2.34 0l2.76 2.76q1.17 1.17 0 2.34l-5.65 5.65Z",
    fill: "M5.62 11.3 8.7 14.38 7.38 15.7H2.6q-.64 0-.25-.52ZM2.25 17h11.1a.85.85 0 0 1 0 1.7H2.25a.85.85 0 0 1 0-1.7Z",
  }),
  type: icon("M3.7 6.3V4.45q0-.95.95-.95h10.7q.95 0 .95.95V6.3M10 3.7v12.8m-2.75 0h5.5", { weight: 1.65 }),
  number: icon(`${dot(10, 10, 7.6)}M7.9 8.1 10.45 6.4v7.2`),
  mosaic: icon("", {
    fill: "M4.75 3.1h2.8v4.45H3.1v-2.8q0-1.65 1.65-1.65ZM12.45 3.1h2.8q1.65 0 1.65 1.65v2.8h-4.45ZM7.78 7.78h4.44v4.44H7.78ZM3.1 12.45h4.45v4.45h-2.8q-1.65 0-1.65-1.65ZM12.45 12.45h4.45v2.8q0 1.65-1.65 1.65h-2.8Z",
    tint: "M7.55 3.1h4.9v13.8h-4.9ZM3.1 7.55h13.8v4.9H3.1Z",
  }),
  line: icon("M3.5 16.5l13-13", { fill: dot(3.5, 16.5, 1.3) + dot(16.5, 3.5, 1.3) }),
  magnifier: icon(`${dot(8.65, 8.65, 6.15)}M13.1 13.1l4.5 4.5M6.15 8.65h5m-2.5-2.5v5`),
  spotlight: icon(corners + dot(10, 10, 4), { weight: 1.45 }),
  bubble: icon("M5.3 3h9.4a3 3 0 0 1 3 3v5.4a3 3 0 0 1-3 3H9.35l-4.15 3v-3a3 3 0 0 1-2.9-3V6a3 3 0 0 1 3-3ZM6.4 7.3h7.2m-7.2 3.2h4.2"),
  measure: icon("M2.75 12.15l9.4-9.4q.95-.95 1.9 0l3.2 3.2q.95.95 0 1.9l-9.4 9.4q-.95.95-1.9 0l-3.2-3.2q-.95-.95 0-1.9ZM5.2 9.7l1.35 1.35m1.05-3.8 2 2M10 4.85l1.35 1.35"),

  // Actions
  ocr: icon(`${corners}M6.3 8V6.5h7.4V8M10 6.6v7.2`),
  // The page continues through the side gaps, level with the arrowheads.
  scroll: icon(
    "M3.7 7.95V4q0-2.2 2.2-2.2h8.2q2.2 0 2.2 2.2v3.95M3.7 12.05V16q0 2.2 2.2 2.2h8.2q2.2 0 2.2-2.2v-3.95" +
    "M7.6 7.95 10 5.55l2.4 2.4M10 5.55v8.9m-2.4-2.4 2.4 2.4 2.4-2.4",
    { weight: 1.45 },
  ),
  // Keep the shoulder and the long, tapered point on a single axis.
  pin: icon(pinHead, {
    transform: "translate(-.65 0) rotate(24 10 10)", weight: 1.45, tint: pinHead,
    fill: "M9.1 11.5h1.8l-.56 7.9q-.34 1.1-.68 0Z",
  }),
  save: icon("M10 2.3v10.1M6.2 8.7l3.8 3.8 3.8-3.8M2.6 12.4v2.5q0 2.2 2.2 2.2h10.4q2.2 0 2.2-2.2v-2.5"),
  paste: icon(
    "M6.7 3.8H5.15q-1.8 0-1.8 1.8v10.1q0 1.8 1.8 1.8h8q1.8 0 1.8-1.8v-.9M12 3.8h1.15q1.8 0 1.8 1.8v.55" +
    "M7 3.45q0-1.25 1.25-1.25h2.15q1.25 0 1.25 1.25v1.8H7ZM17.65 10.5H7.85l2.55-2.55M7.85 10.5l2.55 2.55",
    { weight: 1.4 },
  ),
  category: icon("M2 6V5.3q0-1.9 1.9-1.9h3.35q.85 0 1.35.65l1.35 1.6h6.1q1.95 0 1.95 1.95v7.05q0 1.95-1.95 1.95H3.9Q2 16.6 2 14.7ZM7.5 11.05h5M10 8.55v5"),
  document: icon("M4 4.1q0-2 2-2h5.4L16 6.7v9.2q0 2-2 2H6q-2 0-2-2ZM11.15 2.4v3.3q0 1.15 1.15 1.15h3.35M7.6 10.3h4.8m-4.8 3.4h3.3"),
  insert: icon("M10 3.6H4.3q-2 0-2 2v9q0 2 2 2h11.4q2 0 2-2V9.1M3 15.75l6.1-6.1q.9-.9 1.8 0l6.1 6.1M15.35 1.8v5m-2.5-2.5h5", {
    weight: 1.45, fill: dot(6, 7.3, 1.1),
  }),
  style: icon("M8.1 4.55c.8 4.55 2.15 5.9 6.7 6.7-4.55.8-5.9 2.15-6.7 6.7-.8-4.55-2.15-5.9-6.7-6.7 4.55-.8 5.9-2.15 6.7-6.7Z", {
    fill: "M14.9 1.35c.6 2.35 1.25 3 3.6 3.6-2.35.6-3 1.25-3.6 3.6-.6-2.35-1.25-3-3.6-3.6 2.35-.6 3-1.25 3.6-3.6Z",
  }),
  join: icon(`${frame}M10.65 4v12M11 9.6h6.6M2.6 12.65l2.85-2.85q.85-.85 1.7 0l3.4 3.4`, { weight: 1.4 }),
  gif: icon(frame, { fill: "M8 6.95q0-.8.7-.4l4.85 3.05q.65.4 0 .8L8.7 13.45q-.7.4-.7-.4Z" }),
  video: icon("M4.35 4.45h6.35q2.15 0 2.15 2.15v6.8q0 2.15-2.15 2.15H4.35q-2.15 0-2.15-2.15V6.6q0-2.15 2.15-2.15ZM12.85 8.5l5-3.05v9.1l-5-3.05"),
  region: icon(`${corners}M7 10h6m-3-3v6`),
  size: icon(`M2.25 6h2.9m4.5 0h8.1M2.25 14h8.1m4.5 0h2.9${dot(7.4, 6, 2.25)}${dot(12.6, 14, 2.25)}`),

  // Selection, displays and timing
  lasso: icon("M4.1 13.15C2.9 12 2.2 10.5 2.2 9c0-3.6 3.95-6.35 8.25-6.35 4.15 0 7.35 2.35 7.35 5.55 0 3.6-4.35 6.55-9.25 6.1M7.3 15.5q1.7 2.75 6 1.6" + dot(6, 14, 1.85)),
  multi: icon("M4 2.7h6.7q1.65 0 1.65 1.65v5.3q0 1.65-1.65 1.65H4q-1.65 0-1.65-1.65v-5.3Q2.35 2.7 4 2.7ZM7.65 14.35v1.3q0 1.65 1.65 1.65H16q1.65 0 1.65-1.65v-5.3q0-1.65-1.65-1.65h-.8"),
  picker: icon("M8 6.15 13.85 12M9.2 7.35l-5.75 5.8-.9 4.3 4.3-.9 5.8-5.75M9.85 7.95l4.8-4.8a1.55 1.55 0 0 1 2.2 0 1.55 1.55 0 0 1 0 2.2l-4.8 4.8"),
  palette: icon("M10.2 2.4c4.5 0 7.6 3.3 7.6 6.7 0 2.45-1.55 3.4-3.75 3.4H12c-1.1 0-1.55.8-1.2 1.7l.6 1.45c.5 1.25-.1 1.95-1.5 1.95A7.6 7.6 0 0 1 2.2 10c0-4.35 3.55-7.6 8-7.6Z", {
    fill: dot(5.9, 9.4, 1.1) + dot(9.1, 6.5, 1.1) + dot(13.45, 7.6, 1.1),
  }),
  screen: icon("M4.1 3.35h11.8q2 0 2 2v6.95q0 2-2 2H4.1q-2 0-2-2V5.35q0-2 2-2ZM10 14.4v2.7m-3.6.05h7.2"),
  screens: icon("M6.1 13.1H3.5q-1.7 0-1.7-1.7V5q0-1.7 1.7-1.7h8.1q1.7 0 1.7 1.7v.6M10.2 8.4h6.5q1.5 0 1.5 1.5v5.3q0 1.5-1.5 1.5h-6.5q-1.5 0-1.5-1.5V9.9q0-1.5 1.5-1.5Z"),
  history: icon(`${rewind}M10 6.25v3.95l2.75 1.65`),
  timer: icon(`${dot(10, 11.35, 6.6)}M7.8 1.9h4.4M15 6.4l1.6-1.6M10 11.4l2.7-2.75`),
  retake: icon(rewind, { transform: "translate(20 0) scale(-1 1)" }),

  // Canvas and recording
  hand: icon(
    "M5.65 10.45V5a1.45 1.45 0 0 1 2.9 0v3.35M8.55 7.1V3.45a1.45 1.45 0 0 1 2.9 0v4.9" +
    "M11.45 7V4.4a1.45 1.45 0 0 1 2.9 0v4.3M14.35 8V6.5a1.35 1.35 0 0 1 2.7 0v5.8" +
    "c0 3.6-2.35 5.85-5.45 5.85h-.9c-2.7 0-4.1-1.4-5.5-3.6L2.65 10.6C1.7 9.1 3.5 7.8 4.7 9.25l.95 1.2",
    { weight: 1.4 },
  ),
  minus: icon("M3.6 10h12.8", { weight: 1.65 }),
  plus: icon("M3.6 10h12.8M10 3.6v12.8", { weight: 1.65 }),
  actualSize: icon("M3.3 7.05 6.1 5v10M13.6 7.05 16.4 5v10", {
    weight: 1.6, fill: dot(10, 8.1, 1.05) + dot(10, 12.3, 1.05),
  }),
  fit: icon(`${corners}M7 7.2h6q.9 0 .9.9v3.8q0 .9-.9.9H7q-.9 0-.9-.9V8.1q0-.9.9-.9Z`),
  pause: icon("M6.7 4.65v10.7M13.3 4.65v10.7", { weight: 2.7 }),
  play: icon("", { fill: "M5.8 4.55c0-1.1.72-1.55 1.6-1.02l9.15 5.52q1.5.95 0 1.9L7.4 16.47c-.88.53-1.6.08-1.6-1.02Z" }),
  stop: icon("", { fill: "M5 2.65h10q2.35 0 2.35 2.35v10q0 2.35-2.35 2.35H5q-2.35 0-2.35-2.35V5q0-2.35 2.35-2.35Z" }),

  // Dock and layout controls
  grip: icon("", { fill: [4.5, 10, 15.5].map(y => dot(7.4, y, 1.25) + dot(12.6, y, 1.25)).join("") }),
  options: icon("M2.5 4.6h15m-15 5.4h15m-15 5.4h15", {
    fill: "M5.4 3.1a1 1 0 0 1 2 0v3a1 1 0 0 1-2 0ZM12.6 8.5a1 1 0 0 1 2 0v3a1 1 0 0 1-2 0ZM7 13.9a1 1 0 0 1 2 0v3a1 1 0 0 1-2 0Z",
  }),
  goBack: icon("M8.3 4.4 2.8 10l5.5 5.6M3.3 10h13.9"),
  undo: icon("M6.85 4 2.5 8.25l4.35 4.25M2.9 8.25h8.35c3.95 0 6.25 2.4 6.25 6.2v.95"),
  redo: icon("M13.15 4l4.35 4.25-4.35 4.25M17.1 8.25H8.75c-3.95 0-6.25 2.4-6.25 6.2v.95"),
  down: icon("M5 7.65 10 12.6l5-4.95", { weight: 1.7 }),
  up: icon("M5 12.35 10 7.4l5 4.95", { weight: 1.7 }),
  more: icon("", { fill: [4.2, 10, 15.8].map(x => dot(x, 10, 1.35)).join("") }),
  close: icon("M4.55 4.55l10.9 10.9m0-10.9-10.9 10.9", { weight: 1.65 }),
  check: icon("M3.15 10.35 7.7 14.9 16.85 5.5", { weight: 1.95 }),
  reset: icon(rewind),
  eye: icon(`M1.55 10Q4.7 4.25 10 4.25T18.45 10Q15.3 15.75 10 15.75T1.55 10Z${dot(10, 10, 2.45)}`),
  eyeOff: icon("M2.4 2.4l15.2 15.2M5 5.8Q3 7.15 1.55 10q4.2 7.55 11.55 5.2M8.75 4.35q6.15-.75 9.7 5.65-.7 1.4-2.05 2.85M7.95 8.45a2.5 2.5 0 0 0 3.6 3.6"),
};
