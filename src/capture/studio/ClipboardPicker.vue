<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { controlGlyph } from "../controls/glyphs";
import { glyph } from "../glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import { useDialogFocus } from "../useDialogFocus";
import { readClipboardImage, tooLarge, useClipboardThumbnails } from "./clipboardThumbnails";

const props = defineProps<{ remaining: number }>();
const emit = defineEmits<{ add: [blobs: Blob[]]; close: [] }>();
const { panel, onKey } = useDialogFocus(() => emit("close"));
const limit = ref(20);
const ids = shallowRef<string[]>([]);
const selected = ref<string[]>([]);
const order = computed(() => new Map(selected.value.map((id, index) => [id, index + 1])));
const full = computed(() => selected.value.length >= props.remaining);
const batchBytes = 128 * 1024 * 1024;
const loading = ref(false);
const importing = ref(false);
const error = ref("");
const { urls, vThumbnail, reset, retain } = useClipboardThumbnails(limit, remove);
let version = 0;

function remove(id: string) {
  ids.value = ids.value.filter(key => key !== id);
  selected.value = selected.value.filter(key => key !== id);
  retain(ids.value);
}

async function load(count: number) {
  if (importing.value) return;
  const request = ++version;
  reset();
  limit.value = count;
  ids.value = [];
  loading.value = true;
  error.value = "";
  try {
    const recent = await invoke<string[]>("capture_clipboard_images", { limit: count });
    if (request !== version) return;
    retain(recent);
    selected.value = selected.value.filter(id => recent.includes(id));
    ids.value = recent;
  } catch {
    if (request === version) {
      retain([]);
      error.value = tr("无法读取剪贴板记录", "Could not load clipboard history");
    }
  } finally {
    if (request === version) loading.value = false;
  }
}

function toggle(id: string) {
  if (importing.value || !urls.has(id)) return;
  error.value = "";
  const index = selected.value.indexOf(id);
  if (index !== -1) selected.value.splice(index, 1);
  else if (!full.value) selected.value.push(id);
}

async function confirm() {
  if (importing.value || loading.value || !selected.value.length) return;
  const request = version;
  const chosen = selected.value.slice();
  const blobs: Blob[] = [];
  let budget = batchBytes;
  panel.value?.focus({ preventScroll: true });
  importing.value = true;
  error.value = "";
  try {
    // Sequential IPC bounds peak transfer memory and preserves click order.
    for (const id of chosen) {
      const blob = await readClipboardImage(id, limit.value, false, budget);
      if (request !== version || chosen.length > props.remaining) return;
      budget -= blob.size;
      blobs.push(blob);
    }
    emit("add", blobs);
  } catch (cause) {
    if (request !== version) return;
    if (cause === tooLarge) {
      error.value = tr("每张最多 64 MiB，合计最多 128 MiB", "Up to 64 MiB per image, 128 MiB total");
    } else {
      remove(chosen[blobs.length]);
      error.value = tr("图片已不可用，请重新选择", "Image unavailable. Choose again.");
    }
  } finally {
    importing.value = false;
  }
}

watch(() => props.remaining, count => { selected.value = selected.value.slice(0, count); });
onMounted(() => { void load(limit.value); });
onBeforeUnmount(() => { version++; });
</script>

<template>
  <div class="clipboard-layer" @pointerdown.stop @pointerup.stop @pointermove.stop @click.self.stop="emit('close')"
    @wheel.stop @dblclick.stop @contextmenu.stop.prevent @keydown.stop="onKey" @keyup.stop>
    <section ref="panel" class="picker shot-shell" tabindex="-1" role="dialog" aria-modal="true"
      :aria-label="tr('从剪贴板选择图片', 'Choose clipboard images')" @click.stop>
      <header>
        <span>{{ tr('最近记录', 'Recent clips') }}</span>
        <div class="ranges" role="group" :aria-label="tr('剪贴板记录范围', 'Clipboard history range')">
          <button v-for="n in [20, 30, 50, 100]" :key="n" type="button" class="shot-button compact"
            :aria-pressed="n === limit" :class="{ chosen: n === limit }" :disabled="importing"
            @click="n !== limit && load(n)">{{ tr(`${n} 条`, String(n)) }}</button>
        </div>
        <ShotButton :icon="glyph.close" compact :label="tr('关闭', 'Close')" @click="emit('close')" />
      </header>
      <div v-if="loading" role="status" :aria-label="tr('读取中', 'Loading')"><controlGlyph.busy class="spinner" :size="18" /></div>
      <div v-if="error" role="alert">
        {{ error }}
        <button v-if="!ids.length" type="button" class="shot-button compact" @click="load(limit)">{{ tr('重试', 'Retry') }}</button>
      </div>
      <div v-if="ids.length" class="images">
        <button v-for="(id, i) in ids" :key="id" v-thumbnail v-memo="[i, urls.get(id), order.get(id), full, importing]"
          type="button" class="tile" :data-id="id" :aria-label="tr(`图片 ${i + 1}`, `Image ${i + 1}`)"
          :aria-pressed="order.has(id)" :aria-busy="!urls.has(id)" :disabled="importing || (full && !order.has(id))"
          @click="toggle(id)">
          <img v-if="urls.has(id)" :src="urls.get(id)" alt="" draggable="false" decoding="async" @error="remove(id)" />
          <span v-if="order.has(id)">{{ order.get(id) }}</span>
        </button>
      </div>
      <footer v-if="ids.length">
        <output>{{ tr('已选', 'Selected') }} {{ selected.length }} / {{ remaining }}</output>
        <ShotButton primary :aria-busy="importing" :icon="importing ? controlGlyph.busy : glyph.check" :disabled="importing || !selected.length"
          :label="tr('添加', 'Add')" @click="confirm">{{ importing ? tr('读取中', 'Loading') : tr('添加', 'Add') }}</ShotButton>
      </footer>
    </section>
  </div>
</template>

<style scoped>
/* The modal host is exactly one monitor, including its HUD scale. Anchor the
   range switcher so a different number of pictures never moves it mid-click. */
.clipboard-layer {
  position: absolute;
  inset: 0;
  z-index: 1;
  background: #0b132944;
  container: clipboard / inline-size;
}
.picker {
  position: absolute;
  inset: max(12px, 50% - 238px) 0 auto;
  width: min(432px, 100% - 24px);
  max-height: min(476px, 100% - 24px);
  margin-inline: auto;
  display: flex;
  flex-direction: column;
  overflow: auto;
  overscroll-behavior: contain;
  outline: none;
  font-variant-numeric: tabular-nums;
}
header, footer, [role=alert], [role=status] {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 12px 16px;
  flex-wrap: wrap;
}
header { font-size: 13px; font-weight: 600; }
.ranges {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  flex: 0 1 230px;
  min-width: 0;
  padding: 3px;
  gap: 2px;
  border-radius: 8px;
  background: var(--shot-hover);
}
.ranges button { padding-inline: 2px; min-width: 0; }
.ranges button:not(:disabled):hover { color: var(--shot-key); }
.ranges .chosen, .ranges .chosen:not(:disabled):hover {
  background: var(--shot-panel);
  color: var(--shot-key);
  font-weight: 600;
  box-shadow: 0 1px 4px #1626481a, 0 0 0 1px #364e780a;
}
.images {
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  grid-auto-rows: max-content;
  gap: 8px;
  padding: 2px 16px 12px;
}
.tile {
  position: relative;
  display: grid;
  place-items: center;
  overflow: hidden;
  border-radius: 8px;
  background: var(--shot-hover);
  aspect-ratio: 1;
  width: 100%;
}
.tile img { position: absolute; width: 100%; height: 100%; object-fit: contain; }
.tile::after {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  box-shadow: inset 0 0 0 1px #71819b26;
}
.tile:not(:disabled):hover::after { box-shadow: inset 0 0 0 1px var(--shot-line); }
.tile[aria-pressed=true]::after, .tile[aria-pressed=true]:hover::after {
  box-shadow: inset 0 0 0 2px var(--shot-primary), inset 0 0 0 3px var(--shot-panel);
}
.tile span {
  position: absolute;
  top: 6px;
  right: 6px;
  font-size: 11px;
  font-weight: 600;
  line-height: 19px;
  min-width: 19px;
  border-radius: 50%;
  color: white;
  background: var(--shot-primary);
  box-shadow: 0 0 0 1px #ffffffd9, 0 1px 3px #0003;
}
footer { color: var(--shot-muted); border-top: 1px solid var(--shot-border); }
footer .primary { padding-inline: 14px; }
[role=alert] button { color: var(--shot-key); }
[role=status] { justify-content: center; color: var(--shot-muted); }
@container clipboard (width < 396px) {
  header, footer { padding: 9px 10px; }
  .ranges { order: 1; flex-basis: 100%; }
  .images { grid-template-columns: repeat(3, minmax(0, 1fr)); padding-inline: 10px; }
}
@media (prefers-reduced-motion: no-preference) {
  .spinner, .primary[aria-busy=true] :deep(svg) { animation: spin .8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
}
</style>
