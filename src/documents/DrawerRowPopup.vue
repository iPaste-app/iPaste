<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { Check, FolderInput, Pencil, Trash2, Undo2 } from "lucide-vue-next";
import type { Entry, Folder } from "./api";
import { leftPopupPosition } from "./popupPosition";
import { d } from "./labels";

export type DrawerTarget = Pick<Entry, "id" | "title" | "folder">;
const props = defineProps<{
  target: DrawerTarget;
  anchor: HTMLElement;
  folders: Folder[];
  startMoving: boolean;
  moveNote: (id: string, folder: string | null) => Promise<void>;
  trash: (id: string) => Promise<void>;
}>();
const emit = defineEmits<{ close: []; rename: []; error: [unknown] }>();
const stage = ref<"actions" | "folders" | "delete">(
  props.startMoving ? "folders" : "actions",
);
const root = ref<HTMLElement>();
const position = ref({ left: "8px", top: "8px" });
const pending = ref(false);
const options = computed(() => [
  { id: null, name: d("unfiled") },
  ...props.folders,
]);
function place() {
  const panel = root.value,
    drawer = panel?.parentElement;
  if (!panel || !drawer) return;
  const bounds = drawer.getBoundingClientRect(),
    anchor = props.anchor.getBoundingClientRect();
  const { left, top } = leftPopupPosition(
    { left: anchor.left - bounds.left, top: anchor.top - bounds.top },
    { width: drawer.clientWidth, height: drawer.clientHeight },
    { width: panel.offsetWidth, height: panel.offsetHeight },
  );
  position.value = { left: left + "px", top: top + "px" };
}
function buttons() {
  return Array.from(
    root.value?.querySelectorAll<HTMLButtonElement>("button") ?? [],
  );
}
function focusFirst() {
  place();
  (
    buttons().find((el) => el.getAttribute("aria-checked") === "true") ??
    buttons()[0]
  )?.focus({ preventScroll: true });
}
function dismiss(returnFocus = true) {
  if (returnFocus && props.anchor.isConnected)
    props.anchor.focus({ preventScroll: true });
  emit("close");
}
function outside(e: PointerEvent) {
  if (
    !root.value?.contains(e.target as Node) &&
    !props.anchor.contains(e.target as Node)
  )
    dismiss(false);
}
function key(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.stopPropagation();
    dismiss();
    return;
  }
  const all = buttons(),
    index = all.indexOf(document.activeElement as HTMLButtonElement);
  const next =
    e.key === "ArrowDown"
      ? index + 1
      : e.key === "ArrowUp"
        ? index - 1
        : e.key === "Home"
          ? 0
          : e.key === "End"
            ? all.length - 1
            : null;
  if (next !== null && all.length) {
    e.preventDefault();
    all[(next + all.length) % all.length]?.focus();
  }
}
async function apply(job: () => Promise<void>) {
  if (pending.value) return;
  pending.value = true;
  try {
    await job();
    dismiss();
  } catch (e) {
    emit("error", e);
  } finally {
    pending.value = false;
  }
}
let observer: ResizeObserver | undefined;
onMounted(() => {
  focusFirst();
  observer = new ResizeObserver(place);
  if (root.value?.parentElement) {
    observer.observe(root.value.parentElement);
    observer.observe(root.value);
  }
  document.addEventListener("pointerdown", outside, true);
});
watch(stage, () => nextTick(focusFirst));
onUnmounted(() => {
  observer?.disconnect();
  document.removeEventListener("pointerdown", outside, true);
});
</script>
<template>
  <div
    ref="root"
    class="row-popup doc-scroll"
    role="menu"
    :aria-label="target.title"
    :style="position"
    @keydown="key"
    @focusout="
      (e) => {
        if (
          e.relatedTarget &&
          !root?.contains(e.relatedTarget as Node) &&
          e.relatedTarget !== anchor
        )
          dismiss(false);
      }
    "
  >
    <template v-if="stage === 'actions'">
      <button role="menuitem" @click="emit('rename')">
        <Pencil />{{ d("rename") }}
      </button>
      <button role="menuitem" @click="stage = 'folders'">
        <FolderInput />{{ d("move") }}
      </button>
      <button role="menuitem" @click="stage = 'delete'">
        <Trash2 />{{ d("remove") }}
      </button>
    </template>
    <template v-else-if="stage === 'folders'">
      <button
        v-for="f in options"
        :key="f.id ?? ''"
        role="menuitemradio"
        :aria-checked="f.id === target.folder"
        :disabled="pending"
        :title="f.name"
        @click="apply(() => moveNote(target.id, f.id))"
      >
        <span>{{ f.name }}</span><Check v-if="f.id === target.folder" />
      </button>
    </template>
    <template v-else>
      <button
        role="menuitem"
        :disabled="pending"
        @click="apply(() => trash(target.id))"
      >
        <Trash2 />{{ d("toTrash") }}
      </button>
      <button role="menuitem" @click="dismiss()">
        <Undo2 />{{ d("cancel") }}
      </button>
    </template>
  </div>
</template>
<style scoped>
.row-popup {
  position: absolute;
  z-index: 4;
  display: grid;
  width: min(158px, 65%);
  max-height: calc(100% - 12px);
  overflow: auto;
  padding: 4px;
  background: white;
  border: 1px solid var(--line);
  border-radius: 8px;
  box-shadow: 0 4px 18px #20342e26;
}
.row-popup button {
  justify-content: flex-start;
  text-align: left;
  min-width: 0;
  font-size: 12px;
}
.row-popup button span {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.row-popup button:focus-visible {
  outline-offset: -2px;
}
.row-popup button[aria-checked="true"] {
  background: var(--field-focus);
  color: var(--ink);
}
</style>
