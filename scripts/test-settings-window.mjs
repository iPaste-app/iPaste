import { build } from "esbuild";
import { parse, compileScript } from "@vue/compiler-sfc";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { createRequire } from "node:module";
import { runInThisContext } from "node:vm";

// Exercise the actual settings template without launching a browser or native window.
const keyListeners = new Map();
globalThis.window = {
  __TAURI_INTERNALS__: {}, location: { search: "" },
  addEventListener(name, handler) { keyListeners.set(name, handler); },
  removeEventListener(name, handler) { if (keyListeners.get(name) === handler) keyListeners.delete(name); },
};
globalThis.Document = class {};
globalThis.HTMLButtonElement = class {};
globalThis.ShadowRoot = class {};
globalThis.document = { activeElement: null, createElement() { return {}; }, addEventListener() {}, removeEventListener() {} };
Object.defineProperty(globalThis, "navigator", { configurable: true, value: { platform: "Win32", userAgent: "Windows" } });
globalThis.__settingsTest = {};
globalThis.__settingsTest.keyListeners = keyListeners;

const stubs = {
  store: "export const useIpasteStore = () => globalThis.__settingsTest.store;",
  api: "export const ipasteApi = new Proxy({}, {get: (_, key) => (...args) => globalThis.__settingsTest.api[key](...args)});",
  autostart: "export const isEnabled = () => globalThis.__settingsTest.readAutostart(); export const enable = () => {globalThis.__settingsTest.writes++}; export const disable = enable;",
  i18n: `
    import {ref} from 'vue';
    import {zhCN} from './src/i18n/locales/zh-CN';
    export const t = (key, params = {}) => params.shortcut ? zhCN[key].replace('{shortcut}', params.shortcut) : key;
    export const languageOptions = [];
    export const useI18n = () => ({ language: { value: 'en' } });
    export const currentLocale = ref('zh-CN');
    globalThis.__settingsTest.locale = currentLocale;
  `,
  format: "export const formatShortcut = key => key; export const formatFileSize = bytes => bytes == null ? '' : bytes + ' B';",
  star: "export const IPASTE_GITHUB_REPOSITORY_URL = 'https://github.com/iPaste-app/iPaste'; export const openGitHubRepository = async () => {}; export const openExternalUrl = async url => {globalThis.__settingsTest.openedUrls.push(url)};",
  updater: "import {ref} from 'vue'; export const useUpdater = () => new Proxy({}, {get: (_, key) => key.startsWith('open') || key.startsWith('dismiss') ? () => {} : ref(null)});",
  child: "export default {render: () => null};",
  opener: "export const openPath = async path => {globalThis.__settingsTest.openedPaths.push(path)}; export const openUrl = async url => {globalThis.__settingsTest.openedUrls.push(url)};",
  event: "export const listen = (...args) => globalThis.__settingsTest.listen(...args);",
  window: "export const getCurrentWindow = () => globalThis.__settingsTest.libraryWindow;",
  documents: "export const docApi = { list: async () => [], folders: async () => [] };",
  ocr: `
    import {onMounted} from 'vue';
    export const OCR_MODELS = [
      {mode: 'fast', name: 'PP-OCRv6 Tiny', totalBytes: 6932119},
      {mode: 'best', name: 'PP-OCRv6 Small', totalBytes: 31824456},
    ];
    export const formatOcrBytes = bytes => (bytes / 1000000).toFixed(1) + ' MB';
    export const useOcrModels = () => {
      onMounted(() => globalThis.__settingsTest.ocrMounts++);
      return globalThis.__settingsTest.ocr;
    };
  `,
};
const components = new Map(await Promise.all([
  "components/AboutSettingsPanel.vue", "components/CloudSettingsPanel.vue", "components/StorageSettingsPanel.vue", "components/SettingsWindow.vue", "components/SettingsSwitchRow.vue",
  "components/SettingsSelect.vue", "components/PrivacySettingsPanel.vue", "components/SettingsSwitch.vue",
  "components/ShortcutBindings.vue", "components/ShortcutsSettingsPanel.vue", "components/OcrSettingsPanel.vue",
  "components/OcrSetupGuide.vue", "documents/DocumentLibrary.vue", "components/ShortcutBindingDialog.vue",
].map(async name => {
  const filename = path.resolve("src", name);
  return [filename, await readFile(filename, "utf8")];
})));
const icons = new Set([...components.values()].flatMap(source =>
  source.match(/import\s*{([^}]+)}\s*from "lucide-vue-next"/s)?.[1].split(",").map(x => x.trim().split(/\s+as\s+/)[0]).filter(Boolean) ?? [],
));
stubs.icons = [...icons].map(name => `export const ${name} = {render: () => null};`).join("\n");
const routes = [
  [/stores\/ipasteStore$/, "store"], [/lib\/ipasteApi$/, "api"],
  [/@tauri-apps\/plugin-autostart$/, "autostart"], [/\/i18n$/, "i18n"],
  [/lib\/format$/, "format"], [/lib\/starPrompt$/, "star"],
  [/composables\/useUpdater$/, "updater"], [/^lucide-vue-next$/, "icons"],
  [/composables\/useOcrModels$/, "ocr"], [/@tauri-apps\/plugin-opener$/, "opener"],
  [/@tauri-apps\/api\/event$/, "event"],
  [/@tauri-apps\/api\/window$/, "window"], [/^\.\/api$/, "documents"],
];
const result = await build({
  entryPoints: ["tests/settingsWindow.test.ts"], bundle: true, write: false,
  platform: "node", format: "cjs", loader: { ".css": "empty" },
  define: { "import.meta.url": JSON.stringify(new URL("../src/components/SettingsWindow.vue", import.meta.url).href) },
  plugins: [{ name: "settings-test", setup(builder) {
    builder.onResolve({ filter: /.*/ }, ({ path: source }) => {
      const route = routes.find(([pattern]) => pattern.test(source));
      if (route) return { path: route[1], namespace: "settings-test" };
      if (source.endsWith(".vue") && ![...components.keys()].some(filename => path.basename(filename) === path.basename(source))) {
        return { path: "child", namespace: "settings-test" };
      }
    });
    builder.onLoad({ filter: /.*/, namespace: "settings-test" }, ({ path: name }) => ({ contents: stubs[name], resolveDir: process.cwd() }));
    builder.onLoad({ filter: /\.vue$/ }, ({ path: filename }) => {
      const { descriptor } = parse(components.get(filename).replace("<Transition ", '<Transition :css="false" '), { filename });
      const compiled = compileScript(descriptor, {
        id: path.basename(filename, ".vue"), inlineTemplate: true,
        templateOptions: { compilerOptions: { hoistStatic: false } },
      });
      return { contents: compiled.content, loader: "ts", resolveDir: path.dirname(filename) };
    });
  } }],
});
// A named in-memory bundle keeps failure locations readable without writing build artifacts.
const execute = runInThisContext(`(function(require, module, exports) {\n${result.outputFiles[0].text}\n})`, {
  filename: "settings-window-regression.cjs",
});
const testModule = { exports: {} };
execute(createRequire(import.meta.url), testModule, testModule.exports);
