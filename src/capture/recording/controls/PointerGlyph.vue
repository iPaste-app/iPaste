<script setup lang="ts">
import { computed } from "vue";
import { desktopPlatform } from "../../../lib/platform";
import type { Effects } from "../options";

const props = withDefaults(defineProps<{ kind: Effects["mouse"]; color: string; size?: number }>(), { size: 22 });
const { isMacOs } = desktopPlatform();
const white = computed(() => props.kind === "white" || (props.kind === "system" && !isMacOs));
const fill = computed(() => props.kind === "accent" ? props.color : white.value ? "#fff" : "#111827");
</script>

<template>
  <svg v-if="kind !== 'hidden'" :width="size" :height="size" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
    <circle v-if="kind === 'dot'" cx="12" cy="12" r="6.2" :fill="color" stroke="#fff" stroke-width="1.8" />
    <path
      v-else d="M3 2 20 13.6l-7.15.4 3.6 6.35-3.9 2.1L9 16l-5.5 5Z"
      :fill="fill" :stroke="white ? '#253047' : '#fff'" stroke-width="1.45" stroke-linejoin="round"
    />
  </svg>
</template>

<style scoped>
svg { flex: none; filter: drop-shadow(0 1px 1px #10182e40); }
</style>
