<script setup lang="ts">
import { ref, watch } from "vue";
import { Check, Ellipsis, CircleAlert } from "lucide-vue-next";
import { d } from "./labels";
const props = defineProps<{
  error: string;
  dirty: boolean;
  savedRevision: number;
}>();
defineEmits<{ restore: []; saveCopy: []; retry: []; dismiss: [] }>();
const justSaved = ref(false);
watch(
  () => props.savedRevision,
  (_, __, onCleanup) => {
    justSaved.value = true;
    const timer = setTimeout(() => {
      justSaved.value = false;
    }, 2200);
    onCleanup(() => clearTimeout(timer));
  },
);
const details = ref<HTMLDetailsElement>();
watch(
  () => props.error,
  (value) => {
    if (value && details.value) details.value.open = true;
  },
  { flush: "post" },
);
</script>
<template>
  <details
    v-if="error"
    ref="details"
    class="save-state failed"
    @keydown.esc.stop="details && (details.open = false)"
  >
    <summary :title="error" :aria-label="error"><CircleAlert /></summary>
    <div class="save-problem">
      <p role="alert">{{ error === "Document permanently deleted" ? d("purgedDraft") : error }}</p>
      <button
        v-if="error.includes('Document is in trash')"
        @click="$emit('restore')"
      >
        {{ d("restore") }}
      </button>
      <button v-else-if="error === 'Document permanently deleted' && dirty" @click="$emit('saveCopy')">{{ d("saveCopy") }}</button>
      <button v-else-if="dirty" @click="$emit('retry')">
        {{ d("retry") }}
      </button>
      <button @click="$emit('dismiss')">{{ d("dismiss") }}</button>
    </div>
  </details>
  <span
    v-else-if="dirty || justSaved"
    class="save-state"
    role="status"
    :title="d(dirty ? 'saving' : 'saved')"
  >
    <component :is="dirty ? Ellipsis : Check" aria-hidden="true" />
    <span>{{ d(dirty ? "saving" : "saved") }}</span>
  </span>
</template>
