import { Image as TrayImage } from "@tauri-apps/api/image";
import { TrayIcon } from "@tauri-apps/api/tray";
import traySvg from "../../assets/branding/stack/tray-source.svg?raw";

const darkQuery = "(prefers-color-scheme: dark)";
const size = 64;

async function renderTrayIcon(dark: boolean) {
  // A detached SVG image doesn't reliably inherit the webview's color scheme.
  const svg = traySvg.replace(darkQuery, dark ? "all" : "not all");
  const image = new Image(size, size);
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await image.decode();

  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const context = canvas.getContext("2d");
  if (!context) return;
  context.drawImage(image, 0, 0, size, size);
  const { data } = context.getImageData(0, 0, size, size);
  return TrayImage.new(new Uint8Array(data.buffer), size, size);
}

export function installTrayIconTheme() {
  const scheme = window.matchMedia(darkQuery);
  let revision = 0;

  async function sync() {
    const current = ++revision;
    const tray = await TrayIcon.getById("ipaste");
    if (!tray || current !== revision) return;
    const icon = await renderTrayIcon(scheme.matches);
    if (!icon) return;
    try {
      if (current === revision) await tray.setIcon(icon);
    } finally {
      await icon.close();
    }
  }

  const update = () => void sync().catch(error => console.warn("Unable to update tray icon", error));
  // The embedded PNG already provides the light-theme icon at startup.
  if (scheme.matches) update();
  scheme.addEventListener("change", update);
  return () => {
    revision++;
    scheme.removeEventListener("change", update);
  };
}
