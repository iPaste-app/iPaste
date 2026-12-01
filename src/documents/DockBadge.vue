<script setup lang="ts">
import type { DockIcon } from "./dockAppearance";
import quill from "./assets/dock-quill.png";
import nib from "./assets/dock-nib.png";
import journal from "./assets/dock-journal.png";
import memo from "./assets/dock-memo.png";

const art = { quill, nib, journal, memo } satisfies Record<DockIcon, string>;
defineProps<{ icon: DockIcon }>();
</script>

<template>
  <img class="dock-glyph" :src="art[icon]" alt="" draggable="false" />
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
