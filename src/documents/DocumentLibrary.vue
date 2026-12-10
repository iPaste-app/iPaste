<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  Folder as FolderIcon,
  FolderOpen,
  Files,
  Trash2,
  FolderPlus,
  Plus,
  Search,
  MoreHorizontal,
  NotebookPen,
  FileText,
  Pencil,
} from "lucide-vue-next";
import { docApi, type Entry, type Folder } from "./api";
import { d } from "./labels";
import { currentLocale } from "../i18n";
import DocumentDeleteItem from "./DocumentDeleteItem.vue";
import ShortcutBindingDialog from "../components/ShortcutBindingDialog.vue";
import { desktopPlatform } from "../lib/platform";
import DocumentShare from "./DocumentShare.vue";
import "./documents.css";
const scope = ref("all"),
  query = ref(""),
  folders = ref<Folder[]>([]),
  entries = ref<Entry[]>([]),
  error = ref(""),
  name = ref(""),
  dialog = ref<"add" | "rename" | "delete" | null>(null),
  menu = ref<{ row: Entry; x: number; y: number } | null>(null),
  sharing = ref<InstanceType<typeof DocumentShare>>();
const selectedFolder = computed(() =>
    folders.value.find((f) => f.id === scope.value),
  ),
  visible = computed(() =>
    entries.value.filter(
      (e) =>
        scope.value === "all" ||
        scope.value === "trash" ||
        (e.folder ?? "unfiled") === scope.value,
    ),
  );
const dateFormatter = computed(() =>
  new Intl.DateTimeFormat(currentLocale.value, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }),
);
const formatDate = (s: string) => dateFormatter.value.format(new Date(s));
let ticket = 0,
  timer: ReturnType<typeof setTimeout>,
  off: UnlistenFn | undefined,
  offClose: UnlistenFn | undefined;
const shareKey = ref(0);
const shortcutOpen = ref(false);
const { isWayland } = desktopPlatform();
let refreshOnShow = false;
async function run(fn: () => Promise<unknown>) {
  try {
    error.value = "";
    await fn();
  } catch (e) {
    error.value = String(e);
  }
}
async function reload() {
  const seq = ++ticket;
  const [list, dirs] = await Promise.all([
    docApi.list(query.value.trim(), scope.value === "trash"),
    docApi.folders(),
  ]);
  if (seq !== ticket) return;
  entries.value = list;
  folders.value = dirs;
}
function later() {
  clearTimeout(timer);
  if (document.hidden) {
    refreshOnShow = true;
    return;
  }
  timer = setTimeout(() => void run(reload), 120);
}
function onVisibility() {
  if (!document.hidden && refreshOnShow) {
    refreshOnShow = false;
    void run(reload);
  }
}
watch([scope, query], ([next], [previous]) => {
  if ((next === "trash") !== (previous === "trash")) entries.value = [];
  ticket++;
  later();
  menu.value = null;
});
onMounted(async () => {
  document.addEventListener("visibilitychange", onVisibility);
  await run(async () => {
    const win = getCurrentWindow();
    offClose = await win.onCloseRequested(async event => {
      event.preventDefault();
      menu.value = null;
      dialog.value = null;
      shortcutOpen.value = false;
      shareKey.value++;
      await win.hide();
    });
    off = await listen("documents-changed", later);
    await reload();
  });
});
onUnmounted(() => {
  document.removeEventListener("visibilitychange", onVisibility);
  clearTimeout(timer);
  off?.();
  offClose?.();
});
function openDialog(kind: NonNullable<typeof dialog.value>) {
  error.value = "";
  name.value = kind === "rename" ? selectedFolder.value?.name || "" : "";
  dialog.value = kind;
}
async function submit() {
  if (dialog.value === "delete") {
    await docApi.folder(scope.value, null);
    scope.value = "all";
  } else {
    await docApi.folder(
      dialog.value === "rename" ? scope.value : null,
      name.value,
    );
    await reload();
  }
  dialog.value = null;
}
function actions(e: MouseEvent, row: Entry) {
  menu.value = {
    row,
    x: Math.max(4, Math.min(e.clientX, innerWidth - 168)),
    y: Math.max(4, Math.min(e.clientY, innerHeight - 220)),
  };
}
async function act(
  action: "rename" | "move" | "share" | "html" | "md" | "trash" | "restore" | "purge",
) {
  const row = menu.value?.row;
  menu.value = null;
  if (!row) return;
  if (action === "rename" || action === "move")
    await docApi.open({
      id: row.id,
      fresh: false,
      focus: action === "rename" ? "title" : "folder",
    });
  else if (action === "trash" || action === "restore" || action === "purge") {
    if (action === "purge") await docApi.purge(row.id);
    else await docApi.trash(row.id, action === "trash");
    await reload();
  } else if (action === "share")
    await sharing.value?.open({ documentId: row.id });
  else {
    const { exportNote } = await import("./export");
    await exportNote(await docApi.load(row.id), action);
  }
}
</script>
<template>
  <main
    class="docs-library"
    @keydown.esc="
      menu = null;
      dialog = null;
    "
    @click="menu = null"
  >
    <aside class="docs-rail">
      <nav>
        <button
          v-for="item in [
            { id: 'all', label: d('all'), icon: Files },
            { id: 'unfiled', label: d('unfiled'), icon: FolderOpen },
          ]"
          :key="item.id"
          :class="{ active: scope === item.id }"
          @click="scope = item.id"
        >
          <component :is="item.icon" />{{ item.label }}
        </button>
      </nav>
      <div class="docs-folder-head">
        <span>{{ d("folder") }}</span><button
          :title="d('addFolder')"
          @click="openDialog('add')"
        >
          <FolderPlus />
        </button>
      </div>
      <nav class="folder-list doc-scroll">
        <button
          v-for="f in folders"
          :key="f.id"
          :class="{ active: scope === f.id }"
          @click="scope = f.id"
        >
          <FolderIcon /><span>{{ f.name }}</span>
        </button>
      </nav>
      <nav>
        <button :class="{ active: scope === 'trash' }" @click="scope = 'trash'">
          <Trash2 />{{ d("trash") }}</button
        ><button v-if="!isWayland" type="button" aria-haspopup="dialog" @click="shortcutOpen = true">
          <NotebookPen />{{ d("shortcut") }}
        </button>
      </nav>
    </aside>
    <section class="docs-main">
      <header>
        <label class="docs-search"
          ><Search /><input
            v-model="query"
            :placeholder="d('search')"
            :aria-label="d('search')" /></label
        ><button
          v-if="selectedFolder"
          :title="d('rename')"
          @click="openDialog('rename')"
        >
          <Pencil /></button
        ><button
          v-if="selectedFolder"
          :title="d('remove')"
          @click="openDialog('delete')"
        >
          <Trash2 /></button
        ><button
          class="primary"
          @click="
            run(() =>
              docApi.open({ fresh: true, folder: selectedFolder?.id ?? null }),
            )
          "
        >
          <Plus />{{ d("new") }}
        </button>
      </header>
      <div class="docs-scroll doc-scroll">
        <table>
          <thead>
            <tr>
              <th>{{ d("title") }}</th>
              <th>{{ d("created") }}</th>
              <th>{{ d("updated") }}</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="row in visible"
              :key="row.id"
              @contextmenu.prevent.stop="actions($event, row)"
              @dblclick="
                scope !== 'trash' &&
                run(() => docApi.open({ id: row.id, fresh: false }))
              "
            >
              <td>
                <button
                  class="doc-link"
                  :disabled="scope === 'trash'"
                  @click="run(() => docApi.open({ id: row.id, fresh: false }))"
                >
                  <FileText /><span>{{ row.title || d("untitled") }}</span>
                </button>
              </td>
              <td :title="formatDate(row.created)">
                {{ formatDate(row.created) }}
              </td>
              <td :title="formatDate(row.updated)">
                {{ formatDate(row.updated) }}
              </td>
              <td>
                <button
                  :aria-label="`${d('choose')} · ${row.title}`"
                  @click.stop="actions($event, row)"
                >
                  <MoreHorizontal />
                </button>
              </td>
            </tr>
          </tbody>
        </table>
        <p v-if="!visible.length" class="docs-empty">{{ d(query.trim() ? "noMatches" : scope === "trash" ? "emptyTrash" : "empty") }}</p>
      </div>
      <p v-if="error && !dialog" class="docs-error" role="alert">{{ error }}</p>
    </section>
    <div
      v-if="menu"
      :key="menu.row.id"
      class="docs-actions"
      :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"
    >
      <template v-if="scope !== 'trash'"
        ><button @click="run(() => act('rename'))">{{ d("rename") }}</button
        ><button @click="run(() => act('move'))">{{ d("move") }}</button
        ><button @click="run(() => act('share'))">{{ d("share") }}</button
        ><button @click="run(() => act('html'))">
          {{ d("download") }} HTML</button
        ><button @click="run(() => act('md'))">
          {{ d("download") }} Markdown
        </button></template
      >
      <button v-else @click="run(() => act('restore'))">{{ d("restore") }}</button>
      <div class="context-menu-separator"></div>
      <DocumentDeleteItem :permanent="scope === 'trash'"
        @confirm="run(() => act(scope === 'trash' ? 'purge' : 'trash'))" />
    </div>
    <div v-if="dialog" class="note-overlay" @click.self="dialog = null">
      <form class="note-dialog" @submit.prevent="run(submit)">
        <p v-if="dialog === 'delete'">{{ d("folderDelete") }}</p>
        <label v-else
          >{{ d("folderName")
          }}<input autofocus v-model="name" required maxlength="120"
        /></label>
        <p v-if="error" class="docs-error" role="alert">{{ error }}</p>
        <footer>
          <button type="button" @click="dialog = null">
            {{ d("cancel") }}</button><button class="primary">
            {{ d(dialog === "delete" ? "remove" : "ok") }}
          </button>
        </footer>
      </form>
    </div>
    <DocumentShare :key="shareKey" ref="sharing" />
  </main>
  <ShortcutBindingDialog v-if="shortcutOpen" target="document" @close="shortcutOpen = false" />
</template>
