<script setup lang="ts">
import type { DockIcon } from "./dockAppearance";
const imageFor = (id: DockIcon) => new URL(`./assets/dock-${id}.png`, import.meta.url).href;
defineProps<{ icon: DockIcon }>();
</script>

<template>
  <img class="dock-glyph" :src="imageFor(icon)" alt="" draggable="false" />
</template>

<style scoped>
.dock-glyph {
  display: block;
  width: 39px;
  height: 43px;
  object-fit: contain;
  pointer-events: none;
  filter: drop-shadow(0 1px 1px #fff9) drop-shadow(0 1px 1px #18231e40);
}
</style>
