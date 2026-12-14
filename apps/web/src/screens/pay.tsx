import { Banknote, QrCode } from "lucide-react";
import { useEffect, useState } from "react";
import { api, serverConfig, withAccount } from "../lib/account";
import { clock, money, now, parseMoney, plainMoney, uid } from "../lib/format";
import { pos, type Sale, type SaleItem } from "../lib/pos";
import { celebrate } from "../lib/settings";
import { refreshSale } from "../lib/settle";
import { Button, Field, Note, PeyMark, QrImage, Sheet, useAction, useLoad } from "../ui";
import type { Checkout, Payment } from "@koy/sdk";

/** Cash or CoDi for a set of items. */
export function PaySheet({ items, total, onClose, onPaid }: { items: SaleItem[]; total: number; onClose(): void; onPaid(): void }) {
  const [step, setStep] = useState<"choose" | "cash" | "codi">("choose");
  const [saleId] = useState(() => uid("sale"));
  const [done, setDone] = useState<Sale>();
  if (done) {
    const change = (done.cashReceivedCentavos ?? done.totalCentavos) - done.totalCentavos;
    return (
      <Sheet title={done.demo ? "Pago de demostración" : "Venta terminada"} onClose={onPaid}>
        <Note tone="ok" title={done.method === "codi" ? "Pago CoDi confirmado" : "Pago en efectivo registrado"}>{money(done.totalCentavos)}{done.demo && " — DEMO, no se movió dinero"}</Note>
        {done.method === "cash" && <p className="text-center"><span className="block text-soft">Cambio</span><span className="font-brand text-5xl font-extrabold tabular-nums">{money(change)}</span></p>}
        <Button onClick={onPaid}>Nueva venta</Button>
      </Sheet>
    );
  }
  const finish = (s: Sale) => { celebrate(); setDone(s); };
  return (
    <Sheet title={`Cobrar ${money(total)}`} onClose={onClose}>
      {step === "choose" && <>
        <Button onClick={() => setStep("cash")} className="min-h-20 text-xl"><Banknote aria-hidden className="size-8" />Efectivo</Button>
        <Button onClick={() => setStep("codi")} className="min-h-20 bg-lime text-xl text-on-lime"><QrCode aria-hidden className="size-8" />CoDi con QR</Button>
        <p className="text-soft">CoDi necesita internet. Quien paga usa la app de su banco y no necesita cuenta de KOY.</p>
      </>}
      {step === "cash" && <Cash total={total} onPay={async (received) => finish(await pos.createSale({ id: saleId, items, method: "cash", cashReceivedCentavos: received, demo: false, now: now() }))} />}
      {step === "codi" && <Codi saleId={saleId} items={items} total={total} onPaid={finish} />}
    </Sheet>
  );
}

function Cash({ total, onPay }: { total: number; onPay(received: number): Promise<void> }) {
  const [text, setText] = useState("");
  const { busy, error, run } = useAction();
  const received = text ? parseMoney(text) : total;
  const short = received != null && received < total;
  const bills = [...new Set([total, ...[5000, 10000, 20000, 50000].filter((b) => b > total)])].slice(0, 4);
  return (
    <form className="grid gap-4" onSubmit={(e) => { e.preventDefault(); if (received != null && !short) void run(() => onPay(received)); }}>
      <div className="grid grid-cols-2 gap-3">{bills.map((b) => <Button key={b} kind="secondary" aria-pressed={received === b} onClick={() => setText(plainMoney(b))}>{b === total ? "Exacto" : money(b)}</Button>)}</div>
      <Field label="¿Con cuánto paga?" inputMode="decimal" value={text} placeholder={plainMoney(total)} onChange={(e) => setText(e.target.value)} error={received == null ? "Escribe solo números" : short ? `Faltan ${money(total - received)}` : null} />
      <p className="flex items-baseline justify-between text-xl"><span>Cambio</span><strong className="text-3xl tabular-nums">{money(Math.max(0, (received ?? total) - total))}</strong></p>
      {error && <Note tone="error">{error}</Note>}
      <Button type="submit" busy={busy} disabled={received == null || short}>Terminar venta</Button>
    </form>
  );
}

function Codi({ saleId, items, total, onPaid }: { saleId: string; items: SaleItem[]; total: number; onPaid(s: Sale): void }) {
  const [p, setP] = useState<Payment>();
  const [key, setKey] = useState(saleId);
  const { busy, error, run } = useAction();

  const start = (id: string) => run(async () => {
    // Saved before the network call, so a crash can always be recovered.
    await pos.createSale({ id, items, method: "codi", cashReceivedCentavos: null, demo: false, now: now() });
    const concept = items.length === 1 ? items[0]!.name.slice(0, 40) : `Compra de ${items.length} productos`;
    try {
      const pay = await withAccount((c) => c.payments.create({ amountCentavos: total, concept, reference: id }, { idempotencyKey: id }));
      await pos.attachPayment(id, pay.id, pay.mode === "demo");
      setP(pay);
    } catch (e) { await pos.cancelSale(id); throw e; }
  });
  useEffect(() => { void start(key); }, [key]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (p?.status !== "PENDING" && p?.status !== "CREATED") return;
    let live = true;
    const t = setInterval(async () => {
      try {
        const next = await withAccount((c) => c.payments.get(p.id));
        if (!live) return;
        if (next.status === "PAID") { clearInterval(t); onPaid(await refreshSale((await pos.sale(key))!)); }
        else if (next.status !== p.status || next.qrString !== p.qrString) setP(next);
      } catch { /* connection lost: keep polling, nothing is assumed */ }
    }, 2500);
    return () => { live = false; clearInterval(t); };
  }, [p, key]); // eslint-disable-line react-hooks/exhaustive-deps

  const retry = <Button kind="secondary" onClick={() => { setP(undefined); setKey(uid("sale")); }}>Generar otro QR</Button>;
  if (error) return <Note tone="error" title="No se pudo crear el cobro" action={retry}>{error}. También puedes cobrar en efectivo.</Note>;
  if (busy || !p) return <Note tone="wait">Creando el código QR…</Note>;
  return <ChargeView p={p} retry={retry} />;
}

const problems: Record<string, string> = {
  FAILED: "Pey no pudo crear el cobro. No se cobró nada.",
  EXPIRED: "El código venció sin recibir el pago.",
  RECONCILIATION_REQUIRED: "Llegó dinero, pero no coincide con el cobro. No entregues hasta revisar la cuenta bancaria.",
};
type Charge = Pick<Checkout, "status" | "mode" | "qrString" | "amountCentavos" | "expiresAt"> & { checkoutToken?: string };
/** Shared by the shop's screen and the public payment page. */
export function ChargeView({ p, retry, token }: { p: Charge; retry?: React.ReactNode; token?: string }) {
  const { busy, error, run } = useAction();
  const { data: config } = useLoad(serverConfig);
  const problem = problems[p.status];
  const demoToken = token ?? p.checkoutToken;
  if (problem) return <Note tone={p.status === "RECONCILIATION_REQUIRED" ? "warn" : "error"} title="El cobro no se completó" action={p.status !== "RECONCILIATION_REQUIRED" && retry}>{problem}</Note>;
  return <>
    {p.qrString && <QrImage value={p.qrString} label={`Código QR para pagar ${money(p.amountCentavos)}`} />}
    <p className="text-center font-brand text-4xl font-extrabold tabular-nums">{money(p.amountCentavos)}</p>
    <Note tone="wait" title="Esperando el pago">{p.mode === "demo" ? "Este QR es de demostración. Ningún banco puede leerlo." : "Abre la app de tu banco, entra a CoDi y escanea el código."} Vence: {clock(p.expiresAt)}</Note>
    {config?.trialLimitCentavos != null && <Note tone="warn" title="Es dinero real">El pago va a la cuenta de pruebas que Pey publica para este fin. No se devuelve.</Note>}
    {p.mode === "demo" && demoToken && <Button kind="secondary" busy={busy} onClick={() => run(() => api().checkout.simulate(demoToken))}>Simular pago (DEMO)</Button>}
    {error && <Note tone="error">{error}</Note>}
    <PeyMark />
  </>;
}
