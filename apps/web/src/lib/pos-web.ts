import { Dexie, type Table } from "dexie";
import { lineTotal } from "./format";
import type { CashSession, Pos, Product, Sale } from "./pos";

type Row<T> = T & { archived?: number };
interface Movement { id?: number; productId: string; deltaMilli: number; reason: string; ref: string; createdAt: number }

class Db extends Dexie {
  products!: Table<Row<Product>, string>;
  sales!: Table<Sale, string>;
  movements!: Table<Movement, number>;
  sessions!: Table<CashSession, string>;
  settings!: Table<{ key: string; value: string }, string>;
  vault!: Table<{ id: string; key: CryptoKey; iv: Uint8Array; data: ArrayBuffer }, string>;
  constructor(name: string) {
    super(name);
    this.version(1).stores({
      products: "id, barcode", sales: "id, createdAt, &paymentId", movements: "++id, &[reason+ref+productId], productId",
      sessions: "id, openedAt", settings: "key", vault: "id",
    });
  }
}
const invalid = (m: string) => new Error(m);

export function createWebPos(name = "koy"): Pos & { movements(): Promise<Movement[]> } {
  const db = new Db(name);
  // `paymentId` is left undefined in storage while empty: unique indexes skip it.
  const out = (s: Sale): Sale => ({ ...s, paymentId: s.paymentId ?? null });

  /** Must run inside a transaction. Moves stock once per sale. */
  async function complete(sale: Sale, now: number): Promise<boolean> {
    if (sale.status === "COMPLETED") return false;
    await db.sales.update(sale.id, { status: "COMPLETED", completedAt: now });
    const totals = new Map<string, number>();
    for (const i of sale.items) if (i.productId) totals.set(i.productId, (totals.get(i.productId) ?? 0) + i.quantityMilli);
    for (const [productId, milli] of totals) {
      await db.movements.add({ productId, deltaMilli: -milli, reason: "sale", ref: sale.id, createdAt: now });
      await db.products.where("id").equals(productId).modify((p) => { p.stockMilli -= milli; });
    }
    return true;
  }
  async function current(): Promise<CashSession | null> {
    const s = (await db.sessions.toArray()).find((x) => x.closedAt == null);
    if (!s) return null;
    const cash = await db.sales.filter((x) => x.method === "cash" && x.status === "COMPLETED" && (x.completedAt ?? 0) >= s.openedAt).toArray();
    return { ...s, expectedCentavos: cash.reduce((a, x) => a + x.totalCentavos, s.openingCentavos) };
  }

  return {
    movements: () => db.movements.toArray(),
    products: async () => (await db.products.filter((p) => !p.archived).toArray()).sort((a, b) => Number(b.favorite) - Number(a.favorite) || a.name.localeCompare(b.name, "es")),
    saveProduct: (p, now) => db.transaction("rw", db.products, db.movements, async () => {
      const name = p.name.trim();
      if (!name) throw invalid("El producto necesita un nombre");
      if (p.priceCentavos < 0) throw invalid("El precio no puede ser negativo");
      const barcode = p.barcode?.trim() || null;
      if (barcode) {
        for (const other of await db.products.where("barcode").equals(barcode).toArray()) {
          if (other.id === p.id) continue;
          if (!other.archived) throw invalid("Ya hay un producto con ese código de barras");
          await db.products.update(other.id, { barcode: null });
        }
      }
      const before = (await db.products.get(p.id))?.stockMilli ?? 0;
      await db.products.put({ ...p, name, barcode, archived: 0 });
      if (p.stockMilli !== before) await db.movements.add({ productId: p.id, deltaMilli: p.stockMilli - before, reason: "adjust", ref: crypto.randomUUID(), createdAt: now });
    }),
    archiveProduct: async (id) => { await db.products.update(id, { archived: 1 }); },
    createSale: (s) => db.transaction("rw", db.sales, db.products, db.movements, async () => {
      const existing = await db.sales.get(s.id);
      if (existing) return out(existing);
      if (!s.items.length) throw invalid("La venta está vacía");
      const items = s.items.map((i) => {
        if (i.quantityMilli <= 0 || i.unitPriceCentavos < 0) throw invalid("Cantidad o precio inválido");
        return { ...i, lineCentavos: lineTotal(i.unitPriceCentavos, i.quantityMilli) };
      });
      const total = items.reduce((a, i) => a + i.lineCentavos, 0);
      if (total <= 0) throw invalid("El total debe ser mayor a cero");
      if (!Number.isSafeInteger(total)) throw invalid("Monto demasiado grande");
      const received = s.method === "cash" ? (s.cashReceivedCentavos ?? total) : null;
      if (received != null && received < total) throw invalid("El efectivo recibido no alcanza");
      const sale = { id: s.id, createdAt: s.now, completedAt: null, totalCentavos: total, method: s.method, status: "PENDING", cashReceivedCentavos: received, demo: s.demo, items } as unknown as Sale;
      await db.sales.add(sale);
      if (s.method === "cash") await complete(sale, s.now);
      return out((await db.sales.get(s.id))!);
    }),
    attachPayment: (saleId, paymentId, demo) => db.transaction("rw", db.sales, async () => {
      const s = await db.sales.get(saleId);
      if (s?.status !== "PENDING" || s.method !== "codi") throw invalid("La venta ya no está pendiente");
      await db.sales.update(saleId, { paymentId, demo });
    }),
    completeCodi: (paymentId, now) => db.transaction("rw", db.sales, db.products, db.movements, async () => {
      const s = await db.sales.where("paymentId").equals(paymentId).first();
      if (!s) throw invalid("No hay venta para ese pago");
      return complete(s, now);
    }),
    cancelSale: (id) => db.transaction("rw", db.sales, async () => {
      if ((await db.sales.get(id))?.status === "PENDING") await db.sales.update(id, { status: "CANCELLED" });
    }),
    sale: async (id) => { const s = await db.sales.get(id); return s ? out(s) : null; },
    sales: async (from, to) => (await db.sales.where("createdAt").between(from, to, true, false).reverse().sortBy("createdAt")).map(out),
    unsettled: async (since) => (await db.sales.where("createdAt").aboveOrEqual(since).filter((s) => s.method === "codi" && s.status !== "COMPLETED" && (!!s.paymentId || s.status === "PENDING")).toArray()).map(out),
    openSession: (id, openingCentavos, openedAt) => db.transaction("rw", db.sessions, db.sales, async () => {
      if (openingCentavos < 0) throw invalid("El fondo no puede ser negativo");
      if (await current()) throw invalid("La caja ya está abierta");
      const s = { id, openedAt, closedAt: null, openingCentavos, countedCentavos: null, expectedCentavos: openingCentavos };
      await db.sessions.add(s);
      return (await current())!;
    }),
    currentSession: () => db.transaction("r", db.sessions, db.sales, current),
    closeSession: (countedCentavos, closedAt) => db.transaction("rw", db.sessions, db.sales, async () => {
      const s = await current();
      if (!s) throw invalid("La caja está cerrada");
      const closed = { ...s, closedAt, countedCentavos };
      await db.sessions.put(closed);
      return closed;
    }),
    setting: async (key) => (await db.settings.get(key))?.value ?? null,
    setSetting: async (key, value) => { await db.settings.put({ key, value }); },
    readSecret: async () => {
      const v = await db.vault.get("master");
      return v ? new TextDecoder().decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: v.iv as BufferSource }, v.key, v.data)) : null;
    },
    // A non-extractable key protects the stored copy, not against scripts in this page.
    writeSecret: async (value) => {
      const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
      const iv = crypto.getRandomValues(new Uint8Array(12));
      await db.vault.put({ id: "master", key, iv, data: await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, new TextEncoder().encode(value)) });
      await navigator.storage?.persist?.();
    },
  };
}
export const webPos: Pos = createWebPos();
