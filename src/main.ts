import { createApp } from "vue";
import { createPinia } from "pinia";

import { installTooltipOverflowGuard } from "./lib/tooltips";
import "./styles/main.css";

installTooltipOverflowGuard();

const surface = new URLSearchParams(location.search).get("window");
const root = surface === "doc-library" ? import("./documents/DocumentLibrary.vue")
  : surface === "doc-editor" ? import("./documents/DocumentEditor.vue") : import("./App.vue");
void root.then(({ default: App }) => createApp(App).use(createPinia()).mount("#app"));
