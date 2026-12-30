import { computed, onMounted, onUnmounted, ref, shallowRef } from "vue";
import { EditorState } from "@tiptap/pm/state";
import type { Editor } from "@tiptap/core";
import { isNoteBodyEmpty } from "./schema";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  docApi,
  freshNote,
  type Folder,
  type Note,
  type OpenRequest,
} from "./api";
import { createAutosave } from "./autosave";
export function useNoteSession(
  getEditor: () => Editor | undefined,
  onReveal: (focus?: OpenRequest["focus"]) => Promise<void>,
  waitForImages: () => Promise<void>,
  beforeHide: () => void,
) {
  const current = shallowRef(freshNote()),
    title = ref(""),
    folder = ref<string | null>(null),
    folders = ref<Folder[]>([]),
    dirty = ref(false),
    savedRevision = ref(0),
    busy = ref(true),
    error = ref("");
  let persisted = false,
    first = true,
    chain = Promise.resolve(),
    loading = false;
  const off: UnlistenFn[] = [];
  const win = getCurrentWindow();
  // Selection-only transactions reuse the document. Keep document-derived
  // data independent from the much more frequent selection changes.
  const body = computed(() => getEditor()?.state.doc);
  const bodyEmpty = computed(() => !body.value || isNoteBodyEmpty(body.value));
  const firstLine = computed(() => {
    let line = "";
    body.value?.descendants((node) => {
      if (line) return false;
      if (!node.isTextblock) return;
      line = node.textBetween(0, node.content.size, "", "\n").trim().split("\n", 1)[0];
      return false;
    });
    return line.slice(0, 72);
  });
  const report = (e: unknown) => {
    error.value = String(e);
  };
  function content(): Note {
    const ed = getEditor();
    if (!ed) throw Error("Editor unavailable");
    return {
      id: current.value.id,
      title: title.value.trim(),
      folder: folder.value,
      body: ed.getJSON(),
      plain: ed.getText().trim(),
    };
  }
  const autosave = createAutosave(
    async () => {
      const ed = getEditor();
      if (!ed || (!persisted && !title.value.trim() && isNoteBodyEmpty(ed.state.doc))) return;
      const note = content();
      await docApi.save(note, !persisted);
      savedRevision.value++;
      persisted = true;
      localStorage.setItem("ipaste.lastDocument", note.id);
      error.value = "";
    },
    report,
    (v) => {
      dirty.value = v;
    },
  );
  function touch() {
    if (!loading) autosave.touch();
  }
  async function refreshFolders() {
    folders.value = await docApi.folders();
    if (folder.value && !folders.value.some((f) => f.id === folder.value))
      folder.value = null;
  }
  async function flush() {
    await waitForImages();
    await autosave.flush();
  }
  async function activate(request?: OpenRequest | null) {
    busy.value = true;
    try {
      await flush();
      let note: Note | undefined;
      if (request?.id) {
        if (first || request.id !== current.value.id)
          note = await docApi.load(request.id);
      } else if (first && !request?.fresh) {
        const last = localStorage.getItem("ipaste.lastDocument");
        if (last) {
          try {
            note = await docApi.load(last);
          } catch (e) {
            if (!/no rows/i.test(String(e))) throw e;
            localStorage.removeItem("ipaste.lastDocument");
          }
        }
      }
      if (note || request?.fresh || first) {
        loading = true;
        persisted = !!note;
        current.value = note || freshNote(request?.folder ?? null);
        title.value = current.value.title;
        folder.value = current.value.folder;
        // Replacing editor state clears undo history across documents.
        const ed = getEditor()!;
        const state = EditorState.create({
          doc: ed.schema.nodeFromJSON(current.value.body),
          plugins: ed.state.plugins,
        });
        ed.view.updateState(state);
        ed.view.dispatch(ed.state.tr);
        if (!persisted) localStorage.removeItem("ipaste.lastDocument");
        else localStorage.setItem("ipaste.lastDocument", current.value.id);
      }
      first = false;
      await onReveal(request?.focus);
      if (!request?.focus) getEditor()?.commands.focus();
    } finally {
      loading = false;
      busy.value = false;
    }
  }
  function enqueue(job: () => Promise<void>) {
    chain = chain.then(job).catch(report);
    return chain;
  }
  function moveNote(id: string, destination: string | null) {
    // Keep moves ordered with opens, and use the live editor for the active note.
    const job = chain.then(async () => {
      if (id === current.value.id) {
        folder.value = destination;
        touch();
        await flush();
      } else {
        const note = await docApi.load(id);
        await docApi.save({ ...note, folder: destination });
      }
    });
    chain = job.catch(() => {});
    return job;
  }
  const reveal = () => enqueue(async () => activate(await docApi.request()));
  async function hide() {
    await flush();
    beforeHide();
    await win.hide();
  }
  onMounted(async () => {
    try {
      off.push(
        await listen("doc-open-request", reveal),
        await listen<string>("document-trashed", ({ payload: id }) =>
          enqueue(async () => {
            if (current.value.id !== id) return;
            await waitForImages();
            if (dirty.value) {
              report("Document is in trash");
              return;
            }
            await activate({ fresh: true, folder: folder.value });
          }),
        ),
        await listen<string>("document-purged", ({ payload: id }) =>
          enqueue(async () => {
            if (current.value.id !== id) return;
            await waitForImages();
            if (dirty.value) { report("Document permanently deleted"); return; }
            await activate({ fresh: true, folder: folder.value });
          }),
        ),
        await win.onCloseRequested((e) => {
          e.preventDefault();
          void enqueue(hide);
        }),
        await listen<{ id: string; src: string; occurrences: number } | null>(
          "documents-changed",
          ({ payload }) => {
            void refreshFolders().catch(report);
            if (!payload) return;
            // Merge an external image into the live note instead of replacing unsaved edits.
            void enqueue(async () => {
              const ed = getEditor();
              if (!ed || current.value.id !== payload.id) return;
              const { doc } = ed.state;
              let count = 0;
              doc.forEach(node => {
                if (node.type.name === "image" && node.attrs.src === payload.src) count++;
              });
              if (count >= payload.occurrences) return;
              ed.commands.insertContentAt(doc.content.size, {
                type: "image", attrs: { src: payload.src, alt: "" },
              }, { updateSelection: false });
              await flush();
            });
          },
        ),
      );
      await refreshFolders();
      await reveal();
    } catch (e) {
      report(e);
    }
  });
  onUnmounted(() => {
    off.forEach((fn) => fn());
    autosave.dispose();
  });
  return {
    current,
    firstLine,
    bodyEmpty,
    title,
    folder,
    folders,
    dirty,
    savedRevision,
    busy,
    error,
    report,
    content,
    touch,
    flush,
    moveNote,
    saveCopy: () => enqueue(async () => {
      // A purged ID must never be inserted again by a late autosave.
      if (error.value !== "Document permanently deleted") return;
      current.value = { ...current.value, id: crypto.randomUUID() };
      persisted = false;
      touch();
      await flush();
    }),
    restore: async () => {
      await docApi.trash(current.value.id, false);
      await flush();
    },
    hide: () => enqueue(hide),
    open: (request: OpenRequest) => enqueue(() => activate(request)),
    fresh: () => enqueue(() => activate({ fresh: true, folder: folder.value })),
    hasContent: computed(() => !!title.value.trim() || !bodyEmpty.value),
  };
}
