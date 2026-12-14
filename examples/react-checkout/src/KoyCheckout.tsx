import { KoyClient, type Checkout } from "@koy/sdk";
import { toDataURL } from "qrcode";
import { useEffect, useState } from "react";

/** Shows one charge. It needs only the public checkout token, never an API key. */
export function KoyCheckout({ apiUrl, token, onPaid }: { apiUrl: string; token: string; onPaid(c: Checkout): void }) {
  const [charge, setCharge] = useState<Checkout>();
  const [qr, setQr] = useState("");
  const [error, setError] = useState(false);
  useEffect(() => {
    const koy = new KoyClient({ baseUrl: apiUrl });
    let stop = false, timer = 0;
    const poll = async () => {
      let done = false;
      try {
        const c = await koy.checkout.get(token);
        if (stop) return;
        setCharge(c); setError(false);
        if (c.qrString) setQr(await toDataURL(c.qrString, { margin: 4, width: 320 }));
        done = c.status !== "PENDING" && c.status !== "CREATED";
        if (c.status === "PAID") onPaid(c);
      } catch { if (!stop) setError(true); }
      if (!stop && !done) timer = window.setTimeout(poll, 3000);
    };
    void poll();
    return () => { stop = true; clearTimeout(timer); };
  }, [apiUrl, token]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!charge) return <p role="status">{error ? "Sin conexión. Reintentando…" : "Cargando…"}</p>;
  const amount = (charge.amountCentavos / 100).toLocaleString("es-MX", { style: "currency", currency: "MXN" });
  return (
    <section aria-live="polite">
      {charge.mode === "demo" && <strong>DEMO: no mueve dinero</strong>}
      <h1>{amount}</h1>
      {charge.status === "PAID" ? <p>Pago recibido</p> : charge.status === "PENDING" && qr
        ? <><img src={qr} alt="Código QR de CoDi" width={320} height={320} /><p>Abre la app de tu banco, entra a CoDi y escanea el código.</p></>
        : <p>Este cobro ya no está disponible.</p>}
    </section>
  );
}
