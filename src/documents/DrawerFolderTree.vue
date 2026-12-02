<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  ChevronRight,
  FileText,
  FolderClosed,
  FolderOpen,
  MoreHorizontal,
} from "lucide-vue-next";
import type { Entry, Folder } from "./api";
import { groupDocuments } from "./folderTree";
import { d } from "./labels";

const props = defineProps<{
  folders: Folder[];
  entries: Entry[];
  query: string;
  currentId: string;
  menuId?: string;
}>();
const selected = defineModel<string | null>({ required: true });
const emit = defineEmits<{
  open: [Entry];
  menu: [Entry, HTMLElement];
  scroll: [];
}>();
const branches = computed(() =>
  groupDocuments(
    props.folders,
    props.entries,
    d("unfiled"),
    !!props.query.trim(),
  ),
);
const collapsed = ref(new Set<string | null>()),
  searchCollapsed = ref(new Set<string | null>());
const hidden = computed(() =>
  props.query.trim() ? searchCollapsed.value : collapsed.value,
);
const currentAction = ref<HTMLButtonElement>();
watch(
  () => props.query,
  () => searchCollapsed.value.clear(),
);
function toggle(id: string | null) {
  selected.value = id;
  if (hidden.value.has(id)) hidden.value.delete(id);
  else hidden.value.add(id);
}
function expand(id: string | null) {
  hidden.value.delete(id);
}
async function revealCurrent() {
  const group = branches.value.find((b) =>
    b.entries.some((e) => e.id === props.currentId),
  );
  if (!group) return;
  expand(group.id);
  await nextTick();
  currentAction.value?.scrollIntoView({ block: "nearest" });
  await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  return currentAction.value;
}
defineExpose({ expand, revealCurrent });
</script>
<template>
  <ul
    class="folder-tree doc-scroll"
    :aria-label="d('folder')"
    @scroll="emit('scroll')"
  >
    <li v-for="branch in branches" :key="branch.id ?? ''">
      <button
        class="branch"
        :class="{ chosen: branch.id === selected }"
        :title="branch.name"
        :aria-expanded="branch.entries.length ? !hidden.has(branch.id) : undefined"
        @click="branch.entries.length ? toggle(branch.id) : selected = branch.id"
      >
        <ChevronRight class="caret" :class="{ invisible: !branch.entries.length }" /><component
          :is="!branch.entries.length || hidden.has(branch.id) ? FolderClosed : FolderOpen"
        />
        <span>{{ branch.name }}</span>
      </button>
      <ul v-if="branch.entries.length && !hidden.has(branch.id)" class="leaves">
        <li
          v-for="row in branch.entries"
          :key="row.id"
          class="doc-row"
          :class="{ current: row.id === currentId, 'menu-open': menuId === row.id }"
        >
          <button
            class="leaf"
            :title="row.title || d('untitled')"
            :aria-current="row.id === currentId ? 'page' : undefined"
            @click="emit('open', row)"
          >
            <FileText /><span>{{ row.title || d("untitled") }}</span>
          </button>
          <button
            :ref="
              (el) => {
                if (row.id === currentId)
                  currentAction = el as HTMLButtonElement | undefined;
              }
            "
            class="row-more"
            :title="d('more')"
            :aria-label="d('more') + ' · ' + (row.title || d('untitled'))"
            :aria-expanded="menuId === row.id"
            aria-haspopup="menu"
            @click="emit('menu', row, $event.currentTarget as HTMLElement)"
          >
            <MoreHorizontal />
          </button>
        </li>
      </ul>
    </li>
    <li v-if="!branches.length && query.trim()" class="empty" role="status">{{ d("noMatches") }}</li>
  </ul>
</template>
<style scoped>
.folder-tree {
  min-height: 0;
  flex: 1;
  overflow: auto;
  list-style: none;
  padding: 0;
  margin: 0;
}
.folder-tree .branch,
.folder-tree .leaf {
  justify-content: flex-start;
  min-width: 0;
  text-align: start;
}
.branch {
  width: 100%;
}
.branch.chosen {
  color: var(--ink);
}
.branch .caret {
  width: 12px;
}
.branch[aria-expanded="true"] .caret {
  transform: rotate(90deg);
}
.leaves {
  display: grid;
  gap: 3px;
  list-style: none;
  margin: 2px 1px 6px 14px;
  padding-inline-start: 8px;
  border-left: 1px solid var(--line);
}
.doc-row {
  display: flex;
  align-items: center;
  padding: 1px 3px 1px 0;
  border-radius: 8px;
}
.doc-row:is(:hover, :focus-within, .menu-open) {
  background: var(--field);
}
.folder-tree .doc-row > button:hover {
  background: transparent;
}
.folder-tree .doc-row > button:focus-visible {
  outline-offset: -2px;
}
.doc-row .row-more {
  color: var(--muted);
}
.doc-row:is(:hover, :focus-within, .current, .menu-open) .row-more {
  color: inherit;
}
.leaf {
  flex: 1;
}
.leaf svg {
  width: 14px;
  color: var(--muted);
}
.branch span,
.leaf span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.doc-row.current {
  color: var(--ink);
  background: var(--theme-accent-selected);
}
.empty {
  color: var(--muted);
  padding: 14px 8px;
  font-size: 12px;
}
</style>
