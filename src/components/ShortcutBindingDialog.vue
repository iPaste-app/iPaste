<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { X } from "lucide-vue-next";
import ShortcutBindings from "./ShortcutBindings.vue";
import { t } from "../i18n";
import type { ShortcutTarget } from "../lib/shortcuts";
import { useIpasteStore } from "../stores/ipasteStore";

defineProps<{ target: ShortcutTarget }>();
defineEmits<{ close: [] }>();
const store = useIpasteStore();
const dialog = ref<HTMLDialogElement>();
const ready = ref(false);
const loadError = ref("");

async function load() {
  loadError.value = "";
  try {
    await store.loadSettings();
    ready.value = true;
  } catch (error) {
    loadError.value = t("settings.loadError", { error: String(error) });
  }
}

onMounted(() => {
  dialog.value?.showModal();
  void load();
});
onBeforeUnmount(() => dialog.value?.close());
</script>

<template>
  <dialog
    ref="dialog"
    class="shortcut-binding-dialog"
    :aria-labelledby="`shortcut-title-${target}`"
    aria-modal="true"
    @close="$emit('close')"
    @click.self="dialog?.close()"
  >
    <div class="dialog-content">
      <ShortcutBindings :targets="[target]" :disabled="!ready">
        <template #heading-action>
          <button type="button" class="icon-button" :aria-label="t('common.close')" @click="dialog?.close()">
            <X class="size-4" aria-hidden="true" />
          </button>
        </template>
      </ShortcutBindings>
      <p v-if="loadError" class="settings-message settings-message-error" role="alert">
        {{ loadError }}
        <button type="button" class="permission-link" @click="load">{{ t("settings.retry") }}</button>
      </p>
    </div>
  </dialog>
</template>

<style scoped>
.shortcut-binding-dialog {
  width: min(32rem, calc(100% - 2rem));
  max-height: calc(100% - 2rem);
  margin: auto;
  border: 1px solid #dbe3ee;
  border-radius: 0.5rem;
  background: white;
  padding: 0;
  box-shadow: 0 8px 28px #142c3426;
}
.shortcut-binding-dialog::backdrop {
  background: #142c3440;
}
.dialog-content {
  padding: 0 1rem;
}
</style>
