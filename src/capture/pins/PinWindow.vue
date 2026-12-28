<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { dismissTooltipWithin } from "../../lib/tooltips";
import { context } from "../frame";
import "../capture.css";
import { deliver } from "../outputs/actions";
import { tr } from "../text";
import PinTools, { type PinAction } from "./PinTools.vue";
import { writePinPixels, type PinInfo } from "./transfer";
import { usePinFrame } from "./usePinFrame";

const OutputDialog = defineAsyncComponent(() => import("../outputs/OutputDialog.vue"));
const win = getCurrentWindow();
const canvas = shallowRef<HTMLCanvasElement>();
const opacity = ref(100);
const clickThrough = ref(false);
const busy = ref(false);
const message = ref("");
const {
  scale, locked, panel, anchor, shelf, canvasStyle,
  initialize, zoom, wheel, down, move, hover, leave, openPanel, dismiss,
} = usePinFrame(report);
const showingOcr = computed(() => panel.value === "opening-ocr" || panel.value === "ocr");
let stopListening: (() => void) | undefined;
let stopWaiting: (() => void) | undefined;
let messageTimer: number | undefined;

function control(action: "ready" | "failed" | "clickThrough" | "hideAll" | "showAll" | "closeAll") {
  return invoke<void>("capture_pin_action", { action });
}

function notify(text: string, duration = 1400) {
  window.clearTimeout(messageTimer);
  message.value = text;
  messageTimer = window.setTimeout(() => { message.value = ""; }, duration);
}

function report(error: unknown) {
  notify(error instanceof Error ? error.message : String(error), 3000);
}

async function run(task: () => Promise<void>) {
  if (busy.value) return;
  // Removing a control (especially when enabling click-through) needn't fire pointerout.
  dismissTooltipWithin(document.body);
  busy.value = true;
  try {
    await task();
  } catch (error) {
    report(error);
  } finally {
    busy.value = false;
  }
}

function menu(event: MouseEvent) {
  clickThrough.value = false;
  if (panel.value) closeMenu();
  else void run(() => openPanel("menu", event));
}

function closeMenu() {
  if (panel.value === "menu" || shelf.value) void run(dismiss);
  else leave();
}

function resize(value = 1) {
  void run(async () => {
    await dismiss();
    zoom(value);
  });
}

function act(action: PinAction) {
  void run(async () => {
    if (action === "ocr") return openPanel("ocr");
    await dismiss();
    const image = canvas.value!;
    switch (action) {
      case "copy":
      case "save":
        if (await deliver(action, image)) {
          notify(action === "copy" ? tr("已复制", "Copied") : tr("已保存", "Saved"));
        }
        break;
      case "edit":
        await invoke("edit_capture_image", { dataUrl: image.toDataURL("image/png") });
        break;
      case "lock":
        locked.value = !locked.value;
        notify(locked.value ? tr("已锁定", "Locked") : tr("已解锁", "Unlocked"));
        break;
      case "clickThrough":
        await control(action);
        clickThrough.value = true;
        notify(tr("从托盘的「钉图」菜单恢复", "Restore from Pinned images in the tray"), 2600);
        break;
      case "close":
        await win.close();
        break;
      default:
        await control(action);
    }
  });
}

async function loadImage(target: HTMLCanvasElement) {
  const bytes = await invoke<ArrayBuffer>("take_capture_pin");
  const bitmap = await createImageBitmap(new Blob([bytes]));
  try {
    // Never resize the backing canvas for display. Every output uses the source pixels.
    target.width = bitmap.width;
    target.height = bitmap.height;
    context(target).drawImage(bitmap, 0, 0);
  } finally {
    bitmap.close();
  }
}

// A native resize can move the controls away without sending pointerout.
watch([shelf, panel, scale], () => dismissTooltipWithin(document.body));
watch(scale, value => {
  if (stopListening) notify(`${Math.round(value * 100)}%`, 700);
});

async function receive() {
  try {
    const info = await invoke<PinInfo | null>("capture_pin_info");
    if (!info) return;
    stopWaiting?.();
    stopWaiting = undefined;
    const target = canvas.value!;
    if (info.rgba) {
      [target.width, target.height] = info.rgba;
      await Promise.all([writePinPixels(target), initialize(target, info.index)]);
    } else {
      await loadImage(target);
      await initialize(target, info.index);
    }
    stopListening = await win.listen("capture-pin-interactive", () => {
      clickThrough.value = false;
      message.value = "";
    });
    window.addEventListener("blur", closeMenu);
    await control("ready");
  } catch (error) {
    console.error("Could not open pin", error);
    await control("failed").catch(() => win.close());
  }
}

onMounted(async () => {
  try {
    // Subscribe before checking the slot: a cold mount and a prewarmed page
    // use the same one-shot claim, even when the event arrives during load.
    stopWaiting = await win.listen("capture-pin-available", () => void receive());
    await receive();
  } catch (error) {
    console.error("Could not initialize pin", error);
    await win.close();
  }
});

onUnmounted(() => {
  window.clearTimeout(messageTimer);
  window.removeEventListener("blur", closeMenu);
  stopWaiting?.();
  stopListening?.();
});
</script>

<template>
  <main class="pin shot-root" :class="{ locked, busy, 'ocr-window': showingOcr }"
    @pointerenter="!busy && !clickThrough && hover($event)" @pointerleave="leave">
    <canvas v-show="!showingOcr" ref="canvas" :aria-label="tr('钉图', 'Pinned image')" :style="[canvasStyle, { opacity: opacity / 100 }]"
      @pointerdown="down" @pointermove="move($event); hover($event)" @wheel.prevent="wheel" @dblclick.prevent="resize()"
      @contextmenu.prevent="menu" />
    <div v-if="panel === 'menu'" class="backdrop" @pointerdown="closeMenu" @contextmenu.prevent="closeMenu" />
    <PinTools v-if="!clickThrough && !showingOcr" v-model:opacity="opacity" :expanded="panel === 'menu'"
      :anchor="anchor" :shelf="shelf" :scale="scale" :locked="locked" @menu="menu" @action="act" @zoom="resize" />
    <OutputDialog v-if="panel === 'ocr' && canvas" mode="ocr" standalone :image="canvas" @close="run(dismiss)" @done="run(dismiss)" />
    <div v-if="message && !showingOcr && !shelf" class="notice" role="status">{{ message }}</div>
  </main>
</template>

<style scoped>
.ocr-window { background: var(--shot-panel); }
canvas, .backdrop {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
canvas {
  object-fit: contain;
  cursor: grab;
  touch-action: none;
  user-select: none;
}
canvas:active { cursor: grabbing; }
.locked canvas { cursor: default; }
.busy canvas { pointer-events: none; }
.notice {
  position: absolute;
  bottom: 8px;
  left: 50%;
  transform: translateX(-50%);
  padding: 5px 10px;
  width: max-content;
  max-width: calc(100% - 12px);
  border-radius: 7px;
  background: #0f172ae6;
  color: white;
  font-size: 12px;
  text-align: center;
  overflow-wrap: anywhere;
  pointer-events: none;
}
</style>
