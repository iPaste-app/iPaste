<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  Search,
  Check,
  FilePlus2,
  FolderPlus,
  X,
  PanelsTopLeft,
} from "lucide-vue-next";
import { docApi, type Folder, type Entry, type OpenRequest } from "./api";
import DrawerRowPopup, { type DrawerTarget } from "./DrawerRowPopup.vue";
import DrawerFolderTree from "./DrawerFolderTree.vue";
import { d } from "./labels";
const props = defineProps<{
  currentId: string;
  currentFolder: string | null;
  moveOnOpen: boolean;
  moveNote: (id: string, folder: string | null) => Promise<void>;
  folders: Folder[];
  flush: () => Promise<void>;
}>();
const emit = defineEmits<{
  open: [OpenRequest];
  close: [];
  error: [unknown];
}>();
const query = ref(""),
  selectedFolder = ref<string | null>(props.currentFolder),
  entries = ref<Entry[]>([]),
  tree = ref<InstanceType<typeof DrawerFolderTree>>(),
  menu = shallowRef<{
    target: DrawerTarget;
    anchor: HTMLElement;
    moving: boolean;
  }>(),
  creating = ref(false),
  saving = ref(false),
  addButton = ref<HTMLButtonElement>(),
  name = ref(""),
  folderName = ref<HTMLInputElement>(),
  searchInput = ref<HTMLInputElement>();
let token = 0,
  timer: ReturnType<typeof setTimeout>,
  off: UnlistenFn | undefined,
  disposed = false;
async function reload() {
  const id = ++token;
  try {
    const r = await docApi.list(query.value.trim(), false);
    if (!disposed && id === token) entries.value = r;
  } catch (err) {
    if (!disposed && id === token) emit("error", err);
  }
}
function later() {
  token++;
  clearTimeout(timer);
  timer = setTimeout(() => void reload(), 100);
}
watch(query, later);
watch(
  entries,
  () => {
    if (menu.value && !menu.value.anchor.isConnected) menu.value = undefined;
  },
  { flush: "post" },
);
watch(
  () => props.folders,
  (fs) => {
    if (selectedFolder.value && !fs.some((f) => f.id === selectedFolder.value))
      selectedFolder.value = null;
  },
);
onMounted(async () => {
  searchInput.value?.focus();
  try {
    const stop = await listen("documents-changed", later);
    if (disposed) {
      stop();
      return;
    }
    off = stop;
    await reload();
    if (props.moveOnOpen && !disposed) {
      await nextTick();
      const anchor = await tree.value?.revealCurrent();
      const row = entries.value.find((e) => e.id === props.currentId);
      if (anchor?.isConnected && row) toggleMenu(row, anchor, true);
    }
  } catch (e) {
    emit("error", e);
  }
});
onUnmounted(() => {
  disposed = true;
  off?.();
  clearTimeout(timer);
});
function startFolder() {
  name.value = "";
  creating.value = true;
  nextTick(() => folderName.value?.focus());
}
function cancelFolder() {
  creating.value = false;
  nextTick(() => addButton.value?.focus());
}
async function addFolder() {
  const n = name.value.trim();
  if (!n || saving.value) return;
  saving.value = true;
  try {
    await docApi.folder(null, n);
    const f = (await docApi.folders()).find((f) => f.name === n);
    query.value = "";
    selectedFolder.value = f?.id ?? null;
    await nextTick();
    tree.value?.expand(selectedFolder.value);
    name.value = "";
    cancelFolder();
  } catch (err) {
    emit("error", err);
  } finally {
    saving.value = false;
  }
}
async function trash(id: string) {
  await props.flush();
  await docApi.trash(id, true);
  await reload();
}
function open(row: DrawerTarget, focus?: OpenRequest["focus"]) {
  menu.value = undefined;
  emit("open", { fresh: false, id: row.id, focus });
}
function toggleMenu(target: DrawerTarget, anchor: HTMLElement, moving = false) {
  menu.value =
    menu.value?.anchor === anchor ? undefined : { target, anchor, moving };
}
</script>
<template>
  <aside
    id="note-library-drawer"
    class="quick-library"
    :aria-label="d('library')"
    @keydown.esc.stop="emit('close')"
  >
    <header>
      <button
        :title="d('fullLibrary')"
        :aria-label="d('fullLibrary')"
        @click="docApi.openLibrary().catch((e) => emit('error', e))"
      >
        <PanelsTopLeft />
      </button>
      <label class="drawer-search">
        <Search /><input
          ref="searchInput"
          v-model="query"
          :aria-label="d('search')"
          :placeholder="d('search')"
        />
      </label>
    </header>
    <form
      v-if="creating"
      class="folder-create"
      @submit.prevent="addFolder"
      @keydown.esc.stop="cancelFolder"
    >
      <input
        ref="folderName"
        v-model="name"
        :placeholder="d('folderName')"
        :aria-label="d('folderName')"
        maxlength="120"
        required
      />
      <button type="submit" :disabled="!name.trim() || saving" :title="d('ok')">
        <Check />
      </button>
      <button type="button" :title="d('cancel')" @click="cancelFolder">
        <X />
      </button>
    </form>
    <div v-else class="drawer-filter">
      <span class="tree-label">{{ d("folder") }}</span>
      <button
        :title="d('new')"
        @click="emit('open', { fresh: true, folder: selectedFolder })"
      >
        <FilePlus2 />
      </button>
      <button ref="addButton" :title="d('addFolder')" @click="startFolder">
        <FolderPlus />
      </button>
    </div>
    <DrawerFolderTree
      ref="tree"
      v-model="selectedFolder"
      :folders="folders"
      :entries="entries"
      :current-id="currentId"
      :query="query"
      :menu-id="menu?.target.id"
      @open="open"
      @menu="toggleMenu"
      @scroll="menu = undefined"
    />
    <DrawerRowPopup
      v-if="menu"
      :key="menu.target.id + ':' + menu.moving"
      :target="menu.target"
      :anchor="menu.anchor"
      :start-moving="menu.moving"
      :folders="folders"
      :move-note="moveNote"
      :trash="trash"
      @rename="open(menu.target, 'title')"
      @error="emit('error', $event)"
      @close="menu = undefined"
    />
  </aside>
</template>
<style scoped>
.quick-library {
  position: absolute;
  inset: 6px auto auto 8px;
  z-index: 2;
  width: min(294px, calc(100% - 16px));
  height: min(390px, calc(100% - 12px));
  display: flex;
  flex-direction: column;
  padding: 7px;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 12px;
  box-shadow:
    0 10px 26px #21332d1f,
    0 2px 6px #21332d0c;
}
.quick-library header,
.drawer-filter,
.folder-create,
.drawer-search {
  display: flex;
  align-items: center;
  gap: 3px;
}
.quick-library header {
  gap: 4px;
}
.drawer-search,
.folder-create {
  border-radius: 7px;
  background: var(--field);
  padding: 3px 7px;
}
.drawer-search {
  flex: 1;
  min-width: 0;
  color: var(--muted);
}
.drawer-search:focus-within,
.folder-create:focus-within {
  background: var(--field-focus);
}
.quick-library input {
  flex: 1;
  width: 0;
  min-width: 0;
  padding: 4px 0;
  font: inherit;
  font-size: 12px;
  border: 0;
  background: transparent;
}
.quick-library button {
  white-space: nowrap;
}
.drawer-filter,
.folder-create {
  flex: none;
  margin: 6px 0;
  min-height: 30px;
  justify-content: space-between;
}
.tree-label {
  flex: 1;
  padding-left: 8px;
  color: var(--muted);
  font-size: 12px;
}
.folder-create button {
  flex: none;
  padding: 4px;
}
.folder-create button[type="submit"] {
  color: var(--ink);
}
</style>
