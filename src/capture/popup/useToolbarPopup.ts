import { onBeforeUnmount, useId, watch, type Ref } from "vue";
import { dismissTooltipWithin } from "../../lib/tooltips";

export interface OpenPopup {
  kind: "tools" | "actions";
  trigger: HTMLButtonElement;
  edge?: "first" | "last";
}

export function useToolbarPopup(
  active: Ref<OpenPopup | undefined>, main: Ref<HTMLElement | undefined>, popup: Ref<HTMLElement | undefined>,
) {
  const id = useId();
  function dismissHints() {
    dismissTooltipWithin(main.value ?? null);
    dismissTooltipWithin(popup.value ?? null);
  }
  function close(restore = true) {
    if (!active.value) return;
    // Restore while the trigger's tooltip is still suppressed, before the next DOM patch.
    if (restore) active.value.trigger.focus({ preventScroll: true });
    active.value = undefined;
  }
  function trigger(kind: OpenPopup["kind"], label: string) {
    const expanded = active.value?.kind === kind;
    return {
      label, id: `${id}-${kind}`, "aria-haspopup": "menu", "aria-expanded": expanded,
      "aria-controls": expanded ? id : undefined, "data-tooltip": active.value ? null : label,
      onClick(event: MouseEvent) {
        if (active.value?.kind === kind) close();
        else active.value = { kind, trigger: event.currentTarget as HTMLButtonElement };
      },
      onKeydown(event: KeyboardEvent) {
        if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
        event.preventDefault();
        event.stopPropagation();
        active.value = { kind, trigger: event.currentTarget as HTMLButtonElement, edge: event.key === "ArrowUp" ? "last" : "first" };
      },
    };
  }
  function keydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopImmediatePropagation();
      close();
    } else if (event.key === "Tab") {
      // Let native Tab/Shift+Tab continue from the trigger, not the end of the popup.
      close();
    }
  }
  const blur = () => close(false);
  watch(active, (overlay, _, cleanup) => {
    dismissHints();
    if (!overlay) return;
    window.addEventListener("keydown", keydown, { capture: true });
    window.addEventListener("blur", blur);
    cleanup(() => {
      window.removeEventListener("keydown", keydown, { capture: true });
      window.removeEventListener("blur", blur);
    });
  }, { flush: "sync" });
  onBeforeUnmount(dismissHints);

  function dockPress(event: PointerEvent) {
    // Let both menu triggers and the options toggle switch panels on click.
    if (active.value && event.button === 0 && !(event.target as Element).closest("[aria-expanded]")) close(false);
  }
  function dismiss(event: MouseEvent) {
    if (!active.value) return;
    event.preventDefault();
    event.stopPropagation();
    close();
  }
  return { id, trigger, close, dockPress, dismiss };
}
