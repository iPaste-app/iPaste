<script setup lang="ts">
import { onMounted, ref } from "vue";
import { X } from "lucide-vue-next";
import { d } from "./labels";
import DockBadge from "./DockBadge.vue";
import { icons, type Appearance } from "./dockAppearance";
const model = defineModel<Appearance>({ required: true });
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
onMounted(() => dialog.value?.showModal());
</script>
<template>
  <dialog
    class="dock-choice doc-scroll"
    :aria-label="d('appearance')"
    ref="dialog"
    @close="emit('close')"
    @click="
      (e) => {
        if (e.target === dialog) dialog?.close();
      }
    "
  >
    <section>
      <header>
        <strong>{{ d("appearance") }}</strong><button
          :aria-label="d('dismiss')"
          @click="dialog?.close()"
        >
          <X />
        </button>
      </header>
      <fieldset :aria-label="d('icon')">
        <div>
          <button
            v-for="id in icons"
            :key="id"
            :aria-pressed="model.icon === id"
            @click="model = { ...model, icon: id }"
          >
            <DockBadge :icon="id" /><span>{{ d(id) }}</span>
          </button>
        </div>
      </fieldset>
    </section>
  </dialog>
</template>
<style scoped>
.dock-choice {
  margin: auto;
  width: min(330px, 94vw);
  max-height: 94vh;
  overflow: auto;
  border: 1px solid #cbd5e1;
  border-radius: 9px;
  padding: 0;
  background: white;
  color: #1e293b;
}
.dock-choice::backdrop {
  background: #0f172a40;
}
.dock-choice section {
  padding: 12px 14px;
}
.dock-choice header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.dock-choice fieldset {
  border: 0;
  margin: 8px 0 0;
  padding: 0;
}
.dock-choice fieldset div {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 6px;
  margin-top: 4px;
}
.dock-choice fieldset button {
  display: flex;
  flex-direction: column;
  gap: 1px;
  border: 1px solid #e2e8f0;
  padding: 3px;
  color: #334155;
  font-size: 12px;
}
.dock-choice button[aria-pressed="true"] {
  border-color: var(--theme-accent);
  background: var(--theme-accent-selected);
}
</style>
