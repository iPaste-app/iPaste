<script setup lang="ts">
import { computed } from "vue";
import { glyph } from "../glyphs";
import { controlGlyph } from "../controls/glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import type { AnnotationLayerApi } from "./types";

const props = defineProps<{ layer: AnnotationLayerApi; select: boolean }>();
const state = computed(() => props.layer.inspector);
const order = computed(() => [
  { key: "front", icon: controlGlyph.front, label: tr("置于顶层", "Bring to front"), enabled: state.value.canRaise },
  { key: "up", icon: controlGlyph.raise, label: tr("上移一层", "Bring forward"), enabled: state.value.canRaise },
  { key: "down", icon: controlGlyph.lower, label: tr("下移一层", "Send backward"), enabled: state.value.canLower },
  { key: "back", icon: controlGlyph.back, label: tr("置于底层", "Send to back"), enabled: state.value.canLower },
] as const);
</script>

<template>
  <div class="object-tools" role="group" :aria-label="tr('标注操作', 'Annotation actions')">
    <ShotButton
      v-if="select" compact :icon="controlGlyph.dashed" :label="tr('全选标注', 'Select all annotations')"
      :disabled="state.total === state.count" @click="layer.selectAll()"
    />
    <template v-if="state.count">
      <span class="count" :data-tooltip="tr('已选 / 全部', 'Selected / total')">
        <b>{{ state.count }}</b> / {{ state.total }}
      </span>
      <div v-if="state.total > state.count" class="order" role="group" :aria-label="tr('图层顺序', 'Layer order')">
        <ShotButton
          v-for="item in order" :key="item.key" compact :icon="item.icon" :label="item.label"
          :disabled="!item.enabled" @click="layer.order(item.key)"
        />
      </div>
      <div class="actions">
        <ShotButton
          v-if="state.count === 1 && (state.kind === 'text' || state.kind === 'bubble')"
          compact :icon="glyph.pen" :label="tr('编辑文字', 'Edit text')" @click="layer.editText()"
        />
        <ShotButton compact :icon="controlGlyph.copy" :label="tr('创建副本', 'Duplicate')" @click="layer.duplicate()" />
        <ShotButton compact class="delete" :icon="controlGlyph.remove" :label="tr('删除标注', 'Delete annotation')" @click="layer.remove()" />
      </div>
    </template>
  </div>
</template>

<style scoped>
.object-tools, .order, .actions { display: flex; gap: 2px; align-items: center; }
.object-tools { flex-wrap: wrap; }
.object-tools .shot-button { width: 29px; height: 27px; border-radius: 6px; }
.count { padding: 0 5px; font-size: 11px; color: var(--shot-muted); font-variant-numeric: tabular-nums; }
.count b { font-weight: 600; color: var(--shot-text); }
.order, .actions { margin-left: auto; }
.order + .actions { margin-left: 0; }
.order + .actions::before {
  content: "";
  width: 1px;
  height: 16px;
  margin: 0 6px;
  background: var(--shot-border);
}
@media (hover: hover) and (pointer: fine) {
  .object-tools .delete:not(:disabled):hover { color: #ee633f; background: #ee633f18; }
}
@container (width < 318px) {
  .object-tools .shot-button { width: 26px; }
  .count:has(+ .order) { display: none; }
  .order + .actions::before { margin: 0 3px; }
}
</style>
