<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from "vue";
import { controlGlyph } from "../controls/glyphs";
import { glyph, icon } from "../glyphs";
import ShotButton from "../ShotButton.vue";
import { tr } from "../text";
import OcrImage from "./OcrImage.vue";
import type { TextSelection } from "./ocrLayout";
import { useOcrDocument } from "./useOcrDocument";

const pencil = icon("M3 13.5 13.2 3.3q1.55-1.55 3.1 0l.4.4q1.55 1.55 0 3.1L6.5 17l-4 .5ZM11.8 4.7l3.5 3.5M10.8 17h6.5");
const props = defineProps<{ image: HTMLCanvasElement; busy: boolean }>();
const emit = defineEmits<{ copy: [text: string] }>();
const { loading, error, ready, current, modified, edit, reset, retry } = useOcrDocument(() => props.image);
const preview = ref<InstanceType<typeof OcrImage>>();
const field = ref<HTMLTextAreaElement>();
const meter = ref<HTMLElement>();
const status = ref<HTMLElement>();
const retryButton = ref<HTMLButtonElement>();
const editing = ref(false);
const selection = shallowRef<TextSelection>({ start: 0, end: 0 });
const selected = computed(() => current.value.text.slice(selection.value.start, selection.value.end));
const partial = computed(() => selected.value.length > 0 && selected.value.length < current.value.text.length);
const count = computed(() => {
  const text = selected.value || current.value.text;
  const n = /[\uD800-\uDBFF]/.test(text) ? Array.from(text).length : text.length;
  return selected.value ? tr(`已选 ${n} 字`, `${n} selected`) : tr(`${n} 字`, `${n} characters`);
});

watch(loading, pending => {
  if (pending) {
    editing.value = false;
    selection.value = { start: 0, end: 0 };
    // The retry button is removed while scanning. Keep Escape/Tab in the dialog.
    status.value?.focus({ preventScroll: true });
  } else if (!document.activeElement?.closest(".ocr-source")) {
    (field.value ?? retryButton.value)?.focus({ preventScroll: true });
  }
}, { flush: "post" });

// setSelectionRange doesn't consistently scroll a wrapped textarea. Measure just
// the moving endpoint, and only when the result actually overflows the field.
function revealText(el: HTMLTextAreaElement, index: number) {
  const mirror = meter.value;
  if (!mirror || el.scrollHeight <= el.clientHeight) return;
  mirror.style.width = `${el.clientWidth}px`;
  if (mirror.textContent !== el.value) mirror.textContent = el.value;
  const range = document.createRange();
  range.setStart(mirror.firstChild!, index);
  range.collapse(true);
  const bounds = mirror.getBoundingClientRect();
  const y = (range.getBoundingClientRect().top - bounds.top) * mirror.clientHeight / bounds.height;
  if (y < el.scrollTop + 6 || y > el.scrollTop + el.clientHeight - 28) el.scrollTop = Math.max(0, y - el.clientHeight / 2);
}

function select(span: TextSelection) {
  const el = field.value;
  if (!el || props.busy) return;
  const { start, end, backward } = span;
  if (document.activeElement !== el) el.focus({ preventScroll: true });
  if (el.selectionStart === start && el.selectionEnd === end && (el.selectionDirection === "backward") === !!backward) {
    readSelection();
    return;
  }
  selection.value = span;
  el.setSelectionRange(start, end, backward ? "backward" : "forward");
  if (partial.value) revealText(el, backward ? start : end - 1);
}

function readSelection() {
  const el = field.value;
  if (!el || el.value !== current.value.text) return;
  const start = el.selectionStart, end = el.selectionEnd, backward = el.selectionDirection === "backward";
  const old = selection.value;
  if (old.start === start && old.end === end && !!old.backward === backward) return;
  selection.value = { start, end, backward };
  if (partial.value) preview.value?.revealSelection(selection.value);
}

function input() {
  const el = field.value!;
  edit(el.value, el.selectionStart);
  readSelection();
}

async function restore() {
  reset();
  await nextTick();
  select({ start: 0, end: 0 });
}

function copy(all = false) {
  if (props.busy) return;
  readSelection();
  const text = all ? current.value.text : selected.value;
  if (text) emit("copy", text);
}
</script>

<template>
  <div class="ocr-workspace">
    <OcrImage ref="preview" :image="image" :boxes="current.boxes" :selection="selection" @select="select" />
    <div class="ocr-transcript" :aria-busy="loading">
      <template v-if="ready">
        <div class="ocr-actions" @pointerdown.prevent>
          <span class="ocr-count" :class="{ 'has-selection': selected }">{{ count }}</span>
          <ShotButton v-if="modified" compact :icon="glyph.reset" :label="tr('还原识别结果', 'Restore original text')" :disabled="busy" @click="restore" />
          <ShotButton compact :icon="controlGlyph.selectText" :label="tr('全选', 'Select all')" :disabled="busy || !current.text"
            @click="select({ start: 0, end: current.text.length })">{{ tr("全选", "Select all") }}</ShotButton>
          <ShotButton compact :icon="editing ? glyph.check : pencil" :active="editing" :disabled="busy"
            :label="editing ? tr('完成校对', 'Finish editing') : tr('校对', 'Edit text')" @click="editing = !editing; field?.focus()">
            {{ editing ? tr("完成", "Done") : tr("校对", "Edit") }}
          </ShotButton>
        </div>
        <div class="ocr-page">
          <textarea ref="field" class="ocr-content" :value="current.text" :readonly="!editing || busy" spellcheck="false"
            :aria-label="tr('识别结果', 'Recognized text')" @input="input" @select="readSelection" @selectionchange="readSelection"
            @pointermove="($event.buttons & 1) && readSelection()" @pointerup="readSelection" @keyup="readSelection" @copy.prevent="copy()" />
          <div ref="meter" class="ocr-content ocr-measure" aria-hidden="true" />
        </div>
        <footer @pointerdown.prevent>
          <button v-if="partial" type="button" class="co-secondary" :disabled="busy" @click="copy(true)">{{ tr("复制全部", "Copy all") }}</button>
          <button type="button" class="co-primary" :disabled="busy || !current.text" @click="copy(!partial)">
            <controlGlyph.busy v-if="busy" class="co-spin" :size="16" /><controlGlyph.copy v-else :size="16" />
            {{ partial ? tr("复制所选", "Copy selection") : tr("复制全部", "Copy all") }}
          </button>
        </footer>
      </template>
      <div v-else ref="status" class="co-status" tabindex="-1" :role="error ? 'alert' : 'status'">
        <template v-if="loading">
          <controlGlyph.busy class="co-spin" :size="24" />{{ tr("正在识别文字…", "Recognizing text…") }}
        </template>
        <template v-else>
          <controlGlyph.alert v-if="error" :size="25" /><controlGlyph.selectText v-else :size="25" />
          {{ error || tr("未识别到文字", "No text detected") }}
          <button ref="retryButton" type="button" class="co-secondary" @click="retry"><glyph.retake :size="15" />{{ tr("重试", "Retry") }}</button>
        </template>
      </div>
    </div>
  </div>
</template>
