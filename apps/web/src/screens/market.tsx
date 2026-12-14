import { Flag, ImageOff, Lock, MapPin, Plus, ShieldCheck } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { KoyApiError, type Listing, type NewListing, type Offer, type Payment, type Reveal } from "@koy/sdk";
import { account, api, hasAccount, withAccount } from "../lib/account";
import { open as openSecret, seal } from "../lib/contact";
import { endorse } from "../lib/endorse";
import { EXPLORER, REGISTRY, onchainCounts, subjectOf } from "../lib/chain";
import { clock, date, money, parseMoney, uid } from "../lib/format";
import { celebrate } from "../lib/settings";
import { Button, Check, Choice, Empty, Field, More, Note, Screen, Select, Sheet, TextArea, useAction, useLoad } from "../ui";
import { useBackedUp } from "./backup";
import { ChargeView } from "./pay";

export const categories: Record<string, string> = { hogar: "Hogar", ropa: "Ropa", electronica: "Electrónica", bicicletas: "Bicicletas", alimentos: "Alimentos", reparaciones: "Reparaciones", belleza: "Belleza", clases: "Clases", transporte: "Transporte", otros: "Otros" };
const conditions: Record<string, string> = { NEW: "Nuevo", GOOD: "Buen estado", USED: "Usado" };
const scopes: Record<string, string> = { PHONE: "Teléfono", BUSINESS_ADDRESS: "Dirección del negocio" };
const short = (id: string) => `${id.slice(4, 8)}…${id.slice(-4)}`;

function Photo({ l, className }: { l: Listing; className: string }) {
  return l.hasPhoto
    ? <img src={api().listings.photoUrl(l.id)} alt="" loading="lazy" className={`bg-line object-cover ${className}`} />
    : <span className={`grid place-items-center bg-line/60 text-soft ${className}`}><ImageOff aria-hidden className="size-8" /></span>;
}

export function Market() {
  const [kind, setKind] = useState<"" | "GOODS" | "SERVICES">("");
  const [category, setCategory] = useState("");
  const [text, setText] = useState("");
  const [q, setQ] = useState("");
  useEffect(() => { const t = setTimeout(() => setQ(text), 300); return () => clearTimeout(t); }, [text]);
  const { data, error, reload } = useLoad(() => api().listings.list({ q, kind, category }), [q, kind, category]);
  return (
    <Screen title="Mercado" aside={<Link to="/mercado/publicar" className="inline-flex min-h-14 items-center gap-2 rounded-2xl bg-brand px-5 font-semibold text-on-brand"><Plus aria-hidden />Publicar</Link>}>
      <Field label="¿Qué buscas?" type="search" value={text} onChange={(e) => setText(e.target.value)} />
      <More label="Filtrar">
        <Choice label="Tipo" value={kind} options={[["", "Todo"], ["GOODS", "Cosas"], ["SERVICES", "Servicios"]]} onChange={setKind} />
        <Select label="Categoría" value={category} onChange={(e) => setCategory(e.target.value)}><option value="">Todas</option>{Object.entries(categories).map(([k, v]) => <option key={k} value={k}>{v}</option>)}</Select>
      </More>
      {error && <Note tone="error" title="No se pudo cargar el mercado" action={<Button kind="secondary" onClick={reload}>Reintentar</Button>}>Necesitas internet. Tu punto de venta sigue funcionando.</Note>}
      {data?.length === 0 && <Empty title="No hay publicaciones así">Cambia los filtros o sé la primera persona en publicar.</Empty>}
      <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {data?.map((l) => (
          <li key={l.id}><Link to={`/mercado/${l.id}`} className="flex h-full gap-4 rounded-3xl bg-card p-3 sm:flex-col">
            <Photo l={l} className="size-28 shrink-0 rounded-2xl sm:h-44 sm:w-full" />
            <span className="min-w-0"><span className="text-base text-soft">{l.kind === "GOODS" ? conditions[l.condition ?? ""] : "Servicio"} · {categories[l.category]}</span><span className="block text-lg font-semibold">{l.title}</span><strong className="block text-xl tabular-nums">{l.kind === "SERVICES" && "Desde "}{money(l.priceCentavos)}</strong><span className="flex items-center gap-1 text-soft"><MapPin aria-hidden className="size-4" />{l.area}</span></span>
          </Link></li>
        ))}
      </ul>
    </Screen>
  );
}

/** Explains the one-time activation when the server asks for it. */
export function Activate({ onClose, onActive }: { onClose(): void; onActive(): void }) {
  const [p, setP] = useState<Payment>();
  const { busy, error, run } = useAction();
  usePaymentPoll(p, (x) => { setP(x); if (x.status === "PAID" && !x.reason) { celebrate(); onActive(); } });
  if (p?.status === "PAID" && p.reason) return <Note tone="error" title="No se activó la cuenta">{p.reason === "bank_account_already_enrolled" ? "Esa cuenta bancaria ya activó otra cuenta de KOY." : "El banco no informó desde qué cuenta se pagó. Escribe a soporte."}</Note>;
  return (
    <Sheet title="Activa tu cuenta" onClose={onClose}>
      {p ? <ChargeView p={p} /> : <>
        <p>Para publicar y tratar con otras personas, haz una sola vez un pago CoDi simbólico desde tu banco. Así evitamos que alguien abra muchas cuentas.</p>
        <p className="text-soft">No verifica tu identidad ni guarda tu número de cuenta: solo una huella que no se puede revertir.</p>
        {error && <Note tone="error">{error}</Note>}
        <Button busy={busy} onClick={() => run(async () => setP(await withAccount((c) => c.identity.enroll({ idempotencyKey: uid("enr") }))))}>Generar QR de activación</Button>
      </>}
    </Sheet>
  );
}
function usePaymentPoll(p: Payment | undefined, on: (p: Payment) => void) {
  useEffect(() => {
    if (!p || (p.status !== "PENDING" && p.status !== "CREATED")) return;
    const t = setInterval(() => { withAccount((c) => c.payments.get(p.id)).then((x) => { if (x.status !== p.status) on(x); }, () => {}); }, 2500);
    return () => clearInterval(t);
  }, [p]); // eslint-disable-line react-hooks/exhaustive-deps
}
/** Runs a marketplace action. First the key must be saved; if activation is required, asks for it and then finishes the action. */
function useGated() {
  const a = useAction();
  const [gate, setGate] = useState<() => Promise<unknown>>();
  const { run, backup } = useBackedUp((f) => a.run(async () => {
    try { await f(); } catch (e) { if (e instanceof KoyApiError && e.code === "enrollment_required") setGate(() => f); else throw e; }
  }));
  return { ...a, run, sheet: backup || (gate && <Activate onClose={() => setGate(undefined)} onActive={() => { setGate(undefined); void run(gate); }} />) };
}

/** Re-encoding in a canvas drops EXIF and GPS before upload; the server does it again. */
async function cleanPhoto(file: File): Promise<Blob> {
  const img = await createImageBitmap(file);
  const k = Math.min(1, 1200 / Math.max(img.width, img.height));
  const c = document.createElement("canvas");
  [c.width, c.height] = [Math.round(img.width * k), Math.round(img.height * k)];
  c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
  return new Promise((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error("No se pudo leer la foto"))), "image/jpeg", 0.8));
}
export function Publish() {
  const go = useNavigate();
  const [l, setL] = useState<NewListing>({ kind: "SERVICES", title: "", description: "", category: "reparaciones", condition: "GOOD", priceCentavos: 0, area: "", contactPriceCentavos: 0 });
  const [price, setPrice] = useState("");
  const [contact, setContact] = useState("0");
  const [photo, setPhoto] = useState<File>();
  const { busy, error, run, sheet } = useGated();
  const [cents, contactCents] = [parseMoney(price), parseMoney(contact || "0")];
  const set = (c: Partial<NewListing>) => setL({ ...l, ...c });
  return (
    <Screen title="Publicar" back="/mercado">
      <form className="grid max-w-xl gap-4" onSubmit={(e) => { e.preventDefault(); if (cents != null && contactCents != null) void run(async () => {
        const made = await withAccount((c) => c.listings.create({ ...l, priceCentavos: cents, contactPriceCentavos: contactCents }));
        if (photo) { const clean = await cleanPhoto(photo); await withAccount((c) => c.listings.uploadPhoto(made.id, clean)); }
        go(`/mercado/${made.id}`, { replace: true });
      }); }}>
        <Choice label="¿Qué ofreces?" value={l.kind as "GOODS" | "SERVICES"} options={[["SERVICES", "Un servicio"], ["GOODS", "Una cosa"]]} onChange={(kind) => set({ kind })} />
        <Field label="Título" required minLength={3} maxLength={80} value={l.title} onChange={(e) => set({ title: e.target.value })} />
        <TextArea label="Descripción" required minLength={10} maxLength={1500} value={l.description} onChange={(e) => set({ description: e.target.value })} />
        <Select label="Categoría" value={l.category} onChange={(e) => set({ category: e.target.value })}>{Object.entries(categories).map(([k, v]) => <option key={k} value={k}>{v}</option>)}</Select>
        {l.kind === "GOODS" && <Choice label="Estado" value={l.condition as "NEW" | "GOOD" | "USED"} options={[["NEW", "Nuevo"], ["GOOD", "Bueno"], ["USED", "Usado"]]} onChange={(condition) => set({ condition })} />}
        <Field label={l.kind === "GOODS" ? "Precio" : "Precio desde"} required inputMode="decimal" value={price} onChange={(e) => setPrice(e.target.value)} error={price && cents == null ? "Precio inválido" : null} />
        <Field label="Zona" required maxLength={60} value={l.area} onChange={(e) => set({ area: e.target.value })} hint="Solo tu colonia o alcaldía. Nunca tu dirección." />
        <Field label="Precio por ver tu contacto" inputMode="decimal" value={contact} onChange={(e) => setContact(e.target.value)} hint="0 para compartirlo gratis. Si cobras, el dinero llega directo a tu banco." error={contactCents == null ? "Precio inválido" : null} />
        <Field label="Foto (opcional)" type="file" accept="image/jpeg,image/png,image/webp" className="[&_input]:py-4" onChange={(e) => setPhoto(e.target.files?.[0])} hint="Quitamos la ubicación y otros datos ocultos de la foto." />
        {error && <Note tone="error">{error}</Note>}
        <Button type="submit" busy={busy} disabled={cents == null || contactCents == null}>Publicar</Button>
      </form>
      {sheet}
    </Screen>
  );
}

const facts: Record<string, [string, string]> = { CONTACT_REVEALED: ["contacto compartido", "contactos compartidos"], REFUND_CONFIRMED: ["devolución confirmada por el comprador", "devoluciones confirmadas por el comprador"], UNRESOLVED_REQUEST: ["solicitud pagada sin responder", "solicitudes pagadas sin responder"], GOODS_COMPLETED: ["venta terminada", "ventas terminadas"], SERVICE_COMPLETED: ["servicio terminado", "servicios terminados"] };
/** Lets anyone check a record without trusting this server's answer. */
export function ChainCheck({ id, tx }: { id: string; tx?: string | null }) {
  const [counts, setCounts] = useState<Record<string, number>>();
  const { busy, error, run } = useAction();
  const link = "inline-flex min-h-11 items-center underline underline-offset-4";
  const code = "break-all rounded-xl border-2 border-line p-3 text-sm select-all";
  return (
    <div className="mt-3 grid justify-items-start gap-2 border-t-2 border-line pt-3">
      {counts ? <>
        <h3 className="text-lg">Según la blockchain</h3>
        <ul>{Object.entries({ ...facts, REVIEW_RECEIVED: ["opinión recibida", "opiniones recibidas"] }).map(([k, t]) => <li key={k}>{counts[k]} {t[counts[k] === 1 ? 0 : 1]}</li>)}</ul>
        <p className="text-soft">Tu dispositivo lo leyó directo de Base Sepolia, una red de pruebas. Cada registro lleva una firma poscuántica, diseñada para resistir incluso a computadoras cuánticas. Nadie lo puede editar ni borrar. Si koy. anula uno por error, la anulación también queda a la vista.</p>
        <More label="Comprobarlo por mi cuenta">
          <p>1. Esta es la cuenta:</p><code className={code}>{id}</code>
          <p>2. Este es su código en el contrato. Sale de la cuenta con una fórmula pública (keccak256 de “koy:subject:” y la cuenta), así que nadie puede ponerse el registro de otra persona:</p><code className={code}>{subjectOf(id)}</code>
          <p>3. Escribe el código en la función countsOf del contrato.</p>
          <a className={link} href={`${EXPLORER}/address/${REGISTRY}?tab=read_contract`} target="_blank" rel="noreferrer">Abrir el contrato verificado</a>
        </More>
      </> : <Button kind="secondary" busy={busy} onClick={() => run(async () => setCounts(await onchainCounts(subjectOf(id))))}>Comprobar en blockchain</Button>}
      {error && <Note tone="error">{error}</Note>}
      {tx && <a className={link} href={`${EXPLORER}/tx/${tx}`} target="_blank" rel="noreferrer">Ver el último registro</a>}
    </div>
  );
}
function Reputation({ id }: { id: string }) {
  const { data: r } = useLoad(() => api().reputation.get(id), [id]);
  if (!r) return null;
  const tx = r.events.find((e) => e.txHash)?.txHash;
  const entries = Object.entries(r.counts).filter(([k]) => k !== "REVIEW_RECEIVED");
  return (
    <section className="rounded-3xl bg-card p-5">
      <h2 className="flex items-center gap-2 text-xl"><ShieldCheck aria-hidden />Vendedor {short(id)}</h2>
      {r.averageRating != null ? <p className="mt-2 text-lg"><strong>{r.averageRating.toFixed(1)} de 5</strong> en {r.reviews} {r.reviews === 1 ? "opinión" : "opiniones"}</p> : <p className="mt-2 text-soft">Todavía no tiene opiniones.</p>}
      <ul className="mt-2">{entries.map(([k, n]) => <li key={k} className={k === "UNRESOLVED_REQUEST" ? "font-semibold text-danger" : ""}>{n} {facts[k]?.[n === 1 ? 0 : 1]}</li>)}</ul>
      {r.recentReviews.filter((x) => x.comment).slice(0, 3).map((x, i) => <blockquote key={i} className="mt-3 border-t-2 border-line pt-3">“{x.comment}” <span className="text-soft">{x.rating} de 5, {date(x.createdAt)}</span></blockquote>)}
      {tx && <ChainCheck id={id} tx={tx} />}
    </section>
  );
}

export function ListingPage() {
  const { id = "" } = useParams();
  const { data: l, error } = useLoad(() => api().listings.get(id), [id]);
  const { data: me } = useLoad(async () => ((await hasAccount()) ? (await account()).id : null));
  const [sheet, setSheet] = useState<"contact" | "offer" | "report">();
  // Nobody should pay twice for a contact they already have.
  const { data: paid, reload: reloadPaid } = useLoad(async () => {
    if (!(await hasAccount())) return undefined;
    const my = (await account()).id;
    return (await withAccount((c) => c.reveal.list())).find((r) => r.listingId === id && r.buyerId === my && !["PAYMENT_PENDING", "CANCELLED"].includes(r.status));
  }, [id]);
  const [delivered, setDelivered] = useState(false);
  if (error) return <Screen title="Mercado"><Note tone="error">{error instanceof KoyApiError && error.status === 404 ? "Esta publicación ya no existe." : "No se pudo cargar. Revisa tu internet."}</Note></Screen>;
  if (!l) return <Screen title="Mercado"><p>Cargando…</p></Screen>;
  const mine = l.accountId === me;
  return (
    <Screen title={l.title} back="/mercado">
      <div className="grid items-start gap-6 md:grid-cols-2">
        <Photo l={l} className="aspect-[4/3] w-full rounded-3xl" />
        <div className="grid gap-4">
          <p className="font-brand text-4xl font-extrabold tabular-nums">{l.kind === "SERVICES" && "Desde "}{money(l.priceCentavos)}</p>
          <p className="flex items-center gap-2 text-soft"><MapPin aria-hidden className="size-5" />{l.area} · {categories[l.category]}{l.condition && ` · ${conditions[l.condition]}`}</p>
          <p className="whitespace-pre-line text-lg">{l.description}</p>
          {mine ? <Mine l={l} /> : l.status === "ACTIVE" ? <>
            {paid && <Button onClick={() => setDelivered(true)}><Lock aria-hidden />Ver el contacto que ya pediste</Button>}
            <Button kind={paid ? "secondary" : "primary"} onClick={() => setSheet("contact")}>{!paid && <Lock aria-hidden />}{paid ? "Pedir otro dato" : l.contactPriceCentavos ? `Ver contacto por ${money(l.contactPriceCentavos)}` : "Pedir contacto"}</Button>
            <Button kind="secondary" onClick={() => setSheet("offer")}>Hacer una oferta</Button>
          </> : <Note>Esta publicación está en pausa.</Note>}
        </div>
      </div>
      <Reputation id={l.accountId} />
      {!mine && <Button kind="plain" className="justify-self-start" onClick={() => setSheet("report")}><Flag aria-hidden className="size-5" />Reportar publicación</Button>}
      {sheet === "contact" && <ContactSheet l={l} onClose={() => { setSheet(undefined); void reloadPaid(); }} />}
      {delivered && paid && <Sheet title="Tu contacto" onClose={() => setDelivered(false)}><Delivery id={paid.id} /></Sheet>}
      {sheet === "offer" && <OfferSheet l={l} onClose={() => setSheet(undefined)} />}
      {sheet === "report" && <ReportSheet id={l.id} onClose={() => setSheet(undefined)} />}
    </Screen>
  );
}
function Mine({ l }: { l: Listing }) {
  const [status, setStatus] = useState(l.status);
  const { busy, error, run } = useAction();
  const to = (s: string) => run(async () => setStatus((await withAccount((c) => c.listings.update(l.id, { status: s }))).status));
  return <><Note title="Es tu publicación">{status === "ACTIVE" ? "Está visible para todos." : "No aparece en el mercado."}</Note><Button kind="secondary" busy={busy} onClick={() => to(status === "ACTIVE" ? "PAUSED" : "ACTIVE")}>{status === "ACTIVE" ? "Pausar" : "Volver a publicar"}</Button>{error && <Note tone="error">{error}</Note>}</>;
}
function ContactSheet({ l, onClose }: { l: Listing; onClose(): void }) {
  const go = useNavigate();
  const [scope, setScope] = useState<"PHONE" | "BUSINESS_ADDRESS">("PHONE");
  const [p, setP] = useState<Payment>();
  const [asked, setAsked] = useState<string>();
  const { busy, error, run, sheet } = useGated();
  usePaymentPoll(p, (x) => { setP(x); if (x.status === "PAID") celebrate(); });
  return (
    <Sheet title="Pedir contacto" onClose={onClose}>
      {p?.status === "PAID" && asked ? <Delivery id={asked} /> : p ? <ChargeView p={p} /> : <>
        <Choice label="¿Qué necesitas?" value={scope} options={[["PHONE", "Teléfono"], ["BUSINESS_ADDRESS", "Dirección del negocio"]]} onChange={setScope} />
        {l.contactPriceCentavos > 0 && <Note tone="warn" title="Antes de pagar">Los {money(l.contactPriceCentavos)} llegan directo al banco del vendedor. KOY no guarda el dinero ni puede devolverlo. Si no responde en 48 horas, queda registrado en su reputación.</Note>}
        {error && <Note tone="error">{error}</Note>}
        <Button busy={busy} onClick={() => run(async () => {
          const r = await withAccount((c) => c.reveal.request({ listingId: l.id, scope }, { idempotencyKey: uid("rev") }));
          setAsked(r.request.id);
          if (r.payment) setP(r.payment); else go("/actividad");
        })}>{l.contactPriceCentavos ? `Pagar ${money(l.contactPriceCentavos)} con CoDi` : "Enviar solicitud"}</Button>
      </>}
      {sheet}
    </Sheet>
  );
}
/** Stays on screen after the payment until the seller's contact arrives, and opens it. */
function Delivery({ id }: { id: string }) {
  const { data, error, reload } = useLoad(async () => {
    const r = (await withAccount((c) => c.reveal.list())).find((x) => x.id === id);
    return r?.envelope != null ? { text: await openSecret(r), scope: r.scope } : null;
  }, [id]);
  const text = data?.text;
  useEffect(() => { if (text) return; const t = setInterval(() => void reload(), 2500); return () => clearInterval(t); }, [text, reload]);
  return <>
    <Note tone="ok" title="Pago CoDi confirmado">{text ? "Este es el contacto que pediste." : "El vendedor ya recibió tu solicitud."}</Note>
    {text ? <div><p className="text-soft">{scopes[data.scope]}</p><p className="rounded-2xl border-2 border-line p-4 text-2xl font-semibold select-all">{text}</p></div>
      : <Note tone="wait" title="Esperando al vendedor">Tu contacto aparecerá aquí. Puedes cerrar esta ventana: también queda guardado en Avisos.</Note>}
    {error && !text && <Note tone="error">No se pudo abrir todavía. Seguimos intentando.</Note>}
    <Link to="/actividad" className="inline-flex min-h-14 items-center justify-center font-semibold text-brand underline underline-offset-4">Ver mis contactos en Avisos</Link>
  </>;
}
function OfferSheet({ l, onClose }: { l: Listing; onClose(): void }) {
  const go = useNavigate();
  const [text, setText] = useState(String(l.priceCentavos / 100));
  const [message, setMessage] = useState("");
  const [point, setPoint] = useState("");
  const { data: points } = useLoad(() => api().meet.points());
  const { busy, error, run, sheet } = useGated();
  const cents = parseMoney(text);
  return (
    <Sheet title="Hacer una oferta" onClose={onClose}>
      <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); if (cents) void run(async () => { await withAccount((c) => c.offers.create(l.id, { amountCentavos: cents, message, meetingPointId: point || null })); go("/actividad"); }); }}>
        <Field label="Tu oferta" inputMode="decimal" value={text} onChange={(e) => setText(e.target.value)} error={cents == null ? "Escribe solo números" : null} />
        <TextArea label="Mensaje" maxLength={300} value={message} onChange={(e) => setMessage(e.target.value)} />
        <Select label="Punto de encuentro público" value={point} onChange={(e) => setPoint(e.target.value)}><option value="">Acordarlo después</option>{points?.map((p) => <option key={p.id} value={p.id}>{p.name}, {p.area}</option>)}</Select>
        {error && <Note tone="error">{error}</Note>}
        <Button type="submit" busy={busy} disabled={!cents}>Enviar oferta</Button>
      </form>
      {sheet}
    </Sheet>
  );
}
function ReportSheet({ id, onClose }: { id: string; onClose(): void }) {
  const [reason, setReason] = useState("");
  const [sent, setSent] = useState(false);
  const { busy, error, run } = useAction();
  return <Sheet title="Reportar publicación" onClose={onClose}>{sent ? <Note tone="ok">Recibimos tu reporte.</Note> : <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); void run(async () => { await withAccount((c) => c.listings.report(id, reason)); setSent(true); }); }}><TextArea label="¿Qué pasa con esta publicación?" required minLength={3} maxLength={500} value={reason} onChange={(e) => setReason(e.target.value)} />{error && <Note tone="error">{error}</Note>}<Button type="submit" busy={busy}>Enviar reporte</Button></form>}</Sheet>;
}

const revealText: Record<string, [string, string]> = {
  REQUESTED: ["Esperando que el vendedor comparta su contacto", "Te piden tu contacto"],
  PAYMENT_PENDING: ["Falta tu pago", ""],
  PAYMENT_VERIFIED: ["Pago confirmado. Esperando al vendedor", "Pago recibido. Comparte tu contacto"],
  DATA_DELIVERED: ["Contacto recibido", "Contacto compartido"],
  REFUND_REQUESTED: ["El vendedor dice que te devolvió el dinero. Revisa tu banco", "Esperando que el comprador confirme la devolución"],
  REFUND_VERIFIED: ["Confirmaste la devolución", "El comprador confirmó la devolución"],
  DISPUTED: ["En disputa", "El comprador abrió una disputa"],
  RESOLVED: ["Terminado", "Terminado"], CANCELLED: ["Cancelada, no se pagó", ""],
};
const offerText: Record<string, string> = { OPEN: "Esperando respuesta", ACCEPTED: "Aceptada", REJECTED: "Rechazada", WITHDRAWN: "Retirada", COMPLETED: "Terminada" };
type RevealStep = Parameters<ReturnType<typeof api>["reveal"]["act"]>[1];
type OfferStep = Parameters<ReturnType<typeof api>["offers"]["act"]>[1];

export function Activity() {
  const { data, error, reload } = useLoad(async () => {
    if (!(await hasAccount())) return null;
    const [me, reveals, offers] = await Promise.all([account(), withAccount((c) => c.reveal.list()), withAccount((c) => c.offers.list())]);
    return { me: me.id, reveals, offers };
  });
  useEffect(() => { const t = setInterval(() => { if (!document.hidden) void reload(); }, 8000); return () => clearInterval(t); }, [reload]);
  return (
    <Screen title="Avisos" back="/mas">
      {error && <Note tone="error">No se pudo cargar. Revisa tu internet.</Note>}
      {(data === null || (data && !data.reveals.length && !data.offers.length)) && <Empty title="Nada por aquí todavía" action={<Link to="/mercado" className="font-semibold text-brand underline underline-offset-4">Ir al mercado</Link>}>Aquí verás tus ofertas y solicitudes de contacto. Si ya tenías una cuenta, <Link to="/perfil" className="underline underline-offset-4">recupérala con tu clave</Link>.</Empty>}
      {data && data.reveals.length > 0 && <section className="grid gap-3"><h2 className="text-xl">Contactos</h2>{data.reveals.map((r) => <RevealCard key={r.id} r={r} me={data.me} reload={reload} />)}</section>}
      {data && data.offers.length > 0 && <section className="grid gap-3"><h2 className="text-xl">Ofertas</h2>{data.offers.map((o) => <OfferCard key={o.id} o={o} me={data.me} reload={reload} />)}</section>}
    </Screen>
  );
}
function RevealCard({ r, me, reload }: { r: Reveal; me: string; reload(): Promise<void> }) {
  const buyer = r.buyerId === me;
  const [sheet, setSheet] = useState<"share" | "review">();
  const [text, setText] = useState<string>();
  const { busy, error, run } = useAction();
  const act = (a: RevealStep) => run(async () => { await withAccount((c) => c.reveal.act(r.id, a)); await reload(); });
  const answer = !buyer && (r.status === "REQUESTED" || r.status === "PAYMENT_VERIFIED" || (r.status === "DISPUTED" && !r.envelope));
  return (
    <article className="grid gap-3 rounded-3xl bg-card p-5">
      <div className="flex justify-between gap-3"><div><h3 className="text-lg">{r.listingTitle}</h3><p className="text-soft">{scopes[r.scope]} · {date(r.createdAt)}</p></div><strong className="tabular-nums">{r.amountCentavos ? money(r.amountCentavos) : "Gratis"}</strong></div>
      <p className="font-semibold">{revealText[r.status]?.[buyer ? 0 : 1]}</p>
      {r.missedDeadline && !r.envelope && <Note tone="warn">No hubo respuesta en 48 horas. Quedó registrado en la reputación del vendedor.</Note>}
      {r.status === "PAYMENT_VERIFIED" && r.deadlineAt && !r.missedDeadline && <p className="text-soft">Plazo: {date(r.deadlineAt)}, {clock(r.deadlineAt)}</p>}
      {text && <p className="rounded-2xl border-2 border-line p-4 text-xl font-semibold select-all">{text}</p>}
      {error && <Note tone="error">{error}</Note>}
      <div className="flex flex-wrap gap-3">
        {answer && <Button onClick={() => setSheet("share")}>Compartir mi contacto</Button>}
        {buyer && r.envelope != null && !text && <Button busy={busy} onClick={() => run(async () => setText(await openSecret(r)))}><Lock aria-hidden />Ver contacto</Button>}
        {buyer && r.status === "DATA_DELIVERED" && <Button kind="secondary" busy={busy} onClick={() => act("resolve")}>Todo bien</Button>}
        {buyer && (r.status === "DATA_DELIVERED" || r.status === "REFUND_REQUESTED" || (r.status === "PAYMENT_VERIFIED" && r.missedDeadline)) && <Button kind="danger" busy={busy} onClick={() => act("dispute")}>{r.status === "REFUND_REQUESTED" ? "No me llegó" : "Hay un problema"}</Button>}
        {buyer && r.status === "REFUND_REQUESTED" && <Button busy={busy} onClick={() => act("confirm_refund")}>Sí me devolvió</Button>}
        {!buyer && r.paymentId && ["PAYMENT_VERIFIED", "DISPUTED"].includes(r.status) && <Button kind="secondary" busy={busy} onClick={() => act("report_refund")}>Ya devolví el dinero</Button>}
        {buyer && (r.envelope != null || r.missedDeadline) && <Button kind="secondary" onClick={() => setSheet("review")}>Calificar</Button>}
      </div>
      {sheet === "share" && <ShareSheet r={r} onClose={() => { setSheet(undefined); void reload(); }} />}
      {sheet === "review" && <ReviewSheet eventId={r.id} onClose={() => setSheet(undefined)} />}
    </article>
  );
}
function ShareSheet({ r, onClose }: { r: Reveal; onClose(): void }) {
  const [text, setText] = useState("");
  const [consent, setConsent] = useState(false);
  const { busy, error, run } = useAction();
  return (
    <Sheet title="Compartir mi contacto" onClose={onClose}>
      <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); void run(async () => { const sealed = await seal(r, text.trim()); await withAccount((c) => c.reveal.authorize(r.id, sealed)); onClose(); }); }}>
        <Field label={scopes[r.scope]!} required maxLength={200} type={r.scope === "PHONE" ? "tel" : "text"} value={text} onChange={(e) => setText(e.target.value)} hint="Se cifra en este dispositivo. KOY no puede leerlo." />
        <Check required checked={consent} onChange={(e) => setConsent(e.target.checked)} label="Es un dato mío y autorizo compartirlo con esta persona" hint="Después de enviarlo no se puede retirar." />
        {error && <Note tone="error">{error}</Note>}
        <Button type="submit" busy={busy} disabled={!consent || !text.trim()}>Cifrar y enviar</Button>
      </form>
    </Sheet>
  );
}
function OfferCard({ o, me, reload }: { o: Offer; me: string; reload(): Promise<void> }) {
  const buyer = o.buyerId === me;
  const [review, setReview] = useState(false);
  const { busy, error, run } = useAction();
  const { data: points } = useLoad(() => api().meet.points());
  const point = points?.find((p) => p.id === o.meetingPointId);
  const act = (a: OfferStep) => run(async () => { await withAccount((c) => c.offers.act(o.id, a)); await reload(); });
  const iDid = buyer ? o.buyerDone : o.sellerDone;
  return (
    <article className="grid gap-3 rounded-3xl bg-card p-5">
      <div className="flex justify-between gap-3"><div><h3 className="text-lg">{o.listingTitle}</h3><p className="text-soft">{buyer ? "Tu oferta" : "Te ofrecen"} · {date(o.createdAt)}</p></div><strong className="text-xl tabular-nums">{money(o.amountCentavos)}</strong></div>
      {o.message && <p>“{o.message}”</p>}
      {point && <p className="flex items-center gap-2"><MapPin aria-hidden className="size-5" />{point.name}, {point.area}</p>}
      <p className="font-semibold">{offerText[o.status]}{o.status === "ACCEPTED" && iDid && ". Falta que confirme la otra persona"}</p>
      {error && <Note tone="error">{error}</Note>}
      <div className="flex flex-wrap gap-3">
        {o.status === "OPEN" && !buyer && <><Button busy={busy} onClick={() => act("accept")}>Aceptar</Button><Button kind="secondary" busy={busy} onClick={() => act("reject")}>Rechazar</Button></>}
        {o.status === "OPEN" && buyer && <Button kind="secondary" busy={busy} onClick={() => act("withdraw")}>Retirar oferta</Button>}
        {o.status === "ACCEPTED" && !iDid && <Button busy={busy} onClick={() => act("complete")}>{o.listingKind === "GOODS" ? "Ya se entregó" : "El trabajo terminó"}</Button>}
        {o.status === "COMPLETED" && <Button kind="secondary" onClick={() => setReview(true)}>Calificar</Button>}
      </div>
      {review && <ReviewSheet eventId={o.id} onClose={() => setReview(false)} />}
    </article>
  );
}
function ReviewSheet({ eventId, onClose }: { eventId: string; onClose(): void }) {
  const [rating, setRating] = useState("5");
  const [comment, setComment] = useState("");
  const { busy, error, run } = useAction();
  return <Sheet title="Calificar" onClose={onClose}><form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); void run(async () => { await withAccount((c) => c.reputation.review({ eventId, rating: Number(rating), comment })); onClose(); }); }}><Choice label="Calificación, de 1 (mala) a 5 (excelente)" value={rating} options={["1", "2", "3", "4", "5"].map((n) => [n, n] as const)} onChange={setRating} /><TextArea label="Comentario público (opcional)" maxLength={400} value={comment} onChange={(e) => setComment(e.target.value)} />{error && <Note tone="error">{error}</Note>}<Button type="submit" busy={busy}>Publicar opinión</Button></form></Sheet>;
}

export function Meet() {
  const { data: points, error } = useLoad(() => api().meet.points());
  const { data: votes } = useLoad(() => api().meet.endorsements().catch(() => ({}) as Record<string, number>));
  const { data: cfg } = useLoad(() => api().config());
  const [note, setNote] = useState<string>();
  const { busy, error: failed, run, sheet } = useGated();
  return (
    <Screen title="Lugares para verse" back="/mas">
      <p className="text-lg">Lugares públicos en Ciudad de México para entregar en persona. Ve de día y avisa a alguien. KOY no garantiza la seguridad de ningún lugar.</p>
      <Note tone="warn">Esta lista viene de OpenStreetMap y todavía no la ha revisado una persona en el lugar.</Note>
      {error && <Note tone="error">No se pudo cargar. Revisa tu internet.</Note>}
      {note && <Note tone="ok">{note}</Note>}
      {failed && <Note tone="error">{failed}</Note>}
      <ul className="grid gap-3 sm:grid-cols-2">
        {points?.map((p) => (
          <li key={p.id} className="grid content-between gap-3 rounded-3xl bg-card p-5">
            <div><h2 className="text-xl">{p.name}</h2><p className="text-soft">{p.category === "park" ? "Parque" : "Centro comercial"} · {p.area}</p>{p.wheelchair && <p>Accesible en silla de ruedas</p>}<p className="mt-1">{votes?.[p.id] ?? 0} {votes?.[p.id] === 1 ? "persona lo respalda" : "personas lo respaldan"}</p></div>
            {cfg?.attestationsOnchain && <Button kind="secondary" busy={busy} onClick={() => run(async () => { setNote("Creando tu prueba anónima. Puede tardar hasta un minuto; no cierres la app."); setNote((await endorse(p.id)) === "joined" ? "Te estamos registrando como miembro. Vuelve a intentarlo en un minuto." : "Respaldo enviado de forma anónima. Aparecerá al confirmarse."); })}>Respaldar en anónimo</Button>}
          </li>
        ))}
      </ul>
      <p className="text-base text-soft">Ubicaciones © colaboradores de OpenStreetMap, ODbL.</p>
      {sheet}
    </Screen>
  );
}
