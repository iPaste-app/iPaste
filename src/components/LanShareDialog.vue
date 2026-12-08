<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from "vue";
import { Check, Copy, X } from "lucide-vue-next";
import { useLanShare } from "../composables/useLanShare";
import { t } from "../i18n";
import type { ShareTarget } from "../lib/lanShare";

const props = defineProps<{ item: ShareTarget }>();
const emit = defineEmits<{ dismiss: []; ended: [] }>();
const dialog = ref<HTMLElement | null>(null);
const { share, busy, error, copied, active, countdown, qrSource, start, stop, copyLink } = useLanShare(props.item);
const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;

onMounted(async () => {
  await nextTick();
  dialog.value?.focus({ preventScroll: true });
});
onUnmounted(() => {
  if (previousFocus?.isConnected) previousFocus.focus({ preventScroll: true });
});

function trapFocus(event: KeyboardEvent) {
  if (event.key !== "Tab") return;
  const controls = dialog.value?.querySelectorAll<HTMLElement>('button:not(:disabled), [tabindex="0"]');
  if (!controls?.length) return;
  const first = controls[0];
  const last = controls[controls.length - 1];
  if (event.shiftKey && (document.activeElement === first || document.activeElement === dialog.value)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (document.activeElement === last || document.activeElement === dialog.value)) {
    event.preventDefault();
    first.focus();
  }
}

function selectLink(event: FocusEvent) {
  const target = event.currentTarget;
  const selection = window.getSelection();
  if (!(target instanceof HTMLElement) || !selection) return;
  const range = document.createRange();
  range.selectNodeContents(target);
  selection.removeAllRanges();
  selection.addRange(range);
}

async function endShare() {
  if (!share.value || busy.value) return;
  await stop();
  if (!share.value && !error.value) emit("ended");
}

defineExpose({ handleNativeEnter: () => { if (active.value && !busy.value) void copyLink(); } });
</script>

<template>
  <div class="share-backdrop" @click.stop @click.self="emit('dismiss')" @contextmenu.prevent>
    <section
      ref="dialog"
      class="share-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="share-title"
      tabindex="-1"
      @keydown="trapFocus"
      @keydown.esc.stop.prevent="emit('dismiss')"
    >
      <header>
        <h2 id="share-title">{{ t('share.title') }}</h2>
        <span v-if="active" class="share-countdown">{{ t('share.remaining', { time: countdown }) }}</span>
        <button class="share-close" type="button" :aria-label="t('common.close')" @click="emit('dismiss')">
          <X :size="18" aria-hidden="true" />
        </button>
      </header>

      <div class="share-body">
        <template v-if="active && share">
          <img class="share-qr" :src="qrSource" :alt="t('share.qr')" width="224" height="224" draggable="false">
          <p class="share-hint">{{ t('share.networkHint') }}</p>
          <div class="share-link-group">
            <div
              class="share-link"
              role="textbox"
              aria-readonly="true"
              aria-multiline="true"
              :aria-label="t('share.link')"
              tabindex="0"
              @focus="selectLink"
            >{{ share.url }}</div>
            <button class="share-copy" type="button" :disabled="busy" :aria-label="t('share.copyLink')" @click="copyLink">
              <Check v-if="copied" :size="15" aria-hidden="true" />
              <Copy v-else :size="15" aria-hidden="true" />
              <span aria-live="polite">{{ t(copied ? 'share.copied' : 'share.copyLink') }}</span>
            </button>
          </div>
        </template>
        <p v-else-if="busy" class="share-state" role="status">{{ t('share.preparing') }}</p>
        <p v-else-if="!error" class="share-state" role="status">{{ t('share.ended') }}</p>

        <p v-if="error" class="share-error" role="alert">{{ error }}</p>
      </div>

      <footer>
        <template v-if="active">
          <p>{{ t('share.keepAlive') }}</p>
          <button class="share-stop" type="button" :disabled="busy" @click="endShare">{{ t('share.stop') }}</button>
        </template>
        <button v-else-if="error" class="share-copy" type="button" :disabled="busy" @click="start">{{ t('share.retry') }}</button>
        <button v-else class="share-secondary" type="button" @click="emit('dismiss')">{{ t('common.close') }}</button>
      </footer>
    </section>
  </div>
</template>

<style scoped>
.share-backdrop {
  position: fixed;
  inset: 0;
  z-index: 96;
  display: grid;
  place-items: center;
  padding: 12px;
  background: rgb(15 23 42 / 30%);
  backdrop-filter: blur(6px);
}
.share-dialog {
  width: min(100%, 372px);
  max-height: calc(100dvh - 24px);
  overflow-y: auto;
  border: 1px solid #dbe1e9;
  border-radius: 14px;
  background: #fff;
  box-shadow: 0 18px 48px rgb(15 23 42 / 18%);
  outline: none;
}
header, footer, .share-link-group {
  display: flex;
  align-items: center;
  gap: 8px;
}
header { padding: 10px 12px 0 16px; }
h2 { flex: 1; margin: 0; font-size: 15px; font-weight: 650; }
.share-dialog button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  border: 0;
  border-radius: 7px;
  font: inherit;
  font-size: 12px;
  line-height: 1.4;
}
button:active:not(:disabled) { transform: scale(0.98); }
button:disabled { opacity: 0.5; cursor: default; }
.share-dialog .share-close { width: 30px; height: 30px; flex: none; padding: 0; color: #64748b; }
.share-close:hover { background: #f1f5f9; }
.share-countdown {
  color: var(--theme-accent-text);
  background: var(--theme-accent-soft);
  padding: 3px 7px;
  border-radius: 6px;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
.share-body { padding: 8px 16px 12px; text-align: center; }
.share-qr {
  display: block;
  width: min(100%, clamp(144px, 35dvh, 200px));
  height: auto;
  aspect-ratio: 1;
  margin: auto;
  background: white;
  image-rendering: pixelated;
}
.share-hint, footer p {
  margin: 4px 0 0;
  color: #64748b;
  font-size: 12px;
  line-height: 1.5;
}
.share-link-group {
  margin-top: 10px;
  padding: 4px 4px 4px 9px;
  background: #f8fafc;
  border: 1px solid #e2e8f0;
  border-radius: 9px;
}
.share-link {
  flex: 1;
  min-width: 0;
  color: #475569;
  font: 12px/1.4 ui-monospace, Consolas, monospace;
  text-align: left;
  overflow-wrap: anywhere;
  user-select: text;
}
.share-link:focus-visible { outline: 2px solid var(--theme-accent); outline-offset: 1px; }
.share-dialog .share-copy { padding: 7px 9px; color: white; background: var(--theme-accent-hover); }
.share-dialog .share-copy:hover { background: var(--theme-accent-text); }
.share-state { margin: 24px 0; color: #64748b; font-size: 14px; }
.share-error { margin: 8px 0 0; color: #b91c1c; font-size: 12px; overflow-wrap: anywhere; }
footer { justify-content: flex-end; padding: 9px 16px; border-top: 1px solid #e2e8f0; }
footer p { flex: 1; margin: 0; font-size: 11px; }
.share-dialog :is(.share-stop, .share-secondary) { padding: 6px 9px; color: #475569; background: #f1f5f9; }
.share-dialog .share-stop:hover { color: #b91c1c; background: #fef2f2; }
</style>
