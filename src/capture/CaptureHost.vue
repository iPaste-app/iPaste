<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { cleanLanguage, setLanguage } from "../i18n/language";
import { loadFrame, type CaptureRequest, type FinishCapture, type LoadedFrame } from "./frame";
import CaptureWindow from "./CaptureWindow.vue";

const win = getCurrentWindow();
const active = shallowRef<{
  request: CaptureRequest;
  prepared: LoadedFrame;
  finish: FinishCapture;
}>();
let unlisten: (() => void) | undefined;
let retiring: Promise<void> | undefined;
let disposed = false;

// If the native window disappears, or the page can no longer talk to it,
// destroy this host instead of leaving an invisible, busy editor behind.
async function discard(cause: unknown) {
  console.error("Capture host unavailable", cause);
  await win.close().catch(() => undefined);
}

async function receive(initial = false) {
  // The next hotkey can arrive as soon as native hide completes. Finish
  // unmounting the old canvas and listeners before claiming the next frame.
  if (retiring) await retiring;
  if (disposed || active.value) return;
  const request = await invoke<CaptureRequest | null>("capture_info", { initial });
  if (!request || disposed) return;
  setLanguage(cleanLanguage(localStorage.getItem("ipaste.language")), { persist: false });
  const { ticket, info } = request;
  let closing = false;
  async function retire(parked: boolean) {
    // On Windows the owner thread verifies both hide and an empty input
    // region while the old canvas is still intact, including after a pin.
    if (info.frameId == null) await win.hide();
    else if (!parked) await invoke("park_capture", { ticket });
    active.value = undefined;
    await nextTick();
    await invoke("release_capture", { ticket });
  }
  const finish: FinishCapture = async state => {
    if (closing || (active.value && active.value.request.ticket !== ticket)) return;
    closing = true;
    retiring = retire(state === "parked").catch(discard);
    try { await retiring; }
    finally { retiring = undefined; }
  };
  try {
    const prepared = await loadFrame(request);
    if (disposed) { prepared.source.width = 0; return; }
    active.value = { request, finish, prepared };
  } catch (cause) {
    console.error("Capture preparation failed", cause);
    await finish();
  }
}

onMounted(async () => {
  try {
    // CaptureHost itself is lazy-loaded by main.ts. By the time we subscribe,
    // the editor and its styles are ready, but no canvas has been allocated.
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
  <CaptureWindow v-if="active" :key="active.request.ticket"
    :request="active.request" :finish="active.finish" :prepared="active.prepared" />
</template>
