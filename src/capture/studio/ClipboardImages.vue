<script setup lang="ts">
import { computed, shallowRef, watch } from "vue";
import { icon } from "../glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import ClipboardPicker from "./ClipboardPicker.vue";

const clipboard = icon(
  "M7 3.85H5.3q-2 0-2 2v9.85q0 2 2 2h9.4q2 0 2-2V5.85q0-2-2-2H13" +
  "M7.1 3.4q0-1.45 1.45-1.45h2.9q1.45 0 1.45 1.45v2H7.1ZM3.6 15.1l2.5-2.55q.7-.7 1.4 0l1.35 1.35 3.4-3.6q.7-.7 1.4 0l2.85 3",
  { weight: 1.45, fill: "M8.2 9.1a1.15 1.15 0 1 1-2.3 0 1.15 1.15 0 1 1 2.3 0Z" },
);
const props = defineProps<{ remaining: number; busy: boolean }>();
const emit = defineEmits<{ add: [blobs: Blob[]] }>();
const disabled = computed(() => props.busy || props.remaining <= 0);
const screen = shallowRef<HTMLElement>();

function open(event: MouseEvent) {
  if (disabled.value) return;
  const trigger = event.currentTarget as HTMLElement;
  trigger.focus({ preventScroll: true });
  // This is the current monitor's positioned, DPI-scaled rectangle, not the
  // WebView spanning the virtual desktop. Escape Studio's scrolling sidebar.
  screen.value = trigger.closest<HTMLElement>(".dialog-screen") ?? trigger.closest<HTMLElement>(".shot-root") ?? document.body;
}

function close() {
  screen.value = undefined;
}

function add(blobs: Blob[]) {
  if (!disabled.value && blobs.length <= props.remaining) emit("add", blobs);
  close();
}

watch(disabled, value => { if (value && screen.value) close(); });
</script>

<template>
  <ShotButton :icon="clipboard" :label="tr('从剪贴板选择图片', 'Choose clipboard images')"
    :data-tooltip="tr('从剪贴板选择图片', 'Choose clipboard images')"
    :disabled="disabled" aria-haspopup="dialog" :aria-expanded="!!screen" @click="open">
    <span>{{ tr('剪贴板', 'Clipboard') }}</span>
  </ShotButton>
  <Teleport v-if="screen" :to="screen">
    <ClipboardPicker :remaining="remaining" @add="add" @close="close" />
  </Teleport>
</template>
