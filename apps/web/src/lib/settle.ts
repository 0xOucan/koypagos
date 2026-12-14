import { withAccount } from "./account";
import { now } from "./format";
import { pos, type Sale } from "./pos";

/** Applies the server's verdict for one local CoDi sale. */
export async function refreshSale(sale: Sale): Promise<Sale> {
  if (!sale.paymentId) {
    // Interrupted before a QR existed on screen: nobody could have paid it.
    if (now() - sale.createdAt > 60) await pos.cancelSale(sale.id);
    return (await pos.sale(sale.id))!;
  }
  const id = sale.paymentId;
  const p = await withAccount((c) => c.payments.get(id));
  if (p.status === "PAID") await pos.completeCodi(id, now());
  else if (p.status === "FAILED" || p.status === "EXPIRED") await pos.cancelSale(sale.id);
  return (await pos.sale(sale.id))!;
}

/** After a restart or reconnection. Cancelled sales are included: money can arrive late. */
export async function recover(): Promise<number> {
  let done = 0;
  for (const s of await pos.unsettled(now() - 3 * 86400)) {
    try {
      if ((await refreshSale(s)).status === "COMPLETED") done++;
    } catch { /* still offline; the next pass retries */ }
  }
  return done;
}
