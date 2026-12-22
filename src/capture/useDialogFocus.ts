import { onBeforeUnmount, onMounted, ref } from "vue";

const focusable = "button:enabled,input:enabled:not([hidden]),select:enabled,textarea:enabled,[tabindex='0']";

// Dialogs share the capture WebView. Scope focus to the innermost panel so
// Tab cannot activate the editor behind it or dispose an in-progress crop.
export function useDialogFocus(close: () => void) {
  const panel = ref<HTMLElement>();
  const previous = document.activeElement as HTMLElement | null;
  onMounted(() => panel.value?.focus({ preventScroll: true }));
  onBeforeUnmount(() => previous?.focus?.({ preventScroll: true }));

  function onKey(event: KeyboardEvent) {
    if (event.isComposing || event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key !== "Tab" || !panel.value) return;
    const controls = Array.from(panel.value.querySelectorAll<HTMLElement>(focusable));
    const index = controls.findIndex(node => node === document.activeElement);
    if (index < 0 || index === (event.shiftKey ? 0 : controls.length - 1)) {
      event.preventDefault();
      controls[event.shiftKey ? controls.length - 1 : 0]?.focus();
    }
  }
  return { panel, onKey };
}
