import { computed, ref, shallowRef, watch } from "vue";
import { getOcrErrorMessage, getOcrModelIssue } from "../../lib/ocrError";
import { tr } from "../text";
import { recognize } from "./actions";
import { indexWords, reviseWords, type WordBox } from "./ocrLayout";

function scanError(error: unknown) {
  const issue = getOcrModelIssue(error);
  if (issue) {
    return issue.kind === "repair"
      ? tr("请在设置中修复离线 OCR 模型", "Repair the offline OCR model in Settings")
      : tr("请先在设置中下载离线 OCR 模型", "Download the offline OCR model in Settings first");
  }
  return getOcrErrorMessage(error) === "OCR_UNSUPPORTED"
    ? tr("当前平台不支持离线 OCR", "Offline OCR is unavailable on this platform")
    : tr("文字识别失败", "Text recognition failed");
}

type Transcript = { text: string; boxes: WordBox[] };

export function useOcrDocument(image: () => HTMLCanvasElement) {
  const attempt = ref(0);
  const loading = ref(true);
  const error = ref("");
  const original = shallowRef<Transcript>();
  const current = shallowRef<Transcript>({ text: "", boxes: [] });
  const ready = computed(() => !!original.value);
  const modified = computed(() => current.value.text !== original.value?.text && ready.value);

  watch([image, attempt], async ([source], _, invalidate) => {
    // Native OCR may finish after closing, or after the parent supplied a new capture.
    let stale = false;
    invalidate(() => { stale = true; });
    loading.value = true;
    error.value = "";
    original.value = undefined;
    current.value = { text: "", boxes: [] };
    try {
      const result = await recognize(source);
      if (stale) return;
      const text = result.text.replace(/\r\n?/g, "\n");
      if (text.trim()) {
        original.value = { text, boxes: indexWords(text, result.words ?? [], source) };
        current.value = original.value;
      }
    } catch (cause) {
      if (!stale) error.value = scanError(cause);
    } finally {
      if (!stale) loading.value = false;
    }
  }, { immediate: true });

  function edit(text: string, caret: number) {
    if (!original.value || text === current.value.text) return;
    const before = current.value;
    current.value = text === original.value.text ? original.value
      : { text, boxes: reviseWords(before.boxes, before.text, text, caret) };
  }

  function reset() {
    if (original.value) current.value = original.value;
  }

  return { loading, error, ready, current, modified, edit, reset, retry: () => attempt.value++ };
}
