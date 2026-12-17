import { build } from "esbuild";
import { createRequire } from "node:module";
import { runInThisContext } from "node:vm";

// Use the real store, IPC wrappers and catalogs. Only the native boundary is simulated.
globalThis.window = { __TAURI_INTERNALS__: {}, setTimeout, clearTimeout };
globalThis.document = { documentElement: {}, createElement: () => ({}) };
Object.defineProperty(globalThis, "localStorage", { value: { getItem: () => null, setItem() {} } });
globalThis.__cloudListeners = new Map();
const { outputFiles } = await build({
  entryPoints: ["tests/cloud.test.ts"], bundle: true, write: false, platform: "node", format: "cjs",
  plugins: [{ name: "cloud-events", setup(builder) {
    builder.onResolve({ filter: /^@tauri-apps\/api\/event$/ }, () => ({ path: "events", namespace: "cloud" }));
    builder.onLoad({ filter: /.*/, namespace: "cloud" }, () => ({ contents: `
      export async function listen(name, handler) {
        globalThis.__cloudListeners.set(name, handler);
        return () => globalThis.__cloudListeners.delete(name);
      }`,
    }));
  } }],
});
const run = runInThisContext(`(function(require, module, exports) {\n${outputFiles[0].text}\n})`, { filename: "cloud-regression.cjs" });
const testModule = { exports: {} };
run(createRequire(import.meta.url), testModule, testModule.exports);
