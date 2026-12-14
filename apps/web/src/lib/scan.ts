import { native } from "./pos";

export interface Scan { result: Promise<string | null>; cancel(): void }

/** Android: ML Kit through the official Tauri plugin, behind a transparent WebView. */
export function scanNative(): Scan {
  let stop = () => {};
  const result = (async () => {
    const s = await import("@tauri-apps/plugin-barcode-scanner");
    let p = await s.checkPermissions();
    if (p !== "granted") p = await s.requestPermissions();
    if (p !== "granted") throw new Error("Sin permiso para usar la cámara. Actívalo en los ajustes del teléfono");
    document.documentElement.classList.add("scanning");
    try {
      const cancelled = new Promise<null>((r) => { stop = () => { void s.cancel(); r(null); }; });
      const found = s.scan({ windowed: true, formats: [s.Format.EAN13, s.Format.EAN8, s.Format.UPC_A, s.Format.UPC_E, s.Format.Code128] }).then((x) => x.content);
      return await Promise.race([found, cancelled]);
    } finally {
      document.documentElement.classList.remove("scanning");
    }
  })();
  return { result, cancel: () => stop() };
}

/** Web: ZXing over getUserMedia. Frames never leave the device. */
export function scanVideo(video: HTMLVideoElement): Scan {
  let stop = () => {};
  const result = (async () => {
    const [{ BrowserMultiFormatOneDReader }] = await Promise.all([import("@zxing/browser")]);
    return new Promise<string | null>((resolve, reject) => {
      let closed = false;
      const finish = (v: string | null) => { closed = true; resolve(v); };
      stop = () => finish(null);
      new BrowserMultiFormatOneDReader()
        .decodeFromConstraints({ video: { facingMode: "environment" } }, video, (r, _e, controls) => {
          stop = () => { controls.stop(); finish(null); };
          if (closed) controls.stop();
          else if (r) { controls.stop(); finish(r.getText()); }
        })
        .catch(() => reject(new Error("No se pudo abrir la cámara. Revisa el permiso del navegador")));
    });
  })();
  return { result, cancel: () => stop() };
}
export { native };
