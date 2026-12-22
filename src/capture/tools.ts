import type { Component } from "vue";
import type { AnnotationTool } from "./annotations/types";
import { glyph } from "./glyphs";
import type { EditorAction } from "./frame";

export type ToolbarAction = Exclude<EditorAction, "copy" | "exit"> | "size";
export type ToolbarKey = AnnotationTool | ToolbarAction;

// One registry for the live dock, the overflow menus and the settings preview.
// Resolve the name at render time: the main window can switch languages in place.
export const tools = {
  none: [glyph.crop, "调整选区", "Adjust region"],
  select: [glyph.pointer, "选择标注", "Select annotations"],
  rect: [glyph.rect, "矩形", "Rectangle"],
  ellipse: [glyph.ellipse, "椭圆", "Ellipse"],
  arrow: [glyph.arrow, "箭头", "Arrow"],
  pen: [glyph.pen, "画笔", "Pen"],
  highlight: [glyph.marker, "荧光笔", "Highlighter"],
  text: [glyph.type, "文字", "Text"],
  number: [glyph.number, "编号", "Number"],
  mosaic: [glyph.mosaic, "马赛克", "Pixelate"],
  line: [glyph.line, "直线", "Line"],
  magnify: [glyph.magnifier, "局部放大", "Magnify"],
  spotlight: [glyph.spotlight, "聚光灯", "Spotlight"],
  bubble: [glyph.bubble, "气泡", "Callout"],
  measure: [glyph.measure, "测距", "Measure"],
  ocr: [glyph.ocr, "提取文字", "Extract text"],
  scroll: [glyph.scroll, "滚动长截图", "Scroll capture"],
  pin: [glyph.pin, "钉图", "Pin image"],
  save: [glyph.save, "另存为", "Save as"],
  paste: [glyph.paste, "直接粘贴", "Paste into app"],
  category: [glyph.category, "保存到分类", "Save to category"],
  document: [glyph.document, "插入轻文档", "Add to document"],
  style: [glyph.style, "美化", "Style image"],
  join: [glyph.join, "拼图", "Combine images"],
  gif: [glyph.gif, "录制 GIF", "Record GIF"],
  video: [glyph.video, "屏幕录制", "Record video"],
  reselect: [glyph.region, "重新框选", "Reselect region"],
  size: [glyph.size, "精确调整", "Edit bounds"],
} as const satisfies Record<ToolbarKey, readonly [Component, string, string]>;
