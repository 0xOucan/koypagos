import { native } from "./pos";

export interface Scan { result: Promise<string | null>; cancel(): void }

/** EAN-13, EAN-8 and UPC-A carry a check digit: a wrong read almost never passes it. */
export function validCode(code: string): boolean {
  if (!/^\d+$/.test(code)) return code.length > 0;
  if (![8, 12, 13].includes(code.length)) return code.length >= 6;
  const d = [...code].map(Number);
  const check = d.pop()!;
  const sum = d.reverse().reduce((a, x, i) => a + x * (i % 2 === 0 ? 3 : 1), 0);
  return (10 - (sum % 10)) % 10 === check;
}
/** One spelling per product: a UPC-A is an EAN-13 that starts with 0. */
export const normalCode = (code: string) => (/^\d{12}$/.test(code.trim()) ? `0${code.trim()}` : code.trim());
export const sameCode = (a: string | null | undefined, b: string) => !!a && normalCode(a) === normalCode(b);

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
      // The plugin always reads QR codes too and returns the first code it sees, which on a package
      // may be another code. Keep only product barcodes that pass their check digit, and only when
      // two reads in a row agree.
      const formats = [s.Format.EAN13, s.Format.EAN8, s.Format.UPC_A, s.Format.Code128];
      let last: string | undefined;
      for (let i = 0; i < 40; i++) {
        const r = await Promise.race([s.scan({ windowed: true, formats }), cancelled]);
        if (r === null) return null;
        const code = normalCode(r.content);
        if (r.format === s.Format.QRCode || !validCode(code)) { last = undefined; continue; }
        if (code === last) return code;
        last = code;
      }
      return null;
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
