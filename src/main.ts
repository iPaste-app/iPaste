import { createApp } from "vue";
import { createPinia } from "pinia";

import { installTooltipOverflowGuard } from "./lib/tooltips";
import { installTrayIconTheme } from "./lib/trayIcon";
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
void loadWindow(surface).then(({ default: App }) => {
  const app = createApp(App).use(createPinia());
  app.mount("#app");
  if (surface === null && "__TAURI_INTERNALS__" in window) {
    app.onUnmount(installTrayIconTheme());
  }
});
