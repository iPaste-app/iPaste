<script setup lang="ts">
import { tr } from "../text";

defineProps<{
  src: string; width: number; height: number; message: string;
  viewportTop?: number; viewportHeight: number;
}>();
</script>

<template>
  <div class="overview" :aria-label="tr('长截图预览', 'Scrolling capture preview')">
    <svg :viewBox="`0 0 ${width} ${height}`" preserveAspectRatio="xMidYMax meet" aria-hidden="true">
      <image :href="src" :width="width" :height="height" preserveAspectRatio="none" />
      <rect v-if="viewportTop != null && height > viewportHeight" :y="viewportTop" :width="width" :height="viewportHeight"
        fill="#808080" fill-opacity="0.375" />
    </svg>
    <span role="status">{{ message }}</span>
  </div>
</template>

<style scoped>
.overview {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  flex: 1;
  align-items: end;
  justify-items: center;
  gap: 8px;
  min-height: 0;
  height: 100%;
  width: 100%;
  cursor: grab;
}
svg { width: 100%; height: 100%; min-height: 0; pointer-events: none; }
span { padding: 4px 9px; background: #182338de; color: white; border-radius: 6px; font-size: 12px; text-align: center; }
@media (height < 100px) { span { display: none; } }
</style>
