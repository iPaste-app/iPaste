<script setup lang="ts">
import { nextTick, ref } from "vue";
import { d } from "./labels";

defineProps<{ fallback: string; busy: boolean }>();
const title = defineModel<string>({ required: true });
const emit = defineEmits<{ drag: [PointerEvent]; finish: [] }>();
const input = ref<HTMLInputElement>();
const editing = ref(false);
let previous = "";
async function rename() {
  previous = title.value;
  editing.value = true;
  await nextTick();
  input.value?.focus();
  input.value?.select();
}
function finish(cancel = false) {
  if (cancel) title.value = previous;
  editing.value = false;
  emit("finish");
}
defineExpose({ rename });
</script>
<template>
  <input
    v-if="editing"
    ref="input"
    v-model="title"
    class="chrome-title edit"
    :aria-label="d('title')"
    :placeholder="fallback"
    maxlength="240"
    @blur="editing = false"
    @keydown.enter="!$event.isComposing && finish()"
    @keydown.esc.stop="finish(true)"
  />
  <button
    v-else
    class="chrome-title"
    type="button"
    :disabled="busy"
    :title="(title || fallback) + ' · ' + d('renameHint')"
    @pointerdown="emit('drag', $event)"
    @dblclick="rename"
    @keydown.enter.prevent="rename"
    @keydown.space.prevent="rename"
    @keydown.f2.prevent="rename"
  >
    <span>{{ title || fallback }}</span>
  </button>
</template>
