<script setup lang="ts">
defineProps<{ label: string; enabled: boolean; busy: boolean }>();
defineEmits<{ toggle: [] }>();
</script>

<template>
  <button
    type="button"
    role="switch"
    class="switch-control"
    :class="{ 'switch-control-active': enabled }"
    :aria-label="label"
    :aria-checked="enabled"
    :aria-busy="busy"
    :disabled="busy"
    @click="$emit('toggle')"
  >
    <span aria-hidden="true" />
  </button>
</template>
