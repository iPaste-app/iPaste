<script setup lang="ts">
import { defineAsyncComponent, ref } from "vue";
import type { ShareTarget } from "../lib/lanShare";
import { lanShareApi } from "../lib/lanShare";
const LanShareDialog = defineAsyncComponent(() => import("../components/LanShareDialog.vue"));
import { d } from "./labels";
const target = ref<ShareTarget | null>(null),
  pending = ref<ShareTarget | null>(null);
async function open(item: ShareTarget) {
  const current = await lanShareApi.current();
  if (
    current &&
    "documentId" in item &&
    (item.selection || current.sourceKey !== `document:${item.documentId}`)
  ) {
    pending.value = item;
    return;
  }
  target.value = item;
}
defineExpose({ open });
</script>
<template>
  <div v-if="pending" class="note-overlay">
    <section class="note-dialog" role="alertdialog" aria-modal="true">
      <p>{{ d("replace") }}</p>
      <footer>
        <button @click="pending = null">{{ d("cancel") }}</button><button
          class="primary"
          @click="
            target = pending;
            pending = null;
          "
        >
          {{ d("confirm") }}
        </button>
      </footer>
    </section>
  </div>
  <LanShareDialog
    v-if="target"
    :item="target"
    @dismiss="target = null"
    @ended="target = null"
  />
</template>
