<script setup lang="ts">
import { computed, ref } from "vue";
import { glyph } from "../glyphs";
import { tr } from "../text";
import { useDialogFocus } from "../useDialogFocus";
import { copyText, saveTo } from "./actions";
import DestinationPicker from "./DestinationPicker.vue";
import OcrText from "./OcrText.vue";
import "./output.css";
import "./ocr.css";

type Mode = "ocr" | "category" | "document";
const props = defineProps<{ mode: Mode; image: HTMLCanvasElement; standalone?: boolean }>();
const emit = defineEmits<{ close: []; done: [] }>();
const heading = computed(() => ({
  ocr: { icon: glyph.ocr, label: tr("提取文字", "Extract text") },
  category: { icon: glyph.category, label: tr("保存到分类", "Save to category") },
  document: { icon: glyph.document, label: tr("插入轻文档", "Insert into document") },
})[props.mode]);
const { panel, onKey } = useDialogFocus(close);
const failure = ref("");
const saving = ref(false);

function close() {
  if (!saving.value) emit("close");
}

async function submit(task: () => Promise<void>) {
  if (saving.value) return;
  saving.value = true;
  failure.value = "";
  try {
    await task();
    emit("done");
  } catch (error) {
    if (error === "DOC_UNAVAILABLE") {
      failure.value = tr("轻文档已被移除，请重新选择", "Document unavailable. Choose another document.");
    } else if (error instanceof Error) {
      failure.value = error.message;
    } else {
      failure.value = props.mode === "ocr"
        ? tr("复制失败，请重试", "Could not copy text. Try again.")
        : tr("保存失败，请重试", "Could not save the image. Try again.");
    }
  } finally {
    saving.value = false;
  }
}

function save(id: string, categoryName?: string) {
  const { mode, image } = props;
  if (mode === "category" || mode === "document") void submit(() => saveTo(mode, image, id, categoryName));
}
</script>

<template>
  <div class="capture-output" :class="{ 'co-standalone': standalone }"
    @pointerdown.stop @pointermove.stop @pointerup.stop @click.self.stop="!standalone && close()"
    @wheel.stop @contextmenu.stop @keydown.stop="onKey" @keyup.stop @dblclick.stop>
    <section ref="panel" class="co-panel" :class="`co-${mode}`" role="dialog" aria-modal="true"
      :aria-label="heading.label" tabindex="-1" @click.stop>
      <header>
        <component :is="heading.icon" :size="18" />
        <h2>{{ heading.label }}</h2>
        <button type="button" :aria-label="tr('关闭', 'Close')" class="co-icon" :disabled="saving" @click="close"><glyph.close :size="17" /></button>
      </header>
      <OcrText v-if="mode === 'ocr'" :image="image" :busy="saving" @copy="text => submit(() => copyText(text))" />
      <DestinationPicker v-else :mode="mode" :busy="saving" @save="save" />
      <p v-if="failure" class="co-error" role="alert">{{ failure }}</p>
    </section>
  </div>
</template>
