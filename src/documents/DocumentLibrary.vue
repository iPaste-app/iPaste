<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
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
  Keyboard,
  FileText,
  Pencil,
} from "lucide-vue-next";
import { docApi, type Entry, type Folder } from "./api";
import { d } from "./labels";
import { currentLocale } from "../i18n";
import DocumentShare from "./DocumentShare.vue";
import "./documents.css";
const scope = ref("all"),
  query = ref(""),
  folders = ref<Folder[]>([]),
  entries = ref<Entry[]>([]),
  error = ref(""),
  shortcut = ref(""),
  binding = ref(""),
  name = ref(""),
  dialog = ref<"add" | "rename" | "delete" | "shortcut" | null>(null),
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
const formatDate = (s: string) =>
  new Date(s).toLocaleString(currentLocale.value, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
let ticket = 0,
  timer: ReturnType<typeof setTimeout>,
  off: UnlistenFn | undefined;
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
  timer = setTimeout(() => void run(reload), 120);
}
watch([scope, query], () => {
  ticket++;
  later();
  menu.value = null;
});
onMounted(async () => {
  await run(async () => {
    off = await listen("documents-changed", later);
    await reload();
    shortcut.value = await docApi.shortcut();
  });
});
onUnmounted(() => {
  clearTimeout(timer);
  off?.();
});
function openDialog(kind: NonNullable<typeof dialog.value>) {
  error.value = "";
  name.value = kind === "rename" ? selectedFolder.value?.name || "" : "";
  binding.value = shortcut.value;
  dialog.value = kind;
}
async function submit() {
  if (dialog.value === "shortcut") {
    shortcut.value = await docApi.shortcut(binding.value.trim());
  } else if (dialog.value === "delete") {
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
  action: "rename" | "move" | "share" | "html" | "md" | "trash",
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
  else if (action === "trash") {
    await docApi.trash(row.id, scope.value !== "trash");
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
        ><button :title="shortcut" @click="openDialog('shortcut')">
          <Keyboard />{{ d("shortcut") }}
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
        <p v-if="!visible.length" class="docs-empty">{{ d("empty") }}</p>
      </div>
      <p v-if="error && !dialog" class="docs-error" role="alert">{{ error }}</p>
    </section>
    <div
      v-if="menu"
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
      ><button @click="run(() => act('trash'))">
        {{ d(scope === "trash" ? "restore" : "remove") }}
      </button>
    </div>
    <div v-if="dialog" class="note-overlay" @click.self="dialog = null">
      <form class="note-dialog" @submit.prevent="run(submit)">
        <label v-if="dialog === 'shortcut'"
          >{{ d("shortcut")
          }}<input autofocus v-model="binding" :placeholder="d('shortcutHint')"
        /></label>
        <p v-else-if="dialog === 'delete'">{{ d("folderDelete") }}</p>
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
    <DocumentShare ref="sharing" />
  </main>
</template>
