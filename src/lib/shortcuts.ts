export const shortcutDefaults = {
  panel: "CommandOrControl+Shift+V",
  appCenter: "CommandOrControl+Shift+A",
  document: "CommandOrControl+Alt+N",
  authenticator: "CommandOrControl+Alt+A",
  capture: "Alt+S",
} as const;

export type ShortcutTarget = keyof typeof shortcutDefaults;

const specialKeys = new Set([
  "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowUp", "Backspace", "Delete",
  "Enter", "Escape", "Home", "End", "Insert", "PageUp", "PageDown", "Space", "Tab",
]);

export type ShortcutStroke = {
  kind: "modifiers" | "complete" | "invalid";
  keys: string[];
};

// Preview partial and unsupported input, but only register the supported physical codes.
export function readShortcutStroke(event: KeyboardEvent): ShortcutStroke {
  const keys = [];
  const pressed = event.type === "keyup" ? "" : event.key;
  if (event.metaKey || pressed === "Meta" || pressed === "Command") keys.push("Command");
  if (event.ctrlKey || pressed === "Control") keys.push("Control");
  if (event.altKey || pressed === "Alt") keys.push("Alt");
  if (event.shiftKey || pressed === "Shift") keys.push("Shift");
  if (["Shift", "Control", "Alt", "Meta", "Command"].includes(event.key)) {
    return { kind: "modifiers", keys };
  }

  let key = event.code;
  if (/^Key[A-Z]$/.test(key)) key = key.slice(3);
  else if (/^Digit[0-9]$/.test(key)) key = key.slice(5);
  else if (!/^F([1-9]|1[0-9]|2[0-4])$/.test(key) && !specialKeys.has(key)) {
    return { kind: "invalid", keys: [...keys, event.key || key] };
  }
  return { kind: keys.length ? "complete" : "invalid", keys: [...keys, key] };
}

// Match the platform-specific modifier represented by Tauri's default shortcuts.
export function shortcutsEqual(left: string, right: string, isMacOs: boolean) {
  const normalize = (shortcut: string) => shortcut.toLowerCase().split("+").map(token => {
    const modifier = token.trim();
    if (modifier === "commandorcontrol" || modifier === "cmdorctrl") return isMacOs ? "meta" : "control";
    if (["command", "cmd", "super"].includes(modifier)) return "meta";
    if (modifier === "ctrl") return "control";
    if (modifier === "option") return "alt";
    if (/^key[a-z]$/.test(modifier)) return modifier.slice(3);
    if (/^digit[0-9]$/.test(modifier)) return modifier.slice(5);
    return modifier;
  }).sort().join("+");
  return normalize(left) === normalize(right);
}
