import { Boxes, CalendarCheck, ChartNoAxesColumn, HandCoins, MapPin, ShoppingBasket, Store, type LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useParams } from "react-router";
import type { Checkout, KeyUsage, Merchant } from "@koy/sdk";
import { account, api, hasAccount, master, restore, serverUrl, setServer, withAccount } from "../lib/account";
import { date } from "../lib/format";
import { native } from "../lib/pos";
import { useSettings } from "../lib/settings";
import { Button, Check, Choice, Field, Note, Screen, Sheet, useAction, useLoad } from "../ui";
import { ChargeView } from "./pay";

function Tile({ to, icon: Icon, title, hint }: { to: string; icon: LucideIcon; title: string; hint: string }) {
  return <Link to={to} className="flex min-h-32 flex-col justify-between rounded-3xl border-2 border-line bg-card p-4 active:border-brand"><Icon aria-hidden className="size-8 text-brand" /><span><span className="block font-brand text-xl font-bold">{title}</span><span className="text-base text-soft">{hint}</span></span></Link>;
}
export function Home() {
  const shop = useSettings((s) => s.shop);
  useEffect(() => { document.title = "koy."; }, []);
  return (
    <main id="main" className="mx-auto grid w-full max-w-5xl gap-5 px-4 pt-6 pb-32 md:px-8 md:pb-12">
      <div><h1 className="text-4xl font-extrabold">Hola{shop && `, ${shop}`}.</h1><p className="text-lg text-soft">¿Qué vamos a hacer hoy?</p></div>
      <Link to="/vender" className="flex min-h-44 items-end justify-between rounded-[2rem] bg-brand p-6 text-on-brand active:translate-y-px">
        <span><span className="block font-brand text-5xl font-extrabold">Vender</span><span className="text-lg">Escanea o elige productos</span></span><ShoppingBasket aria-hidden className="size-16" strokeWidth={1.6} />
      </Link>
      <div className="grid grid-cols-2 gap-3 md:grid-cols-3">
        <Tile to="/cobrar" icon={HandCoins} title="Cobrar" hint="Un monto suelto" />
        <Tile to="/inventario" icon={Boxes} title="Inventario" hint="Productos y precios" />
        <Tile to="/ventas" icon={ChartNoAxesColumn} title="Mis ventas" hint="Hoy y antes" />
        <Tile to="/corte" icon={CalendarCheck} title="Corte de caja" hint="Cuenta tu efectivo" />
        <Tile to="/mercado" icon={Store} title="Mercado" hint="Compra en tu barrio" />
        <Tile to="/encuentro" icon={MapPin} title="Encuentro" hint="Lugares públicos" />
      </div>
    </main>
  );
}

export function Profile() {
  const s = useSettings();
  return (
    <Screen title="Perfil">
      <div className="grid items-start gap-6 md:grid-cols-2">
        <section className="grid gap-4 rounded-3xl bg-card p-5">
          <h2 className="text-xl">Pantalla</h2>
          <Field label="¿Cómo te llamas o cómo se llama tu negocio?" maxLength={40} value={s.shop} onChange={(e) => s.set({ shop: e.target.value })} hint="Solo se guarda en este dispositivo." />
          <Choice label="Colores" value={s.theme} options={[["system", "Auto"], ["light", "Claro"], ["dark", "Oscuro"]]} onChange={(theme) => s.set({ theme })} />
          <Check label="Letra grande" checked={s.large} onChange={(e) => s.set({ large: e.target.checked })} />
          <Check label="Alto contraste" checked={s.contrast} onChange={(e) => s.set({ contrast: e.target.checked })} />
          <Check label="Sonido y vibración al cobrar" checked={s.feedback} onChange={(e) => s.set({ feedback: e.target.checked })} />
        </section>
        <Receiving />
        <Backup />
        <Developers />
        <Server />
      </div>
    </Screen>
  );
}

const bank: Record<string, [("ok" | "wait" | "error"), string, string]> = {
  ACTIVE: ["ok", "Lista para cobrar", "Tus ventas con CoDi llegan directo a tu banco."],
  PENDING: ["wait", "Registro en proceso", "Banxico puede tardar hasta 5 días hábiles. Mientras, cobra en efectivo."],
  PROCESSING: ["wait", "Registro en proceso", "Banxico puede tardar hasta 5 días hábiles. Mientras, cobra en efectivo."],
  ERROR: ["error", "No se pudo registrar", "Revisa los datos y vuelve a intentarlo."],
};
function Receiving() {
  const { data, error, reload } = useLoad(async (): Promise<Merchant | null> => {
    if (!(await hasAccount())) return null;
    return withAccount((c) => c.merchants.me()).catch((e) => { if (e.status === 404) return null; throw e; });
  });
  const [open, setOpen] = useState(false);
  const [f, setF] = useState({ name: "", clabe: "", isBusiness: false, acceptsTerms: false });
  const a = useAction();
  const state = data && bank[data.recipientStatus];
  return (
    <section className="grid gap-4 rounded-3xl bg-card p-5">
      <h2 className="text-xl">Cobrar con CoDi</h2>
      {error && <Note tone="error">No hay conexión con el servidor de KOY.</Note>}
      {state && <Note tone={state[0]} title={state[1]}>{data.name}{data.clabeLast4 && `, cuenta terminada en ${data.clabeLast4}`}. {state[2]}{data.mode === "demo" && " Modo DEMO: no mueve dinero."}</Note>}
      {data !== undefined && (!data || data.recipientStatus === "ERROR") && <><p>Registra tu cuenta bancaria para recibir pagos con QR. KOY no cobra comisión ni toca tu dinero.</p><Button onClick={() => setOpen(true)}>Registrar mi cuenta</Button></>}
      {open && (
        <Sheet title="Registrar mi cuenta" onClose={() => setOpen(false)}>
          <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); void a.run(async () => { await withAccount((c) => c.merchants.create({ ...f, clabe: f.clabe.replace(/\s/g, "") || null })); setOpen(false); await reload(); }); }}>
            <Field label="Nombre del titular" required value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} hint="Tal como aparece en el banco" autoComplete="name" />
            <Field label="CLABE" inputMode="numeric" value={f.clabe} onChange={(e) => setF({ ...f, clabe: e.target.value })} hint="18 dígitos. KOY solo guarda los últimos 4." />
            <Check label="Es cuenta de una empresa" checked={f.isBusiness} onChange={(e) => setF({ ...f, isBusiness: e.target.checked })} />
            <Check required checked={f.acceptsTerms} onChange={(e) => setF({ ...f, acceptsTerms: e.target.checked })} label="La cuenta es mía y acepto los términos de Pey" hint="pey.mx/legal/terminos-api" />
            {a.error && <Note tone="error">{a.error}</Note>}
            <Button type="submit" busy={a.busy}>Registrar</Button>
          </form>
        </Sheet>
      )}
    </section>
  );
}
function Backup() {
  const { data: id, reload } = useLoad(async () => ((await hasAccount()) ? (await account()).id : null));
  const [mode, setMode] = useState<"show" | "restore">();
  const [key, setKey] = useState("");
  const [text, setText] = useState("");
  const { error, busy, run } = useAction();
  return (
    <section className="grid gap-4 rounded-3xl bg-card p-5">
      <h2 className="text-xl">Mi cuenta</h2>
      <p className="text-base break-all text-soft">{id ?? "Se crea sola la primera vez que uses CoDi o el mercado."}</p>
      <p>Tu clave de respaldo es la única forma de recuperar tu cuenta y reputación. KOY no la tiene.{!native && " Si borras los datos del navegador, la pierdes."}</p>
      <div className="flex flex-wrap gap-3">
        <Button kind="secondary" onClick={() => run(async () => { setKey(await master()); await reload(); setMode("show"); })}>Ver clave de respaldo</Button>
        <Button kind="plain" onClick={() => setMode("restore")}>Recuperar otra cuenta</Button>
      </div>
      {error && !mode && <Note tone="error">{error}</Note>}
      {mode === "show" && <Sheet title="Clave de respaldo" onClose={() => { setMode(undefined); setKey(""); }}><Note tone="warn">Cópiala en papel. Quien la tenga controla tu cuenta de KOY.</Note><p className="rounded-2xl border-2 border-line p-4 font-mono text-lg break-all select-all">{key.match(/.{1,4}/g)?.join(" ")}</p></Sheet>}
      {mode === "restore" && <Sheet title="Recuperar cuenta" onClose={() => setMode(undefined)}><form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); void run(async () => { await restore(text.replace(/\s/g, "")); location.reload(); }); }}>{id && <Note tone="warn" title="Vas a reemplazar la cuenta de este dispositivo">Guarda antes su clave de respaldo.</Note>}<Field label="Clave de respaldo" required autoComplete="off" value={text} onChange={(e) => setText(e.target.value)} />{error && <Note tone="error">{error}</Note>}<Button type="submit" busy={busy}>Recuperar</Button></form></Sheet>}
    </section>
  );
}
function Developers() {
  const { data, reload } = useLoad(async (): Promise<KeyUsage[]> => ((await hasAccount()) ? withAccount((c) => c.developers.usage()) : []));
  const [name, setName] = useState("");
  const [created, setCreated] = useState("");
  const { busy, error, run } = useAction();
  return (
    <section className="grid gap-4 rounded-3xl bg-card p-5">
      <h2 className="text-xl">Conectar otro sistema</h2>
      <p>Crea una llave para que tu propio programa genere cobros a tu cuenta.</p>
      <form className="flex items-end gap-3" onSubmit={(e) => { e.preventDefault(); void run(async () => { setCreated((await withAccount((c) => c.developers.createKey({ name, scopes: ["payments:write", "payments:read"] }))).apiKey); setName(""); await reload(); }); }}><Field label="Nombre de la llave" required maxLength={60} className="flex-1" value={name} onChange={(e) => setName(e.target.value)} /><Button type="submit" busy={busy}>Crear</Button></form>
      {error && <Note tone="error">{error}</Note>}
      {created && <Note tone="warn" title="Cópiala ahora, no se vuelve a mostrar"><span className="font-mono break-all select-all">{created}</span></Note>}
      <ul className="divide-y-2 divide-line">{data?.filter((k) => !k.revokedAt).map((k) => <li key={k.id} className="flex items-center justify-between gap-3 py-2"><span>{k.name}<span className="block text-base text-soft">{k.calls} llamadas · {date(k.createdAt)}</span></span><Button kind="plain" onClick={() => run(async () => { await withAccount((c) => c.developers.revokeKey(k.id)); await reload(); })}>Revocar</Button></li>)}</ul>
    </section>
  );
}
function Server() {
  const [url, setUrl] = useState(serverUrl());
  const { busy, error, run } = useAction();
  return (
    <section className="grid gap-4 rounded-3xl bg-card p-5">
      <h2 className="text-xl">Servidor</h2>
      <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); void run(async () => { await setServer(url); await api().config(); location.reload(); }); }}>
        <Field label="Dirección de la API" type="url" required value={url} onChange={(e) => setUrl(e.target.value)} hint="KOY es código abierto: puedes usar tu propio servidor." />
        {error && <Note tone="error">{error}</Note>}
        <Button kind="secondary" type="submit" busy={busy}>Guardar</Button>
      </form>
    </section>
  );
}

/** Public page for a guest payer. No account, no app. */
export function Pay() {
  const { token = "" } = useParams();
  const { data: c, error, reload } = useLoad<Checkout>(() => api().checkout.get(token), [token]);
  const open = !c || c.status === "PENDING" || c.status === "CREATED";
  useEffect(() => { if (!open) return; const t = setInterval(reload, 3000); return () => clearInterval(t); }, [open, reload]);
  return (
    <main id="main" className="mx-auto grid max-w-md gap-5 px-4 py-8">
      <h1 className="text-center text-2xl">{c ? `Pago a ${c.merchantName ?? "KOY"}` : "Pago"}</h1>
      {error && !c && <Note tone="error">Este enlace de pago no existe o ya venció.</Note>}
      {c && <><p className="text-center text-lg text-soft">{c.concept}</p>{c.status === "PAID" ? <Note tone="ok" title={c.mode === "demo" ? "Pago de demostración" : "Pago recibido"}>{c.mode === "demo" ? "No se movió dinero." : "Ya puedes cerrar esta página."}</Note> : <ChargeView p={c} token={token} />}</>}
    </main>
  );
}
