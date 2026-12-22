<script setup lang="ts">
import type { Component } from "vue";

withDefaults(defineProps<{ icon: Component; label: string; active?: boolean; primary?: boolean; compact?: boolean }>(), { active: undefined });
</script>

<template>
  <button
    type="button" class="shot-button" :class="{ chosen: active, primary, compact }"
    :aria-label="label" :aria-pressed="active" :data-tooltip="$slots.default ? undefined : label"
  >
    <component :is="icon" :size="compact ? 16 : 20" />
    <slot />
  </button>
</template>
