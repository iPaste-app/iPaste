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
  if (tag === "ol" && Number.isInteger(node.attrs?.start))
    el.start = node.attrs.start;
  if (node.type === "taskItem") el.append(node.attrs?.checked ? "☑ " : "☐ ");
  for (const child of node.content || []) el.append(renderDocument(child));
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
  style.textContent =
    "body{font:16px/1.65 system-ui,sans-serif;max-width:50rem;margin:auto;padding:1.5rem;overflow-wrap:anywhere}img{max-width:100%;height:auto}pre{white-space:pre-wrap}blockquote{border-left:3px solid #999;padding-left:1em}";
  page.head.append(style);
  if (title) {
    const h = page.createElement("h1");
    h.textContent = title;
    page.body.append(h);
  }
  page.body.append(article.cloneNode(true));
  return "<!doctype html>\n" + page.documentElement.outerHTML;
}
