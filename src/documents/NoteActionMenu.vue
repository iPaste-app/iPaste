<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { Check } from "lucide-vue-next";
import type { Component } from "vue";
export interface NoteAction {
  label: string;
  icon?: Component;
  checked?: boolean;
  run: () => void;
  disabled?: boolean;
  divider?: boolean;
}
defineProps<{
  label: string;
  actions: NoteAction[];
  contextual?: boolean;
  alignStart?: boolean;
  triggerClass?: string;
}>();
const opened = defineModel<boolean>({ default: false });
const root = ref<HTMLElement>(),
  trigger = ref<HTMLButtonElement>(),
  panel = ref<HTMLElement>();
const focus = () => trigger.value?.focus();
defineExpose({ focus });
const emit = defineEmits<{ escape: [] }>();
const availableHeight = ref(0);
function measure() {
  if (!root.value || !opened.value) return;
  const bottom =
    root.value.closest(".note-workspace")?.getBoundingClientRect().bottom ??
    window.innerHeight;
  availableHeight.value = Math.max(
    32,
    bottom - root.value.getBoundingClientRect().bottom - 12,
  );
}
const items = () =>
  Array.from(
    panel.value?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ||
      [],
  );
watch(opened, async (v) => {
  if (v) {
    measure();
    await nextTick();
    (
      items().find((el) => el.getAttribute("aria-checked") === "true") ??
      items()[0]
    )?.focus();
  }
});
function dismiss(e: Event) {
  if (!root.value?.contains(e.target as Node)) opened.value = false;
}
function key(e: KeyboardEvent) {
  if (e.key === "Escape") {
    opened.value = false;
    focus();
    emit("escape");
    e.stopPropagation();
    return;
  }
  const all = items(),
    i = all.indexOf(document.activeElement as HTMLButtonElement);
  const next =
    e.key === "ArrowDown"
      ? i + 1
      : e.key === "ArrowUp"
        ? i - 1
        : e.key === "Home"
          ? 0
          : e.key === "End"
            ? all.length - 1
            : null;
  if (next !== null && all.length) {
    e.preventDefault();
    all[(next + all.length) % all.length]?.focus();
  }
}
onMounted(() => {
  document.addEventListener("pointerdown", dismiss, true);
  window.addEventListener("resize", measure);
});
onUnmounted(() => {
  document.removeEventListener("pointerdown", dismiss, true);
  window.removeEventListener("resize", measure);
});
</script>
<template>
  <div
    ref="root"
    class="note-menu"
    @focusout="
      (e) => {
        if (e.relatedTarget && !root?.contains(e.relatedTarget as Node))
          opened = false;
      }
    "
  >
    <button
      v-if="!contextual"
      type="button"
      ref="trigger"
      :class="triggerClass"
      :title="label"
      :aria-label="label"
      aria-haspopup="menu"
      :aria-expanded="opened"
      @click="opened = !opened"
      @keydown.down.prevent="opened = true"
      @keydown.up.prevent="opened = true"
    >
      <slot />
    </button>
    <div
      v-if="opened"
      ref="panel"
      class="note-menu-panel doc-scroll"
      :class="{ start: alignStart }"
      :style="{ maxHeight: availableHeight + 'px' }"
      role="menu"
      :aria-label="label"
      @keydown="key"
    >
      <button
        v-for="(a, index) in actions"
        :key="index"
        :role="a.checked === undefined ? 'menuitem' : 'menuitemradio'"
        :aria-checked="a.checked"
        :class="{ separator: a.divider }"
        :disabled="a.disabled"
        @mousedown.prevent
        @click="
          opened = false;
          trigger?.focus();
          a.run();
        "
      >
        <component v-if="a.icon" :is="a.icon" /><span :title="a.label">{{
          a.label
        }}</span
        ><Check v-if="a.checked" />
      </button>
    </div>
  </div>
</template>
