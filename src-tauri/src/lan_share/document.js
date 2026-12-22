// Render the editor schema, not arbitrary HTML. Shared notes never contain executable markup.
const blocks = Object.freeze({
  doc: "article",
  paragraph: "p",
  bulletList: "ul",
  orderedList: "ol",
  listItem: "li",
  taskList: "ul",
  taskItem: "li",
  blockquote: "blockquote",
  codeBlock: "pre",
  table: "table",
  tableRow: "tr",
  tableHeader: "th",
  tableCell: "td",
  hardBreak: "br",
  horizontalRule: "hr",
});
const marks = Object.freeze({
  bold: "strong",
  italic: "em",
  strike: "s",
  underline: "u",
  code: "code",
});
export function renderDocument(node) {
  if (node.type === "text") {
    let text = document.createTextNode(node.text || "");
    for (const mark of node.marks || []) {
      if (!Object.hasOwn(marks, mark.type)) continue;
      const wrap = document.createElement(marks[mark.type]);
      wrap.append(text);
      text = wrap;
    }
    return text;
  }
  if (node.type === "image") {
    const img = document.createElement("img");
    if (
      /^data:image\/(?:png|jpeg|gif|webp);base64,[A-Za-z0-9+/=]+$/.test(
        node.attrs?.src,
      )
    )
      img.src = node.attrs.src;
    img.alt = node.attrs?.alt || "";
    return img;
  }
  const tag =
    node.type === "heading"
      ? `h${Math.min(6, Math.max(1, Number(node.attrs?.level) || 1))}`
      : Object.hasOwn(blocks, node.type)
        ? blocks[node.type]
        : "span";
  const el = document.createElement(tag);
  if (tag === "td" || tag === "th") {
    const { colspan, rowspan, align } = node.attrs || {};
    if (Number.isInteger(colspan) && colspan > 1) el.colSpan = colspan;
    if (Number.isInteger(rowspan) && rowspan > 1) el.rowSpan = rowspan;
    if (["left", "center", "right"].includes(align)) el.setAttribute("align", align);
  }
  if (tag === "ol" && Number.isInteger(node.attrs?.start))
    el.start = node.attrs.start;
  if (node.type === "taskItem") el.append(node.attrs?.checked ? "☑ " : "☐ ");
  for (const child of node.content || []) el.append(renderDocument(child));
  if (tag === "table") {
    const wrapper = document.createElement("div");
    wrapper.className = "tableWrapper";
    wrapper.append(el);
    return wrapper;
  }
  return el;
}
export function documentHtml(title, article) {
  const page = document.implementation.createHTMLDocument(title);
  const meta = page.createElement("meta");
  meta.setAttribute("charset", "utf-8");
  page.head.prepend(meta);
  const viewport = page.createElement("meta");
  viewport.name = "viewport";
  viewport.content = "width=device-width, initial-scale=1";
  page.head.append(viewport);
  const style = page.createElement("style");
  style.textContent = `
    body{font:16px/1.65 system-ui,sans-serif;max-width:50rem;margin:auto;padding:1.5rem;overflow-wrap:anywhere}
    img{max-width:100%;height:auto}pre{white-space:pre-wrap}
    blockquote{margin-inline:0;border-inline-start:3px solid #999;padding-block:8px;padding-inline-start:12px}
    blockquote>:first-child{margin-top:0}blockquote>:last-child{margin-bottom:0}
    code{background:#f1f5f9;padding:.1em .32em;border-radius:4px}
    .tableWrapper{overflow-x:auto}table{width:100%;border-collapse:collapse}
    th,td{border:1px solid #e2e8f0;min-width:5em;padding:5px 9px;vertical-align:top}
    th{background:#f1f5f9}th:not([align]){text-align:start}table p{margin:0}
  `;
  page.head.append(style);
  if (title) {
    const h = page.createElement("h1");
    h.textContent = title;
    page.body.append(h);
  }
  page.body.append(article.cloneNode(true));
  return "<!doctype html>\n" + page.documentElement.outerHTML;
}
