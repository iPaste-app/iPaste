<script setup lang="ts">
import { useId, type Component } from "vue";
import { AlertCircle } from "lucide-vue-next";
import SettingsSwitch from "./SettingsSwitch.vue";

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
    <component :is="icon" class="preference-icon" aria-hidden="true" />
    <div class="min-w-0 flex-1">
      <h2>{{ title }}</h2>
      <p :id="descriptionId" class="sr-only">{{ description }}</p>
      <p v-if="error" class="mt-2 flex items-start gap-1.5 text-xs leading-5 text-red-700" role="alert">
        <AlertCircle class="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
        <span class="min-w-0 wrap-anywhere">{{ error }}</span>
      </p>
    </div>
    <SettingsSwitch
      v-if="enabled !== null"
      :enabled="enabled"
      :label="title"
      :aria-describedby="descriptionId"
      :busy="busy"
      @toggle="$emit('toggle')"
    />
    <slot v-else name="pending" />
  </section>
</template>
