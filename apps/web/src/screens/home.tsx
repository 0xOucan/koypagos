import { Boxes, CalendarCheck, HandCoins, MapPin, MessageCircle, Receipt, Settings as SettingsIcon, ShoppingBasket, type LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useParams } from "react-router";
import type { Checkout, KeyUsage, Merchant } from "@koy/sdk";
import { account, api, hasAccount, master, restore, serverConfig, serverUrl, setServer, withAccount } from "../lib/account";
import { date, money, startOfDay } from "../lib/format";
import { native, pos } from "../lib/pos";
import { useSettings } from "../lib/settings";
import { Button, Check, Choice, Field, More, Note, Screen, Sheet, useAction, useLoad } from "../ui";
import { ChargeView } from "./pay";

function Big({ to, icon: Icon, title, hint, main }: { to: string; icon: LucideIcon; title: string; hint: string; main?: boolean }) {
  return (
    <Link to={to} className={`flex min-h-32 items-center gap-4 rounded-[2rem] p-5 active:translate-y-px ${main ? "bg-brand text-on-brand" : "border-2 border-line bg-card"}`}>
      <Icon aria-hidden className={`size-12 shrink-0 ${main ? "" : "text-brand"}`} strokeWidth={1.8} />
      <span className="min-w-0"><span className="block font-brand text-4xl font-extrabold">{title}</span><span className={`block text-lg ${main ? "" : "text-soft"}`}>{hint}</span></span>
    </Link>
  );
}
/** Three things, all visible without scrolling. Everything else lives in "Más". */
export function Home() {
  const shop = useSettings((s) => s.shop);
  const { data: today } = useLoad(async () => (await pos.sales(startOfDay(), startOfDay(1))).filter((x) => x.status === "COMPLETED" && !x.demo).reduce((a, x) => a + x.totalCentavos, 0));
  useEffect(() => { document.title = "koy."; }, []);
  return (
    <main id="main" className="mx-auto grid w-full max-w-2xl gap-4 px-4 pt-5 pb-36 md:pb-12">
      <h1 className="text-4xl font-extrabold">Hola{shop && `, ${shop}`}.</h1>
      <Big main to="/cobrar" icon={HandCoins} title="Cobrar" hint="Escribe el total" />
      <Big to="/vender" icon={ShoppingBasket} title="Vender" hint="Elige productos" />
      <Big to="/ventas" icon={Receipt} title="Ventas" hint={`Hoy: ${money(today ?? 0)}`} />
    </main>
  );
}
const rows: [string, LucideIcon, string, string][] = [
  ["/inventario", Boxes, "Mis productos", "Precios y cantidad"],
  ["/corte", CalendarCheck, "Corte de caja", "Contar el dinero"],
  ["/actividad", MessageCircle, "Avisos", "Ofertas y contactos"],
  ["/encuentro", MapPin, "Lugares", "Para entregar"],
  ["/perfil", SettingsIcon, "Ajustes", "Letra y banco"],
];
export function MoreMenu() {
  return (
    <Screen title="Más">
      <ul className="grid gap-3">{rows.map(([to, Icon, title, hint]) => <li key={to}><Link to={to} className="flex min-h-24 items-center gap-5 rounded-3xl border-2 border-line bg-card p-5 active:border-brand"><Icon aria-hidden className="size-10 shrink-0 text-brand" /><span className="min-w-0"><span className="block font-brand text-2xl font-bold">{title}</span><span className="text-soft">{hint}</span></span></Link></li>)}</ul>
    </Screen>
  );
}

export function Profile() {
  const s = useSettings();
  return (
    <Screen title="Ajustes" back="/mas">
      <div className="mx-auto grid w-full max-w-2xl gap-5">
        <section className="grid gap-4 rounded-3xl bg-card p-5">
          <Choice label="Tamaño de la letra" value={s.size} options={[["normal", "Normal"], ["large", "Grande"], ["huge", "Muy grande"]]} onChange={(size) => s.set({ size })} />
          <Field label="¿Cómo te llamas?" maxLength={40} value={s.shop} onChange={(e) => s.set({ shop: e.target.value })} hint="O el nombre de tu negocio. Solo se guarda aquí." autoComplete="off" />
          <More>
            <Choice label="Colores" value={s.theme} options={[["system", "Auto"], ["light", "Claro"], ["dark", "Oscuro"]]} onChange={(theme) => s.set({ theme })} />
            <Check label="Más contraste" checked={s.contrast} onChange={(e) => s.set({ contrast: e.target.checked })} />
            <Check label="Sonar y vibrar al cobrar" checked={s.feedback} onChange={(e) => s.set({ feedback: e.target.checked })} />
          </More>
        </section>
        <Receiving />
        <Backup />
        <More label="Opciones avanzadas"><Developers /><Server /></More>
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
  const { data: config } = useLoad(serverConfig);
  const [f, setF] = useState({ name: "", clabe: "", isBusiness: false, acceptsTerms: false });
  const a = useAction();
  const state = data && bank[data.recipientStatus];
  return (
    <section className="grid gap-4 rounded-3xl bg-card p-5">
      <h2 className="text-xl">Cobrar con CoDi</h2>
      {error && <Note tone="error">No hay conexión con el servidor de KOY.</Note>}
      {state && <Note tone={state[0]} title={state[1]}>{data.name}{data.clabeLast4 && `, cuenta terminada en ${data.clabeLast4}`}. {state[2]}{data.mode === "demo" && " Modo DEMO: no mueve dinero."}</Note>}
      {!data && config?.trialLimitCentavos != null && <p>Estamos en prueba: por ahora solo cobran con CoDi las cuentas de koy. Puedes vender en efectivo.</p>}
      {data !== undefined && config && config.trialLimitCentavos == null && (!data || data.recipientStatus === "ERROR") && <><p>Registra tu cuenta bancaria para recibir pagos con QR. KOY no cobra comisión ni toca tu dinero.</p><Button onClick={() => setOpen(true)}>Registrar mi cuenta</Button></>}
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
