import { ArrowLeft, CircleAlert, CircleCheck, Clock, Info, ScanBarcode, TriangleAlert, X, type LucideIcon } from "lucide-react";
import QR from "qrcode";
import { useCallback, useEffect, useId, useRef, useState, type ComponentProps, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Link } from "react-router";
import { native, scanNative, scanVideo, type Scan } from "./lib/scan";

type Kind = "primary" | "secondary" | "plain" | "danger";
const kinds: Record<Kind, string> = {
  primary: "bg-brand text-on-brand",
  secondary: "bg-card text-ink border-2 border-line",
  plain: "text-brand underline underline-offset-4",
  danger: "bg-card text-danger border-2 border-danger",
};
export function Button({ kind = "primary", busy, className = "", children, disabled, ...p }: ComponentProps<"button"> & { kind?: Kind; busy?: boolean }) {
  return (
    <button type="button" disabled={disabled || busy} aria-busy={busy} className={`inline-flex min-h-16 items-center justify-center gap-3 rounded-2xl px-6 text-lg font-semibold active:translate-y-px disabled:opacity-50 ${kinds[kind]} ${className}`} {...p}>
      {busy ? "Un momento…" : children}
    </button>
  );
}
export function IconButton({ icon: Icon, label, className = "", ...p }: ComponentProps<"button"> & { icon: LucideIcon; label: string }) {
  return (
    <button type="button" aria-label={label} title={label} className={`grid size-14 shrink-0 place-items-center rounded-xl border-2 border-line bg-card disabled:opacity-40 ${className}`} {...p}>
      <Icon aria-hidden className="size-6" />
    </button>
  );
}

const box = "w-full min-h-16 rounded-2xl border-2 border-line bg-card px-4 text-lg";
export function Field({ label, hint, error, className = "", ...p }: ComponentProps<"input"> & { label: string; hint?: string; error?: string | null }) {
  const id = useId();
  return (
    <div className={className}>
      <label htmlFor={id} className="mb-1.5 block font-semibold">{label}</label>
      <input id={id} aria-describedby={hint || error ? `${id}-h` : undefined} aria-invalid={!!error} className={`${box} ${error ? "border-danger" : ""}`} {...p} />
      {(error || hint) && <p id={`${id}-h`} className={`mt-1.5 text-base ${error ? "font-medium text-danger" : "text-soft"}`}>{error || hint}</p>}
    </div>
  );
}
export function Select({ label, children, ...p }: ComponentProps<"select"> & { label: string }) {
  const id = useId();
  return <div><label htmlFor={id} className="mb-1.5 block font-semibold">{label}</label><select id={id} className={box} {...p}>{children}</select></div>;
}
export function TextArea({ label, ...p }: ComponentProps<"textarea"> & { label: string }) {
  const id = useId();
  return <div><label htmlFor={id} className="mb-1.5 block font-semibold">{label}</label><textarea id={id} rows={4} className={`${box} py-3`} {...p} /></div>;
}
export function Check({ label, hint, ...p }: ComponentProps<"input"> & { label: string; hint?: string }) {
  return (
    <label className="flex min-h-16 items-center gap-4 py-2 text-lg">
      <input type="checkbox" className="size-8 shrink-0 accent-[var(--brand)]" {...p} />
      <span>{label}{hint && <span className="block text-base text-soft">{hint}</span>}</span>
    </label>
  );
}
export function Choice<const T extends string>({ label, value, options, onChange }: { label: string; value: NoInfer<T>; options: readonly (readonly [T, string])[]; onChange: (v: NoInfer<T>) => void }) {
  const name = useId();
  return (
    <fieldset>
      <legend className="mb-1.5 font-semibold">{label}</legend>
      <div className="flex flex-wrap gap-1 rounded-2xl border-2 border-line bg-card p-1">
        {options.map(([v, text]) => (
          <label key={v} className="grid min-h-14 min-w-fit flex-1 cursor-pointer place-items-center rounded-xl px-3 text-center font-semibold has-checked:bg-brand has-checked:text-on-brand has-focus-visible:outline-3 has-focus-visible:outline-brand">
            <input type="radio" name={name} className="sr-only" checked={v === value} onChange={() => onChange(v)} />{text}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

const notes = {
  ok: [CircleCheck, "bg-lime text-on-lime"], info: [Info, "bg-card border-2 border-line"],
  warn: [TriangleAlert, "bg-warn text-on-warn"], error: [CircleAlert, "bg-card border-2 border-danger text-danger"], wait: [Clock, "bg-card border-2 border-line"],
} as const;
/** Icon and words together: colour is never the only signal. */
export function Note({ tone = "info", title, children, action }: { tone?: keyof typeof notes; title?: string; children?: ReactNode; action?: ReactNode }) {
  const [Icon, style] = notes[tone];
  return (
    <div role={tone === "error" ? "alert" : "status"} className={`flex items-start gap-3 rounded-2xl p-4 ${style}`}>
      <Icon aria-hidden className="mt-0.5 size-6 shrink-0" />
      <div className="min-w-0 flex-1">{title && <p className="font-bold">{title}</p>}{children && <div>{children}</div>}{action && <div className="mt-3">{action}</div>}</div>
    </div>
  );
}
/** Official logo from docs.pey.mx/brand-assets, meant for checkouts. It says whose API it is, not a partnership. */
export const PeyMark = () => (
  <p className="flex items-center justify-center gap-2 text-base text-soft">Con tecnología de
    <img src="/pey-azul.svg" alt="pey" className="pey-light h-6" /><img src="/pey-blanco.svg" alt="pey" className="pey-dark h-6" />
  </p>
);
/** Rarely needed options, out of the way until asked for. */
export const More = ({ label = "Más opciones", open, children }: { label?: string; open?: boolean; children: ReactNode }) => <details open={open}><summary>{label}</summary><div className="grid gap-4 pt-2">{children}</div></details>;
export function Screen({ title, aside, back, children }: { title: string; aside?: ReactNode; back?: string; children: ReactNode }) {
  useEffect(() => { document.title = `${title} · koy.`; }, [title]);
  return (
    <main id="main" className="mx-auto w-full max-w-5xl px-4 pt-5 pb-56 md:px-8 md:pb-12">
      {back && <Link to={back} className="-mt-2 inline-flex min-h-14 items-center gap-2 text-lg font-semibold text-brand"><ArrowLeft aria-hidden className="size-7" />Regresar</Link>}
      <header className="mb-4 flex flex-wrap items-center justify-between gap-3"><h1 className="text-3xl">{title}</h1>{aside}</header>
      <div className="grid gap-5">{children}</div>
    </main>
  );
}
export function Empty({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return <div className="grid justify-items-start gap-3 rounded-3xl border-2 border-dashed border-line p-6"><h2 className="text-xl">{title}</h2>{children && <p className="text-soft">{children}</p>}{action}</div>;
}

/** Resolves once a closed sheet has left the history. A sheet that replaces it must wait, or that step back would close it too. */
let unwinding: Promise<void> = Promise.resolve();
export function Sheet({ title, onClose, children }: { title: string; onClose(): void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => { const d = ref.current!; d.showModal(); return () => d.close(); }, []);
  const close = useRef(onClose);
  useEffect(() => { close.current = onClose; });
  // Android's Back button walks the history, so an open sheet is one step in it.
  useEffect(() => {
    let live = true, pushed = false;
    const mine = () => (history.state as { sheet?: string } | null)?.sheet === id;
    void unwinding.then(() => { if (live) { history.pushState({ ...history.state, sheet: id }, ""); pushed = true; } });
    const onPop = () => { if (pushed && !mine()) close.current(); };
    addEventListener("popstate", onPop);
    return () => {
      live = false; removeEventListener("popstate", onPop);
      if (mine()) unwinding = new Promise((done) => { addEventListener("popstate", () => done(), { once: true }); history.back(); });
    };
  }, [id]);
  return createPortal(
    <dialog ref={ref} aria-labelledby={id} onCancel={(e) => { e.preventDefault(); onClose(); }} className="w-[min(34rem,calc(100vw-1.5rem))] max-h-[calc(100dvh-1.5rem)] overflow-y-auto rounded-3xl bg-page p-5">
      <div className="mb-4 flex items-center justify-between gap-3"><h2 id={id} className="text-2xl">{title}</h2><IconButton icon={X} label="Cerrar" onClick={onClose} /></div>
      <div className="grid gap-4">{children}</div>
    </dialog>, document.body);
}

export function QrImage({ value, label }: { value: string; label: string }) {
  const [svg, setSvg] = useState("");
  useEffect(() => { void QR.toString(value, { type: "svg", errorCorrectionLevel: "M", margin: 4, color: { dark: "#000000", light: "#ffffff" } }).then(setSvg); }, [value]);
  // The markup is produced locally by the QR library from encoded modules, not from the text.
  const save = async () => {
    const a = document.createElement("a");
    a.href = await QR.toDataURL(value, { errorCorrectionLevel: "M", margin: 4, width: 1024 });
    a.download = "koy-codi.png";
    a.click();
  };
  return <>
    <div role="img" aria-label={label} className="mx-auto w-full max-w-80 overflow-hidden rounded-2xl bg-white" dangerouslySetInnerHTML={{ __html: svg }} />
    {/* Someone browsing on the phone they pay with cannot scan their own screen. */}
    {!native && <Button kind="plain" onClick={() => void save()}>Guardar QR como imagen</Button>}
  </>;
}

/** Loads async data and keeps the last good value while refreshing. */
export function useLoad<T>(load: () => Promise<T>, deps: unknown[] = []) {
  const [data, setData] = useState<T>();
  const [error, setError] = useState<Error>();
  const run = useRef(0);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const fn = useCallback(load, deps);
  const reload = useCallback(async () => {
    const mine = ++run.current;
    try { const v = await fn(); if (mine === run.current) { setData(v); setError(undefined); } }
    catch (e) { if (mine === run.current) setError(e as Error); }
  }, [fn]);
  useEffect(() => { void reload(); return () => { run.current++; }; }, [reload]);
  return { data, error, reload };
}
/** One action at a time, with its error next to it. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const lock = useRef(false);
  const run = useCallback(async (f: () => Promise<unknown>) => {
    if (lock.current) return;
    lock.current = true; setBusy(true); setError(null);
    try { await f(); } catch (e) { setError(typeof e === "string" ? e : (e as Error).message || "Algo salió mal"); }
    finally { lock.current = false; setBusy(false); }
  }, []);
  return { busy, error, run, setError };
}

export function ScanButton({ onCode }: { onCode(code: string): void }) {
  const [open, setOpen] = useState(false);
  return <><IconButton icon={ScanBarcode} label="Escanear código" className="!size-16 !border-brand !bg-brand text-on-brand" onClick={() => setOpen(true)} />{open && <Scanner onDone={(c) => { setOpen(false); if (c) onCode(c); }} />}</>;
}
function Scanner({ onDone }: { onDone(code: string | null): void }) {
  const video = useRef<HTMLVideoElement>(null);
  const scan = useRef<Scan>(null);
  const done = useRef(onDone);
  done.current = onDone;
  const [error, setError] = useState<string>();
  useEffect(() => {
    let live = true;
    const s = native ? scanNative() : scanVideo(video.current!);
    scan.current = s;
    // The plugin rejects with plain strings or objects, not always with an Error.
    s.result.then((c) => live && done.current(c), (e) => live && setError(typeof e === "string" && e ? e : e instanceof Error && e.message ? e.message : "No se pudo usar la cámara. Intenta de nuevo"));
    return () => { live = false; s.cancel(); };
  }, []);
  if (native && !error) {
    return createPortal(
      <div className="visible fixed inset-0 z-50 flex flex-col items-center justify-between p-8">
        <p role="status" className="mt-6 rounded-2xl bg-[#102b29] px-5 py-3 text-lg font-semibold text-white">Apunta al código de barras</p>
        <div aria-hidden className="h-40 w-full max-w-sm rounded-3xl border-4 border-lime" />
        <Button className="w-full" onClick={() => scan.current?.cancel()}>Cancelar</Button>
      </div>,
      // Inside the topmost open window: everything outside it is inert, so the button would not answer.
      [...document.querySelectorAll("dialog[open]")].at(-1) ?? document.body);
  }
  return (
    <Sheet title="Escanear código" onClose={() => onDone(null)}>
      {error ? <Note tone="error">{error}</Note> : <><video ref={video} muted playsInline className="aspect-[4/3] w-full rounded-2xl bg-black object-cover" /><p className="text-soft">Acerca el código de barras a la cámara.</p></>}
    </Sheet>
  );
}
