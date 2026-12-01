<script setup lang="ts">
import { computed, ref } from "vue";
import { ChevronDown, FolderClosed } from "lucide-vue-next";
import NoteActionMenu from "./NoteActionMenu.vue";
import type { Folder } from "./api";
import { d } from "./labels";

const props = defineProps<{ folders: Folder[]; includeAll?: boolean }>();
const model = defineModel<string | null>({ required: true });
const menu = ref<InstanceType<typeof NoteActionMenu>>();
const opened = ref(false);
const options = computed(() => [
  ...(props.includeAll ? [{ id: "*", name: d("all") }] : []),
  { id: null, name: d("unfiled") },
  ...props.folders,
]);
const selected = computed(
  () => options.value.find((f) => f.id === model.value)?.name ?? d("unfiled"),
);
const actions = computed(() =>
  options.value.map((f) => ({
    label: f.name,
    checked: f.id === model.value,
    run: () => {
      model.value = f.id;
    },
  })),
);
defineExpose({ focus: () => menu.value?.focus() });
</script>

<template>
  <NoteActionMenu
    ref="menu"
    v-model="opened"
    class="folder-menu"
    align-start
    :actions="actions"
    :label="d('folder') + ' · ' + selected"
  >
    <FolderClosed /><span>{{ selected }}</span
    ><ChevronDown class="folder-caret" />
  </NoteActionMenu>
</template>
