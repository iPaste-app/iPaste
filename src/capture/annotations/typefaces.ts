// Keep editing, measurement, previews and the flattened bitmap on exactly the
// same font stacks. The CJK face is shared by all the handwritten variants.
const kai = 'KaiTi, "Kaiti SC", STKaiti, DFKai-SB';
const ink = '"iPaste InkNote"';
export const typefaces = {
  system: 'system-ui, "Segoe UI", sans-serif',
  serif: 'Georgia, "Songti SC", SimSun, serif',
  mono: 'Consolas, Menlo, monospace',
  sketch: `Excalifont, ${ink}, ${kai}, cursive`,
  script: `"iPaste SketchPen", ${kai}, ${ink}, cursive`,
  ink: `${ink}, "Hannotate SC", ${kai}, cursive`,
};
export type Typeface = keyof typeof typefaces;

export function inkWeight(family: Typeface, size: number, bold = false) {
  // The browser already emboldens a regular-only face. A full double stroke
  // would fill in the counters of dense Chinese characters at 16–24px.
  return family === "ink" ? size * (bold ? .016 : .04) : 0;
}

// No font files are fetched on startup or on an ordinary crop. Resolve even
// when a platform rejects a face: the same fallback will be used everywhere.
let loading: Promise<void> | undefined;
export function loadTypefaces() {
  if (!document.fonts?.load) return;
  return loading ??= Promise.allSettled([
    document.fonts.load("16px Excalifont", "Aa"),
    document.fonts.load('16px "iPaste InkNote"', "手绘"),
    document.fonts.load('16px "iPaste SketchPen"', "Aa"),
  ]).then(() => undefined);
}