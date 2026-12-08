import { Image } from "@tiptap/extension-image";
import { headingLevels } from "./headingLevels";
import StarterKit from "@tiptap/starter-kit";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { docApi } from "./api";
const assetId = /^[a-f0-9]{64}$/;
const NoteImage = Image.extend({
  parseHTML() {
    return [
      {
        tag: "img[src]",
        getAttrs: (el) =>
          assetId.test(el.getAttribute("src") || "") ? {} : false,
      },
    ];
  },
  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement("img");
      dom.alt = node.attrs.alt || "";
      dom.draggable = true;
      let alive = true;
      void docApi
        .image(node.attrs.src)
        .then((src) => {
          if (alive) dom.src = src;
        })
        .catch(() => {
          dom.alt = "Image unavailable";
        });
      return {
        dom,
        destroy: () => {
          alive = false;
        },
      };
    };
  },
});
export const extensions = [
  StarterKit.configure({
    link: false,
    heading: { levels: [...headingLevels] },
  }),
  NoteImage,
  TaskList,
  TaskItem,
];
export function blobBase64(blob: Blob) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error);
    reader.onload = () => resolve(String(reader.result).split(",")[1]);
    reader.readAsDataURL(blob);
  });
}
