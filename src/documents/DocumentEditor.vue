<script setup lang="ts">
import { nextTick, onMounted, ref } from "vue";
import { useEditor, EditorContent } from "@tiptap/vue-3";
import { BubbleMenu } from "@tiptap/vue-3/menus";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  BookOpen,
  Pin,
  PinOff,
  PanelLeftClose,
  Minimize2,
  Maximize2,
  Plus,
  X,
  Share2,
  Download,
  ImagePlus,
  NotebookPen,
} from "lucide-vue-next";
import { selectedBody } from "./selection";
import { editorTools } from "./editorTools";
import { importImages } from "./images";
import { extensions } from "./schema";
import { docApi } from "./api";
import { d } from "./labels";
import { useNoteSession } from "./useNoteSession";
import { useDock } from "./useDock";
import DocumentShare from "./DocumentShare.vue";
import "./documents.css";
const titleInput = ref<HTMLInputElement>(),
  folderInput = ref<HTMLSelectElement>();
const win = getCurrentWindow(),
  pin = ref(true),
  picker = ref<HTMLInputElement>(),
  sharing = ref<InstanceType<typeof DocumentShare>>(),
  slash = ref(false),
  exporting = ref(false);
let imageWrites = Promise.resolve();
const dock = useDock((e) => report(e));
const editor = useEditor({
  extensions,
  editorProps: {
    attributes: { class: "note-prose", spellcheck: "true" },
    handlePaste(_view, e) {
      const files = Array.from(e.clipboardData?.files || []).filter((f) =>
        f.type.startsWith("image/"),
      );
      if (!files.length) return false;
      void insert(files);
      return true;
    },
    handleDrop(view, e, _slice, moved) {
      if (moved || !e.dataTransfer?.files.length) return false;
      const pos = view.posAtCoords({ left: e.clientX, top: e.clientY });
      if (pos) editor.value?.commands.setTextSelection(pos.pos);
      void insert([...e.dataTransfer.files]);
      return true;
    },
    handleKeyDown(_view, e) {
      if (e.key === "Escape" && slash.value) {
        slash.value = false;
        return true;
      }
      if (
        e.key === "/" &&
        !e.isComposing &&
        editor.value?.state.selection.$from.parent.content.size === 0
      ) {
        slash.value = true;
        e.preventDefault();
        return true;
      }
      return false;
    },
  },
  onUpdate: () => touch(),
});
const {
  title,
  folder,
  folders,
  dirty,
  busy,
  error,
  report,
  content,
  touch,
  flush,
  hide,
  fresh,
  restore,
  hasContent,
} = useNoteSession(
  () => editor.value,
  async (focus) => {
    if (dock.collapsed.value) await dock.toggle();
    if (focus) {
      await nextTick();
      requestAnimationFrame(() => {
        if (focus === "title") {
          titleInput.value?.focus();
          titleInput.value?.select();
        } else folderInput.value?.focus();
      });
    }
  },
  () => imageWrites,
);
async function run(job: () => Promise<unknown>) {
  try {
    await job();
  } catch (e) {
    report(e);
  }
}
function insert(files: File[]) {
  const id = content().id;
  imageWrites = imageWrites
    .then(async () => {
      const nodes = await importImages(files);
      if (content().id === id && nodes.length)
        editor.value?.chain().focus().insertContent(nodes).run();
    })
    .catch(report)
    .finally(() => {
      if (picker.value) picker.value.value = "";
    });
  return imageWrites;
}
const tools = editorTools(() => editor.value);
async function share(part = false) {
  const ed = editor.value;
  if (!ed || (!hasContent.value && !part)) return;
  const id = content().id;
  const selection = part ? selectedBody(ed.state.selection) : undefined;
  if (part && !selection) return;
  await flush();
  await sharing.value?.open({ documentId: id, selection });
}
async function download(format: "html" | "md") {
  exporting.value = false;
  const { exportNote } = await import("./export");
  await exportNote(content(), format);
}
onMounted(() => {
  void win
    .isAlwaysOnTop()
    .then((v) => (pin.value = v))
    .catch(report);
});
</script>
<template>
  <button
    v-if="dock.collapsed.value"
    class="note-tab"
    :title="d('expand')"
    @click="run(dock.toggle)"
  >
    <NotebookPen />
  </button>
  <main
    v-else
    class="note-window"
    @keydown.ctrl.s.prevent="run(flush)"
    @keydown.meta.s.prevent="run(flush)"
  >
    <header class="note-chrome" data-tauri-drag-region>
      <span data-tauri-drag-region class="note-grip">⠿</span
      ><button :title="d('library')" @click="run(docApi.openLibrary)">
        <BookOpen /></button
      ><button :title="d('new')" @click="fresh"><Plus /></button
      ><span class="grow" data-tauri-drag-region></span
      ><button
        :title="d(pin ? 'unpin' : 'pin')"
        :aria-pressed="pin"
        @click="
          run(async () => {
            await win.setAlwaysOnTop(!pin);
            pin = !pin;
          })
        "
      >
        <Pin v-if="pin" /><PinOff v-else /></button
      ><button :title="d('dock')" @click="run(() => dock.snap(true))">
        <PanelLeftClose /></button
      ><button :title="d('collapse')" @click="run(dock.toggle)">
        <Minimize2 /></button
      ><button :title="d('expand')" @click="run(() => win.toggleMaximize())">
        <Maximize2 /></button
      ><button :title="d('close')" @click="hide"><X /></button>
    </header>
    <section class="note-page" :inert="busy">
      <div class="note-meta">
        <select
          ref="folderInput"
          :aria-label="d('folder')"
          v-model="folder"
          @change="touch"
        >
          <option :value="null">{{ d("inbox") }}</option>
          <option v-for="f in folders" :key="f.id" :value="f.id">
            {{ f.name }}
          </option></select
        ><span class="grow"></span
        ><button
          :title="d('share')"
          :disabled="!hasContent"
          @click="run(() => share())"
        >
          <Share2 /></button
        ><button
          :title="d('download')"
          :disabled="!hasContent"
          @click="exporting = !exporting"
        >
          <Download />
        </button>
      </div>
      <div v-if="exporting" class="note-formats">
        <button @click="run(() => download('html'))">HTML</button
        ><button @click="run(() => download('md'))">Markdown</button>
      </div>
      <input
        ref="titleInput"
        class="note-title"
        v-model="title"
        maxlength="240"
        :aria-label="d('title')"
        :placeholder="
          editor?.getText().trim().split('\n')[0]?.slice(0, 72) || d('untitled')
        "
        @input="touch"
        @keydown.enter="editor?.commands.focus()"
      />
      <div class="note-tools">
        <button
          v-for="tool in tools"
          :key="tool.key"
          :title="d(tool.key)"
          @mousedown.prevent
          @click="tool.apply"
        >
          <component :is="tool.icon" /></button
        ><button :title="d('image')" @click="picker?.click()">
          <ImagePlus /></button
        ><input
          ref="picker"
          type="file"
          accept="image/png,image/jpeg,image/webp,image/gif"
          multiple
          hidden
          @change="insert(Array.from(picker?.files || []))"
        />
      </div>
      <div v-if="slash" class="note-slash">
        <button
          v-for="tool in tools.slice(2)"
          :key="tool.key"
          @click="
            slash = false;
            tool.apply();
          "
        >
          {{ d(tool.key) }}</button><button
          @click="
            slash = false;
            editor?.commands.focus();
          "
        >
          {{ d("cancel") }}
        </button>
      </div>
      <div
        class="note-writing"
        :data-placeholder="editor?.isEmpty ? d('body') : ''"
        @click.self="editor?.commands.focus('end')"
      >
        <EditorContent :editor="editor" />
      </div>
      <BubbleMenu v-if="editor" :editor="editor" class="note-bubble"
        ><button
          v-for="tool in tools.slice(0, 2)"
          :key="tool.key"
          :title="d(tool.key)"
          @mousedown.prevent
          @click="tool.apply"
        >
          <component :is="tool.icon" /></button
        ><button @mousedown.prevent @click="run(() => share(true))">
          <Share2 />{{ d("selection") }}
        </button></BubbleMenu
      >
    </section>
    <footer class="note-status" aria-live="polite">
      <template v-if="error"
        ><span role="alert">{{ error }}</span
        ><button
          v-if="error.includes('Document is in trash')"
          @click="run(restore)"
        >
          {{ d("restore") }}
        </button>
        <button v-else-if="dirty" @click="run(flush)">
          {{ d("retry") }}</button><button v-else @click="error = ''">
          ×
        </button></template
      ><span v-else-if="hasContent">{{ d(dirty ? "saving" : "saved") }}</span>
    </footer>
    <DocumentShare ref="sharing" />
  </main>
</template>
