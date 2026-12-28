import { createApp } from "vue";

import { installTooltipOverflowGuard } from "./lib/tooltips";
import "./styles/main.css";

// Keep the dynamic imports in separate branches so Vite emits each window's CSS preload.
function loadWindow(surface: string | null) {
  switch (surface) {
    case "capture":
      return import("./capture/CaptureHost.vue");
    case "capture-ink":
      return import("./capture/live/InkOverlay.vue");
    case "capture-pin":
      return import("./capture/pins/PinWindow.vue");
    case "doc-library":
      return import("./documents/DocumentLibrary.vue");
    case "doc-editor":
      return import("./documents/DocumentEditor.vue");
    default:
      return import("./App.vue");
  }
}

installTooltipOverflowGuard();

const surface = new URLSearchParams(location.search).get("window");
const standalone = surface === "capture" || surface === "capture-pin";
void Promise.all([loadWindow(surface), standalone ? null : import("pinia")]).then(([{ default: App }, pinia]) => {
  const app = createApp(App);
  if (pinia) app.use(pinia.createPinia());
  app.mount("#app");
  if (surface === null && "__TAURI_INTERNALS__" in window) {
    void import("./lib/trayIcon").then(({ installTrayIconTheme }) => app.onUnmount(installTrayIconTheme()));
  }
});
