import { onScopeDispose, reactive, ref, shallowRef } from "vue";
import { d } from "../documents/labels";
import { t } from "../i18n";
import { getShortcutErrorMessage, shortcutConflictMessage } from "../lib/shortcutError";
import { desktopPlatform } from "../lib/platform";
import { readShortcutStroke, shortcutDefaults, shortcutsEqual, type ShortcutStroke, type ShortcutTarget } from "../lib/shortcuts";
import { useIpasteStore } from "../stores/ipasteStore";

export function useShortcutRecorder({ inMainPanel = false, livePreview = false } = {}) {
  const store = useIpasteStore();
  // The main panel already subscribes via store.bindEvents().
  const subscription = !inMainPanel && store.listenForSettings().catch(error => {
    console.error("[iPaste] Could not listen for shortcut changes:", error);
  });
  const { isMacOs: isMac } = desktopPlatform();
  const bindings = {
    panel: { read: () => store.shortcut, write: (value: string) => store.updateShortcut(value) },
    appCenter: { read: () => store.appCenterShortcut, write: (value: string) => store.updateAppCenterShortcut(value) },
    document: { read: () => store.documentShortcut, write: (value: string) => store.updateDocumentShortcut(value) },
    authenticator: { read: () => store.authenticatorShortcut, write: (value: string) => store.updateAuthenticatorShortcut(value) },
    capture: { read: () => store.captureShortcut, write: (value: string) => store.updateCaptureShortcut(value) },
  };
  const targets = Object.keys(bindings) as ShortcutTarget[];
  const drafts = reactive<Partial<Record<ShortcutTarget, string>>>({});
  const recording = ref<ShortcutTarget | null>(null);
  const stroke = shallowRef<ShortcutStroke>();
  const saving = ref<ShortcutTarget | null>(null);
  const feedback = ref<{ target: ShortcutTarget; text: string; error: boolean } | null>(null);
  let pause: Promise<void> | null = null;
  let restoring: Promise<boolean> | null = null;
  let releaseLock: (() => void) | undefined;
  let recordingRequest = 0;
  let ready = false;
  const lockName = "ipaste-shortcut-recording";

  function valueFor(target: ShortcutTarget) {
    return drafts[target] ?? bindings[target].read();
  }

  function conflict(target: ShortcutTarget, value: string) {
    const other = targets.find(id => id !== target && shortcutsEqual(value, bindings[id].read(), isMac));
    if (!other) return "";
    const pair = [target, other];
    if (pair.includes("capture") || pair.includes("authenticator")) return shortcutConflictMessage(value);
    return pair.includes("document") ? d("duplicateShortcut") : t("settings.shortcuts.duplicate");
  }

  function canSave(target: ShortcutTarget) {
    const value = valueFor(target);
    return Boolean(value && !saving.value && !shortcutsEqual(value, bindings[target].read(), isMac) && !conflict(target, value));
  }

  function reportError(target: ShortcutTarget, error: unknown, shortcut?: string) {
    console.error("[iPaste] Shortcut update failed:", error);
    feedback.value = { target, text: getShortcutErrorMessage(error, shortcut), error: true };
  }

  function pauseNativeShortcuts() {
    if (!navigator.locks) return store.setAppShortcutEnabled(false);
    // All windows pause the same native registrations. Keep ownership until resume finishes.
    return new Promise<void>((paused, reject) => {
      void navigator.locks.request(lockName, async () => {
        await store.setAppShortcutEnabled(false);
        await new Promise<void>(release => {
          releaseLock = release;
          paused();
        });
      }).catch(reject);
    });
  }

  function resumeNativeShortcuts() {
    const resume = () => store.setAppShortcutEnabled(true);
    // A retry after a failed resume needs to acquire ownership again.
    return navigator.locks && !releaseLock ? navigator.locks.request(lockName, resume) : resume();
  }

  function stopRecording() {
    const target = recording.value ?? feedback.value?.target;
    recordingRequest++;
    recording.value = null;
    stroke.value = undefined;
    ready = false;
    window.removeEventListener("keydown", recordKey, true);
    window.removeEventListener("keyup", releaseKey, true);
    window.removeEventListener("blur", stopRecording);
    if (restoring) return restoring;
    if (!pause) return Promise.resolve(true);
    // A window can close while the native pause is still pending.
    restoring = pause.then(resumeNativeShortcuts)
      .then(() => { pause = null; return true; })
      .catch((error) => {
        if (target) reportError(target, error);
        return false;
      })
      .finally(() => {
        releaseLock?.();
        releaseLock = undefined;
        restoring = null;
      });
    return restoring;
  }

  async function startRecording(target: ShortcutTarget, firstKey?: KeyboardEvent) {
    if (recording.value || saving.value) return;
    const request = ++recordingRequest;
    recording.value = target;
    feedback.value = null;
    // Show input immediately while native registration is being paused. A complete
    // chord is only accepted once this window owns the recording lock.
    if (inMainPanel || livePreview) window.addEventListener("keydown", recordKey, true);
    if (livePreview) window.addEventListener("keyup", releaseKey, true);
    if (firstKey) recordKey(firstKey);
    window.addEventListener("blur", stopRecording);
    if (restoring) await restoring;
    if (request !== recordingRequest) return;
    try {
      pause = pauseNativeShortcuts();
      await pause;
      if (request !== recordingRequest) return;
      ready = true;
      if (!inMainPanel && !livePreview) window.addEventListener("keydown", recordKey, true);
      acceptStroke();
    } catch (error) {
      pause = null;
      void stopRecording();
      reportError(target, error);
    }
  }

  function cancelRecording() {
    if (!recording.value) return false;
    feedback.value = null;
    void stopRecording();
    return true;
  }

  function recordKey(event: KeyboardEvent) {
    const target = recording.value;
    if (!target) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (event.key === "Escape" && !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey) {
      cancelRecording();
      return;
    }
    if ((!ready && !livePreview) || event.repeat || event.isComposing) return;
    stroke.value = readShortcutStroke(event);
    feedback.value = stroke.value.kind === "invalid"
      ? { target, text: t("settings.shortcuts.invalid"), error: true }
      : null;
    acceptStroke();
  }

  function releaseKey(event: KeyboardEvent) {
    if (stroke.value?.kind !== "modifiers") return;
    const next = readShortcutStroke(event);
    if (next.kind === "modifiers") stroke.value = next;
  }

  function acceptStroke() {
    if (!ready || !recording.value || stroke.value?.kind !== "complete") return;
    setDraft(recording.value, stroke.value.keys.join("+"));
    void stopRecording();
  }

  function setDraft(target: ShortcutTarget, value: string) {
    drafts[target] = value;
    const text = conflict(target, value);
    feedback.value = text ? { target, text, error: true } : null;
  }

  function hasDraft(target: ShortcutTarget) {
    return drafts[target] !== undefined;
  }

  function discardDraft(target: ShortcutTarget) {
    if (saving.value) return;
    if (recording.value === target) cancelRecording();
    if (feedback.value?.target === target) feedback.value = null;
    delete drafts[target];
  }

  function restoreDefault(target: ShortcutTarget) {
    void stopRecording();
    setDraft(target, shortcutDefaults[target]);
  }

  async function save(target: ShortcutTarget) {
    if (saving.value) return;
    saving.value = target;
    try {
      if (!(await stopRecording())) return;
      const value = valueFor(target);
      setDraft(target, value);
      if (feedback.value?.error) return;
      await bindings[target].write(value);
      delete drafts[target];
      feedback.value = { target, text: t("settings.shortcuts.saved"), error: false };
    } catch (error) {
      reportError(target, error, valueFor(target));
    } finally {
      saving.value = null;
    }
  }

  onScopeDispose(() => {
    void stopRecording();
    if (subscription) void subscription.then(unlisten => unlisten?.());
  });
  return {
    recording, stroke, saving, feedback, valueFor, canSave, startRecording, cancelRecording,
    hasDraft, discardDraft, restoreDefault, save,
  };
}
