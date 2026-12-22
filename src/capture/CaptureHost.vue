<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { cleanLanguage, setLanguage } from "../i18n";
import CaptureWindow from "./CaptureWindow.vue";
import type { CaptureRequest } from "./frame";

const win = getCurrentWindow();
const active = shallowRef<{ request: CaptureRequest; finish: () => Promise<void> }>();
let unlisten: (() => void) | undefined;
let disposed = false;

// If the native window disappears, or the page can no longer talk to it,
// destroy this host instead of leaving an invisible, busy editor behind.
async function discard(cause: unknown) {
  console.error("Capture host unavailable", cause);
  await win.close().catch(() => undefined);
}

async function receive(initial = false) {
  if (disposed || active.value) return;
  const request = await invoke<CaptureRequest | null>("capture_info", { initial });
  if (!request || disposed) return;
  setLanguage(cleanLanguage(localStorage.getItem("ipaste.language")), { persist: false });
  const { ticket } = request;
  let closing = false;
  async function finish() {
    if (closing || active.value?.request.ticket !== ticket) return;
    closing = true;
    try {
      await win.hide();
      active.value = undefined;
      // Release the native slot only once Vue has removed the old editor,
      // its canvases and any active recording/annotation listeners.
      await nextTick();
      await invoke("release_capture", { ticket });
    } catch (cause) { await discard(cause); }
  }
  active.value = { request, finish };
}

onMounted(async () => {
  try {
    // Subscribe first. A new window may already have a waiting frame;
    // an idle prewarmed one will return null and create no editor or canvas.
    unlisten = await win.listen("capture-available", () => void receive().catch(discard));
    if (disposed) unlisten();
    else await receive(true);
  } catch (cause) { await discard(cause); }
});
onBeforeUnmount(() => {
  disposed = true;
  unlisten?.();
});
</script>

<template>
  <CaptureWindow v-if="active" :key="active.request.ticket" :request="active.request" :finish="active.finish" />
</template>
