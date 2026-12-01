<script setup lang="ts">
import {
  computed,
  nextTick,
  onMounted,
  onUnmounted,
  ref,
  shallowRef,
  watch,
} from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  Search,
  Check,
  FilePlus2,
  MoreHorizontal,
  FolderPlus,
  FolderInput,
  X,
  ArrowUpRight,
} from "lucide-vue-next";
import { docApi, type Folder, type Entry, type OpenRequest } from "./api";
import DrawerRowPopup, { type DrawerTarget } from "./DrawerRowPopup.vue";
import FolderMenu from "./FolderMenu.vue";
import { d } from "./labels";
const props = defineProps<{
  currentId: string;
  currentTitle: string;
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
  scope = ref<string | null>("*"),
  entries = ref<Entry[]>([]),
  moveButton = ref<HTMLButtonElement>(),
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
const rows = computed(() =>
  entries.value.filter(
    (e) => scope.value === "*" || (e.folder ?? null) === scope.value,
  ),
);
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
  rows,
  () => {
    if (menu.value && !menu.value.anchor.isConnected) menu.value = undefined;
  },
  { flush: "post" },
);
watch(
  () => props.folders,
  (fs) => {
    if (
      scope.value &&
      scope.value !== "*" &&
      !fs.some((f) => f.id === scope.value)
    )
      scope.value = "*";
  },
);
onMounted(async () => {
  if (props.moveOnOpen) moveCurrent();
  else searchInput.value?.focus();
  try {
    const stop = await listen("documents-changed", later);
    if (disposed) {
      stop();
      return;
    }
    off = stop;
    await reload();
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
    scope.value = f?.id ?? "*";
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
function moveCurrent() {
  if (moveButton.value)
    toggleMenu(
      {
        id: props.currentId,
        title: props.currentTitle,
        folder: props.currentFolder,
      },
      moveButton.value,
      true,
    );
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
      <label class="drawer-search">
        <Search /><input
          ref="searchInput"
          v-model="query"
          :aria-label="d('search')"
          :placeholder="d('search')"
        />
      </label>
      <button ref="moveButton" :title="d('moveCurrent')" @click="moveCurrent">
        <FolderInput />
      </button>
      <button
        :title="d('fullLibrary')"
        @click="docApi.openLibrary().catch((e) => emit('error', e))"
      >
        <ArrowUpRight />
      </button>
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
      <FolderMenu v-model="scope" :folders="folders" include-all />
      <button
        :title="d('new')"
        @click="
          emit('open', { fresh: true, folder: scope === '*' ? null : scope })
        "
      >
        <FilePlus2 />
      </button>
      <button ref="addButton" :title="d('addFolder')" @click="startFolder">
        <FolderPlus />
      </button>
    </div>
    <ul class="doc-scroll" @scroll="menu = undefined">
      <li
        v-for="row in rows"
        :key="row.id"
        :class="{ selected: row.id === currentId }"
      >
        <div>
          <button
            class="row-title"
            :aria-current="row.id === currentId ? 'page' : undefined"
            :title="row.title || d('untitled')"
            @click="open(row)"
          >
            {{ row.title || d("untitled") }}</button><button
            :aria-label="d('more') + ' · ' + (row.title || d('untitled'))"
            :aria-expanded="menu?.target.id === row.id && !menu.moving"
            aria-haspopup="menu"
            @click="toggleMenu(row, $event.currentTarget as HTMLElement)"
          >
            <MoreHorizontal />
          </button>
        </div>
      </li>
      <li v-if="!rows.length" class="drawer-empty">{{ d("empty") }}</li>
    </ul>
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
.drawer-search,
li > div {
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
.drawer-filter .folder-menu {
  min-width: 0;
  flex: 1;
}
.folder-create button {
  flex: none;
  padding: 4px;
}
.folder-create button[type="submit"] {
  color: var(--ink);
}
.quick-library ul {
  list-style: none;
  overflow: auto;
  flex: 1;
  min-height: 0;
  margin: 0;
  padding: 0;
}
.quick-library li {
  border-radius: 6px;
}
.quick-library li.selected {
  background: #eaf3ef;
  color: var(--ink);
}
.quick-library .row-title {
  display: block;
  flex: 1;
  text-align: left;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.drawer-empty {
  text-align: center;
  padding: 8px 4px;
  color: var(--muted);
}
</style>
