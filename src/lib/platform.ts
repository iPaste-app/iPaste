type DesktopEnvironment = { os: string; wayland: boolean };

declare global {
  interface Window {
    __IPASTE_DESKTOP__?: DesktopEnvironment;
  }
}

export function desktopPlatform() {
  const native = typeof window !== "undefined" ? window.__IPASTE_DESKTOP__ : undefined;
  const os = native?.os ?? globalThis.navigator?.platform?.toLowerCase() ?? "";
  const isMacOs = os === "macos" || os.startsWith("mac");
  const isWindows = os.startsWith("win");
  return {
    isMacOs,
    supportsImageOcr: isMacOs || isWindows,
    hasOcrSettings: isWindows,
    isWayland: native?.wayland === true,
  };
}
