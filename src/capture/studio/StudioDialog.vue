<script setup lang="ts">
import { computed, ref, shallowRef, watch } from "vue";
import { glyph } from "../glyphs";
import { controlGlyph } from "../controls/glyphs";
import { newCanvas } from "../frame";
import { fitsCanvas } from "../geometry.ts";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import { useDialogFocus } from "../useDialogFocus";
import ClipboardImages from "./ClipboardImages.vue";
import StudioInspector from "./StudioInspector.vue";
import StudioParts from "./StudioParts.vue";
import StudioPreview from "./StudioPreview.vue";
import { arrange, defaults, paint } from "./composition";
import { acceptedImages, useStudioImages } from "./useStudioImages";

const props = defineProps<{ image: HTMLCanvasElement; mode: "style" | "join" }>();
const emit = defineEmits<{ close: []; apply: [canvas: HTMLCanvasElement] }>();
const join = props.mode === "join";
const { images, reading, issue, addImages, reorder, cancel } = useStudioImages(props.image);
const settings = shallowRef(defaults(props.image, join));
const size = computed(() => arrange(images.value, settings.value));
const oversized = computed(() => !fitsCanvas(size.value));
const fileInput = ref<HTMLInputElement>();
const { panel, onKey } = useDialogFocus(close);
const previewError = ref(false);
const failure = ref("");
const importMessages = {
  count: tr("最多可拼接 24 张图片", "Choose up to 24 images in total"),
  format: tr("请选择 PNG、JPG、WebP、GIF 或 BMP 图片", "Choose a PNG, JPG, WebP, GIF or BMP image"),
  bytes: tr("每张图片不能超过 64 MB", "Each file must be 64 MB or smaller"),
  pixels: tr("图片尺寸或总像素过大", "Image dimensions or combined pixel count exceed the limit"),
  decode: tr("无法读取图片，请重新选择", "Could not read the image. Choose another file."),
};
const message = computed(() => {
  if (issue.value) return importMessages[issue.value];
  if (oversized.value) return tr("成品尺寸过大，请调整布局或留白", "Image too large. Adjust the layout or padding.");
  if (previewError.value) return tr("无法绘制预览", "Preview unavailable");
  return failure.value;
});
const disabled = computed(() => reading.value || oversized.value || previewError.value || (join && images.value.length < 2));
const applyLabel = join ? tr("合并并继续编辑", "Flatten and edit") : tr("应用并继续编辑", "Apply and edit");
watch([images, settings], () => { failure.value = ""; });
watch(reading, busy => { if (busy) panel.value?.focus({ preventScroll: true }); });

function addFiles(event: Event) {
  const input = event.target as HTMLInputElement;
  const files = Array.from(input.files ?? []);
  input.value = "";
  void addImages(files);
}
function reset() {
  settings.value = defaults(props.image, join);
  issue.value = undefined;
}
function apply() {
  if (disabled.value) return;
  let result: HTMLCanvasElement | undefined;
  try {
    result = newCanvas(size.value);
    paint(result, images.value, settings.value);
  } catch (cause) {
    if (result) result.width = 0;
    failure.value = cause instanceof Error ? cause.message : String(cause);
    return;
  }
  emit("apply", result);
}
function close() {
  cancel();
  emit("close");
}
</script>

<template>
  <div class="shade" @pointerdown.self="close" @keydown.stop="onKey" @keyup.stop @wheel.stop @contextmenu.stop>
    <section ref="panel" class="studio shot-shell" role="dialog" aria-modal="true" aria-labelledby="studio-heading" tabindex="-1">
      <header>
        <component :is="join ? glyph.join : glyph.style" :size="19" />
        <h2 id="studio-heading">{{ join ? tr('拼图', 'Combine images') : tr('美化', 'Style image') }}</h2>
        <span v-if="join" class="count">{{ images.length }} / 24</span>
        <span class="spacer" />
        <div v-if="join" class="sources" role="group" :aria-label="tr('添加图片', 'Add images')">
          <input ref="fileInput" type="file" multiple :accept="acceptedImages" hidden @change="addFiles" />
          <ShotButton :icon="glyph.insert" :label="tr('添加本地图片', 'Add local images')"
            :data-tooltip="tr('添加本地图片', 'Add local images')" :disabled="reading || images.length >= 24" @click="fileInput?.click()">
            <span>{{ tr('本地图片', 'From files') }}</span>
          </ShotButton>
          <ClipboardImages :remaining="24 - images.length" :busy="reading" @add="addImages" />
        </div>
        <span v-if="join" class="shot-divider" />
        <ShotButton :icon="glyph.reset" :label="tr('重置样式与布局', 'Reset style and layout')" @click="reset" />
        <ShotButton :icon="glyph.close" :label="tr('关闭', 'Close')" @click="close" />
      </header>
      <div class="workspace">
        <StudioPreview :images="images" :settings="settings" :size="size" @error="previewError = $event" />
        <div class="controls">
          <StudioParts v-if="join" :images="images" :busy="reading" @reorder="reorder" />
          <StudioInspector v-model="settings" :join="join" :count="images.length" />
        </div>
      </div>
      <footer>
        <div v-if="reading" role="status">
          <controlGlyph.busy class="spinner" :size="16" />{{ tr('读取中', 'Loading') }}
          <button type="button" @click="cancel">{{ tr('取消', 'Cancel') }}</button>
        </div>
        <div v-else-if="message" role="alert">
          <controlGlyph.alert :size="16" />{{ message }}
          <ShotButton v-if="issue" compact :icon="glyph.close" :label="tr('关闭提示', 'Dismiss')" @click="issue = undefined" />
        </div>
        <output v-else><glyph.screen :size="16" />{{ size.width }} × {{ size.height }} px</output>
        <ShotButton :icon="glyph.check" primary :label="applyLabel" :disabled="disabled" @click="apply">{{ applyLabel }}</ShotButton>
      </footer>
    </section>
  </div>
</template>

<style scoped>
/* This box is the current monitor in HUD units, not the virtual desktop. */
.shade {
  position: absolute;
  inset: 0;
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  place-items: center;
  background: #0b132966;
  container: studio / size;
  cursor: default;
}
.studio {
  width: min(968px, 96%);
  height: min(654px, 94%);
  display: flex;
  flex-direction: column;
  outline: none;
  font-variant-numeric: tabular-nums;
  color-scheme: light;
}
header, footer { display: flex; flex: none; align-items: center; gap: 4px; padding: 11px 14px 11px 20px; }
header > svg { margin-right: 5px; color: var(--shot-key); }
h2 { min-width: 0; font-size: 14px; font-weight: 650; overflow-wrap: anywhere; }
.count { margin-left: 5px; color: var(--shot-muted); }
.spacer { flex: 1; }
.sources { display: flex; align-items: center; gap: 4px; }
.sources :deep(.shot-button) { color: var(--shot-key); padding-inline: 10px; }
.sources :deep(.shot-button:not(:disabled):hover) { background: var(--shot-active); }
.sources :deep(svg) { width: 18px; height: 18px; }
.workspace {
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr) clamp(288px, 33%, 320px);
  min-height: 0;
  min-width: 0;
  flex: 1;
  border-block: 1px solid var(--shot-border);
}
.controls {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  gap: 18px;
  padding: 18px 19px;
  overflow-y: auto;
  overscroll-behavior: contain;
  container-type: inline-size;
  border-left: 1px solid var(--shot-border);
}
.controls > * { min-width: 0; flex: none; }
footer { justify-content: space-between; gap: 10px; color: var(--shot-muted); }
footer > :first-child { display: flex; align-items: center; min-width: 0; gap: 7px; overflow-wrap: anywhere; }
footer > .primary { padding-inline: 15px; }
[role=status] button { color: var(--shot-key); }
[role=alert] { color: #d4374d; }
.spinner { animation: reading .8s linear infinite; }
@keyframes reading { to { transform: rotate(1turn); } }
@media (prefers-color-scheme: dark) {
  .studio { color-scheme: dark; }
  [role=alert] { color: #ff97a5; }
}
@container studio (width < 640px) {
  .workspace { grid-template: minmax(0, 45%) minmax(0, 1fr) / minmax(0, 1fr); }
  .controls { padding: 14px; border-left: 0; border-top: 1px solid var(--shot-border); }
}
@container studio (width < 480px) or (height < 520px) {
  header, footer { padding: 6px 8px 6px 12px; }
  footer > .primary { padding-inline: 8px; }
}
@container studio (width < 510px) {
  .sources :deep(.shot-button) { padding: 0; }
  .sources :deep(span), .shot-divider { display: none; }
}
@container studio (width < 380px) {
  header > svg, .count, output svg { display: none; }
  footer { gap: 4px; font-size: 11px; }
}
</style>
