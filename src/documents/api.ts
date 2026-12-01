import { invoke } from "@tauri-apps/api/core";
import type { JSONContent } from "@tiptap/core";
export interface Folder {
  id: string;
  name: string;
}
export interface Entry {
  id: string;
  title: string;
  folder: string | null;
  created: string;
  updated: string;
}
export interface Note {
  id: string;
  title: string;
  folder: string | null;
  body: JSONContent;
  plain: string;
}
export interface OpenRequest {
  focus?: "title" | "folder";
  id?: string;
  folder?: string | null;
  fresh: boolean;
}
export const docApi = {
  prepareLibrary: () => invoke<void>("doc_prepare_library"),
  openLibrary: () => invoke<void>("doc_open", { library: true }),
  open: (request?: OpenRequest) =>
    invoke<void>("doc_open", { library: false, request }),
  request: () => invoke<OpenRequest | null>("doc_take_request"),
  list: (query: string, deleted: boolean) =>
    invoke<Entry[]>("doc_list", { query, deleted }),
  load: (id: string) => invoke<Note>("doc_load", { id }),
  save: (note: Note, create = false) => invoke<void>("doc_save", { note, create }),
  folders: () => invoke<Folder[]>("doc_folders"),
  folder: (id: string | null, name: string | null) =>
    invoke<void>("doc_folder", { id, name }),
  trash: (id: string, deleted: boolean) =>
    invoke<void>("doc_trash", { id, deleted }),
  purge: (id: string) => invoke<void>("doc_purge", { id }),
  shortcutSettings: () => invoke<void>("show_settings", { tab: "document-shortcut" }),
  image: (id: string) => invoke<string>("doc_image", { id }),
  addImage: (data: string) => invoke<string>("doc_add_image", { data }),
  export: (name: string, extension: string, data: string) =>
    invoke<void>("doc_export", { name, extension, data }),
};
export const emptyBody = (): JSONContent => ({
  type: "doc",
  content: [{ type: "paragraph" }],
});
export function freshNote(folder: string | null = null): Note {
  return {
    id: crypto.randomUUID(),
    folder,
    title: "",
    body: emptyBody(),
    plain: "",
  };
}
