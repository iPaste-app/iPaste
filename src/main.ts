import { createApp } from "vue";
import { createPinia } from "pinia";

import { installTooltipOverflowGuard } from "./lib/tooltips";
import "./styles/main.css";

// Keep the dynamic imports in separate branches so Vite emits each window's CSS preload.
function loadWindow(surface: string | null) {
  switch (surface) {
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
void loadWindow(surface).then(({ default: App }) =>
  createApp(App).use(createPinia()).mount("#app"),
);
