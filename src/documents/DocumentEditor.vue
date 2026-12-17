<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { useEditor, EditorContent } from "@tiptap/vue-3";
import { BubbleMenu } from "@tiptap/vue-3/menus";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  LibraryBig,
  Feather,
  Heading,
  ChevronDown,
  Palette,
  Pin,
  ArrowRightToLine,
  Plus,
  X,
  Share2,
  ImagePlus,
  MoreHorizontal,
  NotebookPen,
  FileCode2,
  FileText,
  Maximize2,
} from "lucide-vue-next";
import NoteActionMenu, { type NoteAction } from "./NoteActionMenu.vue";
import QuickLibraryDrawer from "./QuickLibraryDrawer.vue";
import DockBadge from "./DockBadge.vue";
import DockAppearancePicker from "./DockAppearancePicker.vue";
import { readAppearance } from "./dockAppearance";
import NoteTitle from "./NoteTitle.vue";
import NoteSaveStatus from "./NoteSaveStatus.vue";
import EditorScrollRail from "./EditorScrollRail.vue";

import { useWindowDrag } from "./useWindowDrag";
import { selectedBody } from "./selection";
import { headingLevels } from "./headingLevels";
import { editorTools } from "./editorTools";
import { importImages } from "./images";
import { extensions } from "./schema";
import type { OpenRequest } from "./api";
import { d } from "./labels";
import { useNoteSession } from "./useNoteSession";
import { useDock } from "./useDock";
import DocumentShare from "./DocumentShare.vue";
import ShortcutBindingDialog from "../components/ShortcutBindingDialog.vue";
import "./documents.css";
const titleControl = ref<InstanceType<typeof NoteTitle>>();
const writing = ref<HTMLElement>();
const page = ref<HTMLElement>();
const moveOnOpen = ref(false);
const win = getCurrentWindow(),
  pin = ref(true),
  picker = ref<HTMLInputElement>(),
  sharing = ref<InstanceType<typeof DocumentShare>>(),
  formatOpen = ref(false),
  headingOpen = ref(false),
  moreOpen = ref(false);
let imageWrites = Promise.resolve();
const drawerOpen = ref(false);
const shortcutOpen = ref(false);
const libraryTrigger = ref<HTMLButtonElement>();
const closeDrawer = () => {
  drawerOpen.value = false;
  moveOnOpen.value = false;
};
function dismissDrawer() {
  closeDrawer();
  libraryTrigger.value?.focus();
}
function outsideDrawer(event: PointerEvent) {
  if (
    drawerOpen.value &&
    !(event.target as Element).closest("#note-library-drawer, .library-trigger")
  )
    closeDrawer();
}
const pickerOpen = ref(false),
  appearance = ref(
    readAppearance(localStorage.getItem("ipaste.dockAppearance")),
  );
watch(appearance, (v) =>
  localStorage.setItem("ipaste.dockAppearance", JSON.stringify(v)),
);
const dock = useDock(closeDrawer);
async function maximize() {
  closeDrawer();
  await win.toggleMaximize();
}

const drag = useWindowDrag({
  edge: () => (dock.collapsed.value ? dock.edge.value : null),
  release: () => dock.collapse(false),
  report: (e) => report(e),
});
async function reopen() {
  await dock.expand();
  await nextTick();
  editor.value?.commands.focus();
}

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
      if (e.key === "Escape" && formatOpen.value) {
        formatOpen.value = false;
        return true;
      }
      if (
        e.key === "/" &&
        !e.isComposing &&
        editor.value?.state.selection.$from.parent.content.size === 0
      ) {
        formatOpen.value = true;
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
  moveNote,
  folders,
  dirty,
  savedRevision,
  busy,
  error,
  report,
  content,
  touch,
  flush,
  hide,
  fresh,
  restore,
  saveCopy,
  hasContent,
  current,
  open,
} = useNoteSession(
  () => editor.value,
  async (focus) => {
    shortcutOpen.value = false;
    closeDrawer();
    if (dock.collapsed.value) await dock.expand();
    if (focus === "folder") {
      await nextTick();
      moveOnOpen.value = true;
      drawerOpen.value = true;
    } else if (focus === "title") {
      await nextTick();
      await titleControl.value?.rename();
    }
  },
  () => imageWrites,
  () => {
    shortcutOpen.value = false;
    closeDrawer();
  },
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
const fallbackTitle = computed(
  () =>
    editor.value?.getText().trim().split("\n")[0]?.slice(0, 72) ||
    d("untitled"),
);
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
  await imageWrites;
  const { exportNote } = await import("./export");
  await exportNote(content(), format);
}
async function openDrawerNote(request: OpenRequest) {
  closeDrawer();
  await open(request);
}
const actions = computed<NoteAction[]>(() => [
  { label: d("new"), icon: Plus, run: fresh },
  { label: d("shortcut"), icon: NotebookPen, run: () => { shortcutOpen.value = true; } },
  {
    label: d("appearance"),
    icon: Palette,
    run: () => {
      pickerOpen.value = true;
    },
  },
  {
    label: d("share"),
    icon: Share2,
    divider: true,
    disabled: !hasContent.value,
    run: () => run(() => share()),
  },
  ...(["html", "md"] as const).map((f) => ({
    label: d("download") + " " + (f === "html" ? "HTML" : "Markdown"),
    icon: f === "html" ? FileCode2 : FileText,
    disabled: !hasContent.value,
    run: () => run(() => download(f)),
  })),
  {
    label: d("resize"),
    icon: Maximize2,
    divider: true,
    run: () => run(maximize),
  },
]);
const headingActions = computed<NoteAction[]>(() => [
  {
    label: d("text"),
    checked: editor.value?.isActive("paragraph") ?? false,
    run: () => editor.value?.chain().focus().setParagraph().run(),
  },
  ...headingLevels.map((level) => ({
    label: "H" + level,
    checked: editor.value?.isActive("heading", { level }) ?? false,
    run: () => editor.value?.chain().focus().setHeading({ level }).run(),
  })),
]);
const formats = computed<NoteAction[]>(() => [
  ...tools.map((t) => ({ label: d(t.key), icon: t.icon, run: t.apply })),
  ...headingActions.value.map(({ label, run }) => ({ label, run })),
]);
async function togglePin() {
  await win.setAlwaysOnTop(!pin.value);
  pin.value = !pin.value;
}
function closeShortcut(e: KeyboardEvent) {
  if (shortcutOpen.value) return;
  if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.isComposing || e.key.toLowerCase() !== "w") return;
  e.preventDefault();
  e.stopPropagation();
  if (!e.repeat) void hide();
}
onMounted(() => {
  window.addEventListener("keydown", closeShortcut, true);
  void win
    .isAlwaysOnTop()
    .then((v) => (pin.value = v))
    .catch(report);
});
onUnmounted(() => window.removeEventListener("keydown", closeShortcut, true));
</script>
<template>
  <button
    v-if="dock.collapsed.value"
    class="note-tab"
    :class="dock.edge.value"
    :title="d('tabHint')"
    :aria-label="d('expand')"
    @pointerdown.prevent="drag.start"
    @click="
      (e) => {
        if (!e.detail || !drag.wasDrag()) run(reopen);
      }
    "
  >
    <DockBadge v-bind="appearance" />
  </button>
  <main
    v-show="!dock.collapsed.value"
    class="note-window"
    @pointerdown.capture="outsideDrawer"
    @keydown.ctrl.s.prevent="run(flush)"
    @keydown.meta.s.prevent="run(flush)"
  >
    <header class="note-chrome top-bar-actions">
      <button
        ref="libraryTrigger"
        class="library-trigger icon-button"
        :class="{ 'icon-button-selected': drawerOpen }"
        :aria-label="d('library')"
        :title="d('library')"
        aria-controls="note-library-drawer"
        :aria-expanded="drawerOpen"
        @click="drawerOpen = !drawerOpen"
      >
        <LibraryBig />
      </button>
      <NoteTitle
        ref="titleControl"
        :key="current.id"
        v-model="title"
        :fallback="fallbackTitle"
        :busy="busy"
        @update:model-value="touch"
        @drag="drag.start"
        @finish="editor?.commands.focus()"
      />

      <button
        class="icon-button"
        :class="{ 'icon-button-selected': pin }"
        :title="d(pin ? 'unpin' : 'pin')"
        :aria-pressed="pin"
        @click="run(togglePin)"
      >
        <Pin />
      </button>
      <button class="icon-button" :title="d('dockTab')" @click="run(() => dock.collapse())">
        <ArrowRightToLine />
      </button>
      <NoteActionMenu v-model="moreOpen" trigger-class="icon-button" :label="d('more')" :actions="actions"
        ><MoreHorizontal
      /></NoteActionMenu>
      <button class="icon-button" :title="d('close')" aria-keyshortcuts="Control+W Meta+W" @click="hide"><X /></button>
    </header>
    <div class="note-workspace">
      <QuickLibraryDrawer
        v-if="drawerOpen"
        :current-id="current.id"
        :folders="folders"
        :current-folder="folder"
        :move-on-open="moveOnOpen"
        :move-note="moveNote"
        :flush="flush"
        @open="(r) => run(() => openDrawerNote(r))"
        @error="report"
        @close="dismissDrawer"
      />
      <section ref="page" class="note-page" :inert="busy">
        <div class="note-toolbar" role="group" :aria-label="d('format')">
          <NoteActionMenu
            v-model="formatOpen"
            contextual
            align-start
            :label="d('format')"
            :actions="formats"
            @escape="editor?.commands.focus()"
          />
          <NoteActionMenu
            v-model="headingOpen"
            class="heading-menu"
            align-start
            :label="d('heading')"
            :actions="headingActions"
            @escape="editor?.commands.focus()"
          >
            <Heading /><ChevronDown class="heading-caret" />
          </NoteActionMenu>
          <button
            v-for="tool in tools"
            :key="tool.key"
            :title="d(tool.key)"
            :aria-pressed="editor?.isActive(tool.mark)"
            @mousedown.prevent
            @click="tool.apply"
          >
            <component :is="tool.icon" />
          </button>
          <button
            :title="d('image')"
            @mousedown.prevent
            @click="picker?.click()"
          >
            <ImagePlus />
          </button>
        </div>
        <div class="note-canvas">
          <Feather class="writing-mark" aria-hidden="true" :stroke-width="1" />
          <div
            ref="writing"
            class="note-writing"
            :data-placeholder="editor?.isEmpty ? d('body') : ''"
            @click.self="editor?.commands.focus('end')"
          >
            <EditorContent :editor="editor" />
          </div>
          <EditorScrollRail v-if="writing" :viewport="writing" />
        </div>
        <BubbleMenu
          v-if="editor && page && writing"
          :editor="editor"
          :append-to="page"
          :resize-delay="0"
          :options="{ scrollTarget: writing, flip: { boundary: writing }, shift: { boundary: writing, padding: 4 }, hide: { boundary: writing } }"
          class="note-bubble"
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
      <NoteSaveStatus
        :key="current.id"
        :saved-revision="savedRevision"
        :error="error"
        :dirty="dirty"
        @restore="run(restore)"
        @save-copy="saveCopy"
        @retry="run(flush)"
        @dismiss="error = ''"
      />
    </div>
    <input
      ref="picker"
      type="file"
      accept="image/png,image/jpeg,image/webp,image/gif"
      multiple
      hidden
      @change="insert(Array.from(picker?.files || []))"
    />

    <DockAppearancePicker
      v-if="pickerOpen"
      v-model="appearance"
      @close="pickerOpen = false"
    />
    <DocumentShare ref="sharing" />
  </main>
  <ShortcutBindingDialog v-if="shortcutOpen" target="document" @close="shortcutOpen = false" />
</template>
