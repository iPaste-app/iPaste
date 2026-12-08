import type { JSONContent } from "@tiptap/core";
import { MarkdownManager } from "@tiptap/markdown";
import { strToU8, zipSync } from "fflate";
import { docApi, type Note } from "./api";
import { blobBase64, extensions } from "./schema";
import {
  renderDocument,
  documentHtml,
} from "../../src-tauri/src/lan_share/document.js";
import { d } from "./labels";
export async function exportNote(note: Note, format: "html" | "md") {
  const name = (
    note.title ||
    note.plain.trim().split("\n")[0] ||
    d("untitled")
  ).slice(0, 80);
  const body: JSONContent = JSON.parse(JSON.stringify(note.body));
  const files: Record<string, Uint8Array> = {};
  const images = new Map<string, Promise<string>>();
  async function visit(n: JSONContent): Promise<void> {
    if (n.type === "image" && n.attrs) {
      const id = String(n.attrs.src);
      let loading = images.get(id);
      if (!loading) {
        loading = docApi.image(id);
        images.set(id, loading);
      }
      const url = await loading;
      if (format === "html") n.attrs.src = url;
      else {
        const path = `images/${id}.${url.slice(11, url.indexOf(";")).replace("jpeg", "jpg")}`;
        if (!files[path])
          files[path] = Uint8Array.from(atob(url.split(",")[1]), (c) =>
            c.charCodeAt(0),
          );
        n.attrs.src = path;
      }
    }
    await Promise.all((n.content || []).map(visit));
  }
  await visit(body);
  if (format === "html") {
    const html = documentHtml(name, renderDocument(body));
    return docApi.export(name, "html", await blobBase64(new Blob([html])));
  }
  const md = new MarkdownManager({ extensions }).serialize(body);
  if (!images.size)
    return docApi.export(name, "md", await blobBase64(new Blob([md])));
  files["document.md"] = strToU8(md);
  return docApi.export(
    name,
    "zip",
    await blobBase64(new Blob([new Uint8Array(zipSync(files, { level: 0 }))])),
  );
}
