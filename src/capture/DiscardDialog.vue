<script setup lang="ts">
import { controlGlyph } from "./controls/glyphs";
import { tr } from "./text";
import { useDialogFocus } from "./useDialogFocus";

const emit = defineEmits<{ keep: []; discard: [] }>();
const title = tr("放弃这次截图？", "Discard this capture?");
const { panel, onKey } = useDialogFocus(() => emit("keep"));
</script>

<template>
  <div class="shade" @pointerdown.self="emit('keep')" @contextmenu.stop.prevent @wheel.stop.prevent
    @keydown.stop="($event.key !== 'Escape' || !$event.repeat) && onKey($event)" @keyup.stop>
    <section ref="panel" class="shot-shell discard-panel" tabindex="-1" role="alertdialog" aria-modal="true" :aria-label="title">
      <div class="question"><span><controlGlyph.remove :size="20" /></span>{{ title }}</div>
      <div class="choices">
        <button type="button" class="shot-button" :aria-label="tr('继续编辑', 'Keep editing')" @click="emit('keep')">
          {{ tr("继续编辑", "Keep editing") }}
        </button>
        <button type="button" class="shot-button discard" :aria-label="tr('放弃截图', 'Discard')" @click="emit('discard')">
          {{ tr("放弃截图", "Discard") }}
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.shade { position: absolute; inset: 0; display: grid; place-items: center; }
.discard-panel { width: min(310px, 94%); padding: 20px; outline: none; }
.question, .choices { display: flex; align-items: center; }
.question { gap: 12px; font-size: 15px; font-weight: 600; }
.question span {
  width: 36px; height: 36px; display: grid; place-items: center; border-radius: 50%;
  color: #e04d54; background: #e54e5918;
}
.choices { gap: 8px; margin-top: 22px; justify-content: flex-end; }
.choices button { padding: 0 14px; color: var(--shot-text); font-size: 13px; border: 1px solid var(--shot-border); }
.choices .discard { border-color: transparent; background: #d63944; color: #fff; }
.choices .discard:not(:disabled):hover { background: #bd2631; }
</style>
