<script setup lang="ts">
import { ref } from "vue";
import { Trash2 } from "lucide-vue-next";
import { t } from "../i18n";
import { d } from "./labels";

defineProps<{ permanent?: boolean; disabled?: boolean }>();
const emit = defineEmits<{ confirm: [] }>();
const armed = ref(false);
function choose() {
  if (!armed.value) { armed.value = true; return; }
  armed.value = false;
  emit("confirm");
}
</script>
<template>
  <button type="button" role="menuitem" class="context-menu-item context-menu-item-danger"
    :class="{ 'context-menu-item-confirm': armed }" :disabled="disabled"
    @click.stop="choose" @mouseleave="armed = false" @blur="armed = false">
    <Trash2 />
    {{ permanent ? d(armed ? "confirmPurge" : "purge") : armed ? t("common.confirmDelete") : d("remove") }}
  </button>
</template>
