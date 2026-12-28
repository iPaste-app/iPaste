import { invoke } from "@tauri-apps/api/core";

interface SharedEvent {
  additionalData?: { ticket: number; frameId: number };
  getBuffer(): ArrayBuffer;
}

interface WebViewBridge {
  addEventListener(type: "sharedbufferreceived", handler: (event: SharedEvent) => void): void;
  releaseBuffer(bytes: ArrayBuffer): void;
}

interface Lease { bytes: ArrayBuffer; release(): void }
interface Pending { ticket: number; finish(lease?: Lease): void }
const waiting = new Map<number, Pending>();
let subscribed: WebViewBridge | undefined;

function subscribe(bridge: WebViewBridge) {
  if (subscribed === bridge) return;
  // The editor is reused. Keep a single listener to release late deliveries
  // even if the recipient fell back to IPC or already closed the session.
  bridge.addEventListener("sharedbufferreceived", event => {
    const meta = event.additionalData;
    if (!meta || typeof meta.frameId !== "number" || typeof meta.ticket !== "number") return;
    const pending = waiting.get(meta.frameId);
    const matches = pending?.ticket === meta.ticket;
    try {
      const bytes = event.getBuffer();
      const release = () => {
        try { bridge.releaseBuffer(bytes); } catch { /* A closing WebView may already have detached it. */ }
      };
      if (matches) pending.finish({ bytes, release });
      else release();
    } catch {
      if (matches) pending.finish();
    }
  });
  subscribed = bridge;
}

export async function sharedPixels(
  ticket: number, frameId: number, command: "share_capture_pixels" | "share_pin_pixels" = "share_capture_pixels",
): Promise<Lease | undefined> {
  const bridge = (window as Window & { chrome?: { webview?: WebViewBridge } }).chrome?.webview;
  if (typeof bridge?.releaseBuffer !== "function") return;
  try { subscribe(bridge); } catch { return; }
  return new Promise(resolve => {
    function finish(lease?: Lease) {
      if (waiting.get(frameId)?.finish !== finish) return;
      clearTimeout(timer);
      waiting.delete(frameId);
      resolve(lease);
    }
    const timer = window.setTimeout(finish, 300);
    waiting.set(frameId, { ticket, finish });
    // Subscribe first: WebView2 can dispatch the mapping before the command
    // resolves. The native copy is retained until the canvas write succeeds.
    void invoke(command, command === "share_pin_pixels" ? {} : { ticket, frameId }).catch(() => finish());
  });
}
