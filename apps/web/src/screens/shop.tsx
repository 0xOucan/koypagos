import { Minus, Plus, Star, Trash2 } from "lucide-react";
import { useMemo, useState } from "react";
import { clock, date, lineTotal, money, now, parseMoney, parseQuantity, plain, plainMoney, quantity, startOfDay, uid } from "../lib/format";
import { Link } from "react-router";
import { native, pos, type Product, type Sale, type SaleItem } from "../lib/pos";
import { refreshSale } from "../lib/settle";
import { Button, Check, Choice, Empty, Field, IconButton, More, Note, ScanButton, Screen, Sheet, useAction, useLoad } from "../ui";
import { PaySheet } from "./pay";

const norm = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

export function Sell() {
  const { data: products = [], reload } = useLoad(() => pos.products());
  const [cart, setCart] = useState<SaleItem[]>([]);
  const [query, setQuery] = useState("");
  const [paying, setPaying] = useState(false);
  const [missing, setMissing] = useState<string>();
  const [editing, setEditing] = useState<SaleItem>();
  const total = cart.reduce((a, i) => a + lineTotal(i.unitPriceCentavos, i.quantityMilli), 0);
  const shown = products.filter((p) => norm(p.name).includes(norm(query)) || p.barcode === query.trim());
  const find = (id: string | null) => products.find((p) => p.id === id);

  const change = (id: string, milli: number) => setCart((c) => c.map((i) => (i.productId === id ? { ...i, quantityMilli: milli } : i)).filter((i) => i.quantityMilli > 0));
  const add = (p: Product) => {
    setMissing(undefined); setQuery("");
    const line = cart.find((i) => i.productId === p.id);
    const item = line ?? { productId: p.id, name: p.name, unitPriceCentavos: p.priceCentavos, quantityMilli: 1000, lineCentavos: 0 };
    if (line) change(p.id, line.quantityMilli + 1000); else setCart([...cart, item]);
    if (p.unit !== "pza" && !line) setEditing(item);
  };
  const byCode = (code: string) => {
    // UPC-A printed codes may be read with the EAN-13 leading zero.
    const p = products.find((x) => x.barcode === code || x.barcode === `0${code}` || `0${x.barcode}` === code);
    if (p) add(p); else setMissing(code);
  };

  return (
    <Screen title="Vender" back="/">
      <div className="grid items-start gap-6 lg:grid-cols-[1fr_24rem]">
        <section aria-label="Productos" className="grid gap-4">
          {products.length > 0 && <form className="flex items-end gap-3" onSubmit={(e) => { e.preventDefault(); const q = query.trim(); if (/^\d{6,14}$/.test(q)) { byCode(q); setQuery(""); } else if (shown.length === 1) add(shown[0]!); }}>
            <Field label="Buscar producto o código" type="search" className="flex-1" value={query} onChange={(e) => setQuery(e.target.value)} autoComplete="off" />
            <ScanButton onCode={byCode} />
          </form>}
          {missing && <Note tone="warn" title="Ese código no está en tu inventario">Código {missing}. Agrégalo en Mis productos.</Note>}
          {products.length === 0 ? <Empty title="Aún no tienes productos" action={<Link to="/inventario" className="inline-flex min-h-16 items-center gap-3 rounded-2xl bg-brand px-6 text-lg font-semibold text-on-brand"><Plus aria-hidden />Agregar</Link>}>Agrégalos una vez y después solo tócalos para vender.</Empty> : (
            <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3">
              {shown.map((p) => (
                <li key={p.id}>
                  <button type="button" onClick={() => add(p)} className="flex h-full min-h-28 w-full flex-col justify-between rounded-2xl border-2 border-line bg-card p-4 text-left active:border-brand">
                    <span className="flex gap-1.5 font-semibold">{p.favorite && <Star aria-label="Favorito" className="mt-1 size-4 shrink-0 fill-current" />}<span className="line-clamp-2">{p.name}</span></span>
                    <span><strong className="text-xl tabular-nums">{money(p.priceCentavos)}</strong>{p.unit !== "pza" && <span className="text-soft"> / {p.unit}</span>}<span className={`block text-base ${p.stockMilli <= 0 ? "font-semibold text-danger" : "text-soft"}`}>{p.stockMilli <= 0 ? "Sin existencias" : `Quedan ${quantity(p.stockMilli, p.unit)}`}</span></span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          {products.length > 0 && shown.length === 0 && <p className="text-soft">Nada coincide con “{query}”.</p>}
        </section>
        {cart.length > 0 && <section aria-label="Cuenta" className="rounded-3xl bg-card p-4 lg:sticky lg:top-6">
          <h2 className="mb-2 text-xl">Cuenta</h2>
          <ul className="divide-y-2 divide-line">
            {cart.map((i) => {
              const unit = find(i.productId)?.unit ?? "pza";
              return (
                <li key={i.productId} className="grid gap-2 py-3">
                  <div className="flex justify-between gap-3"><span className="font-medium">{i.name}</span><strong className="tabular-nums">{money(lineTotal(i.unitPriceCentavos, i.quantityMilli))}</strong></div>
                  <div className="flex items-center gap-2">
                    <IconButton icon={i.quantityMilli <= 1000 ? Trash2 : Minus} label={i.quantityMilli <= 1000 ? `Quitar ${i.name}` : `Quitar uno de ${i.name}`} onClick={() => change(i.productId!, i.quantityMilli - 1000)} />
                    <button type="button" onClick={() => setEditing(i)} className="min-h-14 flex-1 rounded-xl text-lg font-semibold tabular-nums underline decoration-line decoration-2 underline-offset-4" aria-label={`Cambiar cantidad de ${i.name}, ahora ${quantity(i.quantityMilli, unit)}`}>{quantity(i.quantityMilli, unit)}</button>
                    <IconButton icon={Plus} label={`Agregar uno de ${i.name}`} onClick={() => change(i.productId!, i.quantityMilli + 1000)} />
                  </div>
                </li>
              );
            })}
          </ul>
          <div className="mt-3 grid gap-3">
            <p className="flex items-baseline justify-between" aria-live="polite"><span className="text-lg">Total</span><strong className="font-brand text-4xl tabular-nums">{money(total)}</strong></p>
            <div className="fixed inset-x-0 bottom-0 z-10 border-t-2 border-line bg-card p-3 pb-[calc(0.75rem+env(safe-area-inset-bottom))] md:static md:border-0 md:bg-transparent md:p-0"><Button disabled={total <= 0} onClick={() => setPaying(true)} className="min-h-20 w-full text-2xl">Cobrar {money(total)}</Button></div>
          </div>
        </section>}
      </div>
      {editing && <QuantitySheet item={editing} unit={find(editing.productId)?.unit ?? "pza"} onClose={() => setEditing(undefined)} onSave={(m) => { change(editing.productId!, m); setEditing(undefined); }} />}
      {paying && <PaySheet items={cart} total={total} onClose={() => setPaying(false)} onPaid={() => { setPaying(false); setCart([]); void reload(); }} />}
    </Screen>
  );
}
function QuantitySheet({ item, unit, onClose, onSave }: { item: SaleItem; unit: string; onClose(): void; onSave(milli: number): void }) {
  const [text, setText] = useState(plain(item.quantityMilli, 3));
  const milli = parseQuantity(text);
  return (
    <Sheet title={item.name} onClose={onClose}>
      <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); if (milli != null) onSave(milli); }}>
        <Field label={`Cantidad (${unit})`} autoFocus onFocus={(e) => e.target.select()} inputMode="decimal" value={text} onChange={(e) => setText(e.target.value)} hint={unit === "kg" ? "Ejemplo: 0.250 para un cuarto" : undefined} error={milli == null ? "Escribe solo números" : null} />
        <p className="text-xl">Importe: <strong className="tabular-nums">{money(lineTotal(item.unitPriceCentavos, milli ?? 0))}</strong></p>
        <Button type="submit" disabled={milli == null}>Listo</Button>
      </form>
    </Sheet>
  );
}

export function Charge() {
  const [digits, setDigits] = useState("");
  const [concept, setConcept] = useState("");
  const [paying, setPaying] = useState(false);
  const total = Number(digits || "0");
  const press = (k: string) => setDigits((d) => (k === "←" ? d.slice(0, -1) : `${d}${k}`.replace(/^0+/, "").slice(0, 8)));
  return (
    <Screen title="¿Cuánto es?" back="/">
      <div className="mx-auto grid w-full max-w-md gap-3">
        <output aria-live="polite" className="text-center font-brand text-6xl font-extrabold tabular-nums">{money(total)}</output>
        <div className="grid grid-cols-3 gap-2">{["1", "2", "3", "4", "5", "6", "7", "8", "9", "00", "0", "←"].map((k) => <Button key={k} kind="secondary" className="px-0 text-3xl" aria-label={k === "←" ? "Borrar" : k} onClick={() => press(k)}>{k}</Button>)}</div>
        <div className="fixed inset-x-0 bottom-0 z-10 border-t-2 border-line bg-card p-3 pb-[calc(0.75rem+env(safe-area-inset-bottom))] md:static md:border-0 md:bg-transparent md:p-0"><Button disabled={total <= 0} className="min-h-18 w-full text-2xl" onClick={() => setPaying(true)}>Cobrar</Button></div>
        <More label="Escribir qué vendiste"><Field label="Concepto" maxLength={40} value={concept} onChange={(e) => setConcept(e.target.value)} placeholder="Venta" /></More>
      </div>
      {paying && <PaySheet total={total} items={[{ productId: null, name: concept.trim() || "Venta", unitPriceCentavos: total, quantityMilli: 1000, lineCentavos: 0 }]} onClose={() => setPaying(false)} onPaid={() => { setPaying(false); setDigits(""); setConcept(""); }} />}
    </Screen>
  );
}

const blank = (barcode: string | null = null): Product => ({ id: uid("prd"), name: "", barcode, priceCentavos: 0, unit: "pza", stockMilli: 0, favorite: false });
export function Inventory() {
  const { data: products, reload } = useLoad(() => pos.products());
  const [editing, setEditing] = useState<Product>();
  const [query, setQuery] = useState("");
  const scanned = (code: string) => setEditing(products?.find((p) => p.barcode === code) ?? blank(code));
  return (
    <Screen title="Mis productos" back="/mas" aside={<Button onClick={() => setEditing(blank())}><Plus aria-hidden />Agregar</Button>}>
      <div className="flex items-end gap-3"><Field label="Buscar" type="search" className="flex-1" value={query} onChange={(e) => setQuery(e.target.value)} /><ScanButton onCode={scanned} /></div>
      {products?.length === 0 && <Empty title="Empieza con un producto">Escanea su código de barras o agrégalo a mano. Todo se guarda en este dispositivo, sin internet.</Empty>}
      <ul className="grid gap-2">
        {products?.filter((p) => norm(p.name).includes(norm(query))).map((p) => (
          <li key={p.id}><button type="button" onClick={() => setEditing(p)} className="flex min-h-18 w-full items-center justify-between gap-4 rounded-2xl bg-card px-4 py-3 text-left">
            <span className="min-w-0"><span className="block truncate text-lg font-semibold">{p.name}</span><span className={p.stockMilli <= 0 ? "font-semibold text-danger" : "text-soft"}>{p.stockMilli <= 0 ? `Sin existencias (${quantity(p.stockMilli, p.unit)})` : `Quedan ${quantity(p.stockMilli, p.unit)}`}</span></span>
            <strong className="tabular-nums">{money(p.priceCentavos)}</strong>
          </button></li>
        ))}
      </ul>
      {editing && <ProductSheet product={editing} existing={!!products?.some((p) => p.id === editing.id)} onClose={() => setEditing(undefined)} onDone={() => { setEditing(undefined); void reload(); }} />}
    </Screen>
  );
}
function ProductSheet({ product, existing, onClose, onDone }: { product: Product; existing: boolean; onClose(): void; onDone(): void }) {
  const [p, setP] = useState(product);
  const [price, setPrice] = useState(existing ? plainMoney(product.priceCentavos) : "");
  const [stock, setStock] = useState(existing ? plain(product.stockMilli, 3) : "");
  const { busy, error, run } = useAction();
  const cents = parseMoney(price);
  const negative = stock.startsWith("-");
  const parsed = stock === "" ? 0 : parseQuantity(negative ? stock.slice(1) : stock);
  const milli = parsed == null ? null : negative ? -parsed : parsed;
  return (
    <Sheet title={existing ? "Editar producto" : "Producto nuevo"} onClose={onClose}>
      <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); if (cents != null && milli != null) void run(async () => { await pos.saveProduct({ ...p, priceCentavos: cents, stockMilli: milli }, now()); onDone(); }); }}>
        <Field label="Nombre" required maxLength={80} value={p.name} onChange={(e) => setP({ ...p, name: e.target.value })} />
        <div className="grid gap-4">
          <Field label="Precio" required inputMode="decimal" value={price} onChange={(e) => setPrice(e.target.value)} error={price && cents == null ? "Precio inválido" : null} />
          <Field label="¿Cuántos tienes?" inputMode="decimal" value={stock} onChange={(e) => setStock(e.target.value)} error={milli == null ? "Cantidad inválida" : null} />
        </div>
        <More open={existing || !!product.barcode}>
        <Choice label="Se vende por" value={p.unit} options={[["pza", "Pieza"], ["kg", "Kilo"], ["l", "Litro"]]} onChange={(unit) => setP({ ...p, unit })} />
        <div className="flex items-end gap-3"><Field label="Código de barras" className="flex-1" inputMode="numeric" value={p.barcode ?? ""} onChange={(e) => setP({ ...p, barcode: e.target.value || null })} /><ScanButton onCode={(barcode) => setP((x) => ({ ...x, barcode }))} /></div>
        <Check label="Favorito" hint="Aparece primero al vender" checked={p.favorite} onChange={(e) => setP({ ...p, favorite: e.target.checked })} />
        </More>
        {error && <Note tone="error">{error}</Note>}
        <Button type="submit" busy={busy} disabled={cents == null || milli == null}>Guardar</Button>
        {existing && <Button kind="danger" onClick={() => run(async () => { await pos.archiveProduct(p.id); onDone(); })}>Quitar del inventario</Button>}
      </form>
    </Sheet>
  );
}

const saleStatus = { PENDING: "Pendiente de pago", COMPLETED: "Pagada", CANCELLED: "No se completó" } as const;
export function Sales() {
  const [range, setRange] = useState<"1" | "7" | "30">("1");
  const { data: sales, reload } = useLoad(() => pos.sales(startOfDay(1 - Number(range)), startOfDay(1)), [range]);
  const [open, setOpen] = useState<Sale>();
  const paid = useMemo(() => (sales ?? []).filter((s) => s.status === "COMPLETED" && !s.demo), [sales]);
  const sum = (m?: string) => paid.filter((s) => !m || s.method === m).reduce((a, s) => a + s.totalCentavos, 0);
  return (
    <Screen title="Mis ventas" back="/">
      <Choice label="Periodo" value={range} options={[["1", "Hoy"], ["7", "7 días"], ["30", "30 días"]]} onChange={setRange} />
      <section aria-label="Resumen" className="rounded-3xl bg-brand p-5 text-on-brand">
        <p>{paid.length} {paid.length === 1 ? "venta" : "ventas"}</p><p className="font-brand text-5xl font-extrabold tabular-nums">{money(sum())}</p>
        <p className="mt-2">Efectivo {money(sum("cash"))} · CoDi {money(sum("codi"))}</p>
      </section>
      {sales?.length === 0 && <Empty title="Sin ventas en este periodo" />}
      <ul className="grid gap-2">
        {sales?.map((s) => (
          <li key={s.id}><button type="button" onClick={() => setOpen(s)} className="flex min-h-18 w-full items-center justify-between gap-4 rounded-2xl bg-card px-4 py-3 text-left">
            <span><span className="block font-semibold">{s.items.length === 1 ? s.items[0]!.name : `${s.items.length} productos`}{s.demo && " · DEMO"}</span><span className="text-soft">{date(s.createdAt)}, {clock(s.createdAt)} · {s.method === "cash" ? "Efectivo" : "CoDi"} · {saleStatus[s.status]}</span></span>
            <strong className={`tabular-nums ${s.status === "CANCELLED" ? "line-through" : ""}`}>{money(s.totalCentavos)}</strong>
          </button></li>
        ))}
      </ul>
      {!native && sales && sales.length > 0 && <Button kind="secondary" onClick={() => exportCsv(sales)}>Descargar CSV</Button>}
      {open && <SaleSheet sale={open} onClose={() => { setOpen(undefined); void reload(); }} />}
    </Screen>
  );
}
function SaleSheet({ sale, onClose }: { sale: Sale; onClose(): void }) {
  const [s, setS] = useState(sale);
  const { busy, error, run } = useAction();
  return (
    <Sheet title={money(s.totalCentavos)} onClose={onClose}>
      <Note tone={s.status === "COMPLETED" ? "ok" : s.status === "PENDING" ? "wait" : "info"} title={saleStatus[s.status]}>{s.demo && "Venta de demostración. No se movió dinero."}</Note>
      <ul className="divide-y-2 divide-line">{s.items.map((i, n) => <li key={n} className="flex justify-between gap-3 py-2"><span>{plain(i.quantityMilli, 3)} × {i.name}</span><span className="tabular-nums">{money(i.lineCentavos)}</span></li>)}</ul>
      {s.method === "codi" && s.status !== "COMPLETED" && <Button kind="secondary" busy={busy} onClick={() => run(async () => setS(await refreshSale(s)))}>Revisar si ya llegó el pago</Button>}
      {error && <Note tone="error">{error}</Note>}
    </Sheet>
  );
}
function exportCsv(sales: Sale[]) {
  // A leading =, +, - or @ would run as a formula in a spreadsheet.
  const cell = (v: string | number) => `"${String(v).replace(/^[=+\-@\t]/, "'$&").replaceAll('"', '""')}"`;
  const rows = sales.flatMap((s) => s.items.map((i) => [s.id, new Date(s.createdAt * 1000).toISOString(), s.method, s.status, s.demo ? "demo" : "", i.name, plain(i.quantityMilli, 3), plainMoney(i.unitPriceCentavos), plainMoney(i.lineCentavos)]));
  const csv = [["venta", "fecha_utc", "forma_pago", "estado", "modo", "producto", "cantidad", "precio", "importe"], ...rows].map((r) => r.map(cell).join(",")).join("\r\n");
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob(["﻿", csv], { type: "text/csv" }));
  a.download = `koy-ventas-${new Date().toISOString().slice(0, 10)}.csv`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

export function CashUp() {
  const { data: session, reload } = useLoad(() => pos.currentSession());
  const [text, setText] = useState("");
  const [closed, setClosed] = useState<{ diff: number; expected: number }>();
  const { busy, error, run } = useAction();
  const cents = parseMoney(text);
  const submit = () => run(async () => {
    if (cents == null) return;
    if (session) { const s = await pos.closeSession(cents, now()); setClosed({ diff: cents - s.expectedCentavos, expected: s.expectedCentavos }); }
    else { await pos.openSession(uid("cash"), cents, now()); setClosed(undefined); }
    setText(""); await reload();
  });
  return (
    <Screen title="Corte de caja" back="/mas">
      {closed && <Note tone={closed.diff === 0 ? "ok" : "warn"} title={closed.diff === 0 ? "La caja cuadra" : closed.diff > 0 ? `Sobran ${money(closed.diff)}` : `Faltan ${money(-closed.diff)}`}>Debía haber {money(closed.expected)}.</Note>}
      <form className="grid max-w-md gap-4" onSubmit={(e) => { e.preventDefault(); void submit(); }}>
        {session ? <p className="text-lg">Caja abierta el {date(session.openedAt)} a las {clock(session.openedAt)} con {money(session.openingCentavos)}. Cuenta el efectivo y escribe el total.</p> : <p className="text-lg">Escribe con cuánto efectivo empiezas el día.</p>}
        <Field label={session ? "Efectivo contado" : "Fondo inicial"} inputMode="decimal" value={text} onChange={(e) => setText(e.target.value)} error={text && cents == null ? "Escribe solo números" : null} />
        {error && <Note tone="error">{error}</Note>}
        <Button type="submit" busy={busy} disabled={cents == null}>{session ? "Cerrar caja" : "Abrir caja"}</Button>
      </form>
    </Screen>
  );
}
