import { Copy, Download } from "lucide-react";
import { useState, type ReactNode } from "react";
import { account, hasAccount, master, restore } from "../lib/account";
import { native, pos } from "../lib/pos";
import { Button, Check, Field, Note, Sheet, TextArea, useAction, useLoad } from "../ui";

const DONE = "backedUp";
const isBackedUp = async () => (await hasAccount()) && (await pos.setting(DONE)) === (await account()).id;

/** Android's WebView refuses the clipboard API, so this falls back to copying a selection. */
async function copy(text: string): Promise<boolean> {
  try { await navigator.clipboard.writeText(text); return true; } catch { /* fall back */ }
  const t = Object.assign(document.createElement("textarea"), { value: text, readOnly: true });
  // Inside the topmost dialog: everything behind it is inert and cannot be selected.
  ([...document.querySelectorAll("dialog[open]")].at(-1) ?? document.body).append(t);
  t.select();
  try { return document.execCommand("copy"); } finally { t.remove(); }
}

/** Creates the account if there is none, and makes sure its key was saved before anything else. */
export function BackupSheet({ onClose, onDone }: { onClose(): void; onDone(): void }) {
  const { data: key, error: failed } = useLoad(master);
  const [shown, setShown] = useState(false);
  const [saved, setSaved] = useState("");
  const [sure, setSure] = useState(false);
  const [restoring, setRestoring] = useState(false);
  const { busy, error, run } = useAction();
  if (restoring) return <RestoreSheet onClose={() => setRestoring(false)} />;
  const download = async () => {
    const url = URL.createObjectURL(new Blob([`Clave de respaldo de koy.\nCuenta: ${(await account()).id}\nClave: ${key}\n\nQuien tenga esta clave controla la cuenta. No la compartas.\nPara usarla: abre koy., entra a Más, Ajustes, "Recuperar otra cuenta".\n`], { type: "text/plain" }));
    const a = Object.assign(document.createElement("a"), { href: url, download: "respaldo-koy.txt" });
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
    setSaved("Se descargó respaldo-koy.txt. Guárdalo donde solo tú lo veas.");
  };
  return (
    <Sheet title="Primero, guarda tu clave" onClose={onClose}>
      <p>No usamos contraseñas. Tu cuenta vive en {native ? "este aparato" : "este navegador"} y esta clave es la única forma de recuperarla. koy. no tiene copia.</p>
      <Note tone="warn" title="Si la pierdes">Pierdes tu reputación y los contactos que pagaste. Tu banco tampoco podrá activar otra cuenta.</Note>
      <div className="grid gap-3">
        {!native && <Button disabled={!key} onClick={() => run(download)}><Download aria-hidden />Descargar clave</Button>}
        <Button kind={native ? "primary" : "secondary"} disabled={!key} onClick={() => run(async () => {
          if (!(await copy(key!))) { setShown(true); setSaved("Este aparato no deja copiar. Anótala completa en papel."); return; }
          setSaved("Clave copiada. Pégala en tu gestor de contraseñas o en una nota privada.");
        })}><Copy aria-hidden />Copiar clave</Button>
        {shown ? <Secret value={key ?? ""} /> : <Button kind="plain" disabled={!key} onClick={() => { setShown(true); setSaved("Anótala completa en papel."); }}>Mostrarla para anotarla</Button>}
      </div>
      {saved && <Note tone="ok">{saved}</Note>}
      {(error || failed) && <Note tone="error">{error ?? "No se pudo crear la cuenta en este aparato."}</Note>}
      <Check checked={sure} disabled={!saved} onChange={(e) => setSure(e.target.checked)} label="Ya guardé mi clave" hint={saved ? "Con ella puedes entrar desde otro aparato." : native ? "Primero cópiala o anótala." : "Primero descárgala, cópiala o anótala."} />
      <Button busy={busy} disabled={!sure} onClick={() => run(async () => { await pos.setSetting(DONE, (await account()).id); onDone(); })}>Continuar</Button>
      <Button kind="plain" onClick={() => setRestoring(true)}>Ya tengo una cuenta</Button>
    </Sheet>
  );
}

export function Secret({ value }: { value: string }) {
  return <p className="rounded-2xl border-2 border-line p-4 font-mono text-lg break-all select-all">{value.match(/.{1,4}/g)?.join(" ")}</p>;
}

/** Runs an action only after the account key was saved. Render `backup` next to the action. */
export function useBackedUp(run: (f: () => Promise<unknown>) => Promise<void>): { run: typeof run; backup: ReactNode } {
  const [next, setNext] = useState<() => Promise<unknown>>();
  return {
    run: (f) => run(async () => { if (await isBackedUp()) await f(); else setNext(() => f); }),
    backup: next && <BackupSheet onClose={() => setNext(undefined)} onDone={() => { setNext(undefined); void run(next); }} />,
  };
}

/** The key alone, or the whole text of the downloaded file. */
const keyIn = (text: string) => /[0-9a-f]{64}/.exec(text.toLowerCase().replace(/^.*clave:/s, "").replace(/\s/g, ""))?.[0] ?? text;

export function RestoreSheet({ onClose }: { onClose(): void }) {
  const { data: id } = useLoad(async () => ((await hasAccount()) && (await isBackedUp()) ? (await account()).id : null));
  const [text, setText] = useState("");
  const { busy, error, run } = useAction();
  return (
    <Sheet title="Recuperar cuenta" onClose={onClose}>
      <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); void run(async () => {
        try { await restore(keyIn(text)); } catch { throw new Error("Esa clave no es válida. Revisa que esté completa"); }
        await pos.setSetting(DONE, (await account()).id);
        location.reload();
      }); }}>
        {id && <Note tone="warn" title="Vas a reemplazar la cuenta de este dispositivo">Guarda antes su clave de respaldo.</Note>}
        <p>Vuelven tu cuenta, tu reputación y tus contactos. Las ventas de la caja no: se guardan solo en el aparato donde las hiciste.</p>
        {!native && <Field label="Archivo respaldo-koy.txt" type="file" accept=".txt,text/plain" className="[&_input]:py-4" onChange={(e) => { const f = e.target.files?.[0]; if (f) void run(async () => setText(keyIn(await f.text()))); }} />}
        <TextArea label="Clave de respaldo" required autoComplete="off" value={text} onChange={(e) => setText(e.target.value)} />
        {error && <Note tone="error">{error}</Note>}
        <Button type="submit" busy={busy}>Recuperar</Button>
      </form>
    </Sheet>
  );
}
