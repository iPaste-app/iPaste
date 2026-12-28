<script setup lang="ts">
import { useId, type Component } from "vue";
import { AlertCircle } from "lucide-vue-next";

defineProps<{
  icon: Component;
  title: string;
  description: string;
  enabled: boolean | null;
  busy: boolean;
  error: string | null;
}>();
defineEmits<{ toggle: [] }>();
const descriptionId = useId();
</script>

<template>
  <section class="settings-general-item">
    <div class="settings-icon">
      <component :is="icon" class="size-5" aria-hidden="true" />
    </div>
    <div class="min-w-0 flex-1">
      <h2 class="text-sm font-semibold text-slate-950">{{ title }}</h2>
      <p :id="descriptionId" class="mt-1 text-sm text-slate-500">{{ description }}</p>
      <p v-if="error" class="mt-2 flex items-start gap-1.5 text-xs leading-5 text-red-700" role="alert">
        <AlertCircle class="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
        <span class="min-w-0 wrap-anywhere">{{ error }}</span>
      </p>
    </div>
    <button
      v-if="enabled !== null"
      type="button"
      role="switch"
      class="switch-control"
      :class="{ 'switch-control-active': enabled }"
      :aria-label="title"
      :aria-describedby="descriptionId"
      :aria-checked="enabled"
      :aria-busy="busy"
      :disabled="busy"
      @click="$emit('toggle')"
    >
      <span aria-hidden="true" />
    </button>
    <slot v-else name="pending" />
  </section>
</template>
