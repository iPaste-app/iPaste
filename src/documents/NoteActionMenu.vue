<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, useSlots, watch } from "vue";
import { Check } from "lucide-vue-next";
import type { Component } from "vue";
export interface NoteAction {
  label: string;
  title?: string;
  icon?: Component;
  checked?: boolean;
  run: () => void;
  disabled?: boolean;
  divider?: boolean;
  danger?: boolean;
}
const props = defineProps<{
  label: string;
  actions: NoteAction[];
  contextual?: boolean;
  alignStart?: boolean;
  triggerClass?: string;
  disabled?: boolean;
}>();
const slots = useSlots();
const opened = defineModel<boolean>({ default: false });
const root = ref<HTMLElement>(),
  trigger = ref<HTMLButtonElement>(),
  panel = ref<HTMLElement>();
const focus = () => trigger.value?.focus();
defineExpose({ focus });
const emit = defineEmits<{ escape: [] }>();
const panelSize = ref<{ maxHeight: string; "--menu-room": string }>();
function measure() {
  if (!root.value || !opened.value) return;
  const anchor = root.value.getBoundingClientRect();
  const bounds = root.value.closest(".note-workspace")?.getBoundingClientRect();
  const room = props.alignStart
    ? (bounds?.right ?? window.innerWidth) - anchor.left
    : anchor.right - (bounds?.left ?? 0);
  panelSize.value = {
    "--menu-room": `${Math.max(0, room - 8)}px`,
    maxHeight: `${Math.max(32, (bounds?.bottom ?? window.innerHeight) - anchor.bottom - 12)}px`,
  };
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
    if (slots.panel) return;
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
    e.preventDefault();
    opened.value = false;
    focus();
    emit("escape");
    e.stopPropagation();
    return;
  }
  if (slots.panel) return;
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
      :disabled="disabled"
      :aria-haspopup="$slots.panel ? 'dialog' : 'menu'"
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
      class="note-menu-panel"
      :class="{ start: alignStart, 'doc-scroll': !$slots.panel }"
      :style="panelSize"
      :role="$slots.panel ? 'dialog' : 'menu'"
      :aria-label="label"
      @keydown="key"
    >
      <slot name="panel" />
      <button
        v-for="(a, index) in actions"
        :key="index"
        :title="a.title ?? a.label"
        :role="a.checked === undefined ? 'menuitem' : 'menuitemradio'"
        :aria-checked="a.checked"
        :class="{ separator: a.divider, destructive: a.danger }"
        :disabled="a.disabled"
        @mousedown.prevent
        @click="
          opened = false;
          trigger?.focus();
          a.run();
        "
      >
        <component v-if="a.icon" :is="a.icon" />
        <span>{{ a.label }}</span>
        <Check v-if="a.checked" />
      </button>
    </div>
  </div>
</template>
