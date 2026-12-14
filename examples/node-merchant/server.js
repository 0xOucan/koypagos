// A shop server. The developer key stays here; the browser only gets a checkout token.
import { createServer } from "node:http";
import { KoyApiError, KoyClient } from "@koy/sdk";

const { KOY_API_URL = "http://localhost:8080/v1", KOY_API_KEY, PORT = "3000" } = process.env;
if (!KOY_API_KEY) throw new Error("KOY_API_KEY is required");
const koy = new KoyClient({ baseUrl: KOY_API_URL, apiKey: KOY_API_KEY });
// Prices come from the server, never from the browser.
const orders = new Map([["1042", { amountCentavos: 15_000, concept: "Pedido 1042" }]]);

createServer(async (req, res) => {
  const send = (status, body) => { res.writeHead(status, { "content-type": "application/json" }); res.end(JSON.stringify(body)); };
  const [, id, action] = /^\/orders\/(\w+)\/(pay|status)$/.exec(req.url ?? "") ?? [];
  const order = orders.get(id);
  if (!order) return send(404, { error: "Pedido no encontrado" });
  try {
    if (action === "pay" && req.method === "POST") {
      // The order id is the idempotency key: a double click creates one charge.
      const p = await koy.payments.create({ amountCentavos: order.amountCentavos, concept: order.concept }, { idempotencyKey: `order-${id}` });
      order.paymentId = p.id;
      return send(200, { checkoutToken: p.checkoutToken });
    }
    if (!order.paymentId) return send(200, { paid: false });
    const p = await koy.payments.get(order.paymentId);
    // Deliver only for PAID and live. In demo mode nothing was really paid.
    return send(200, { status: p.status, mode: p.mode, deliver: p.status === "PAID" && p.mode === "live" });
  } catch (e) {
    return send(e instanceof KoyApiError ? 502 : 500, { error: e.message });
  }
}).listen(Number(PORT), () => console.log(`http://localhost:${PORT}`));
