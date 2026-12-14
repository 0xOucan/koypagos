import { House, Menu, Store } from "lucide-react";
import { useEffect, useState } from "react";
import { BrowserRouter, NavLink, Outlet, Route, Routes, useLocation } from "react-router";
import { serverConfig } from "./lib/account";
import type { PublicConfig } from "@koy/sdk";
import { money } from "./lib/format";
import { recover } from "./lib/settle";
import { Home, MoreMenu, Pay, Profile } from "./screens/home";
import { Activity, ListingPage, Market, Meet, Publish } from "./screens/market";
import { CashUp, Charge, Inventory, Sales, Sell } from "./screens/shop";

const tabs = [["/", "Inicio", House], ["/mercado", "Mercado", Store], ["/mas", "Más", Menu]] as const;

function Shell() {
  const [config, setConfig] = useState<PublicConfig>();
  const [offline, setOffline] = useState(!navigator.onLine);
  const [recovered, setRecovered] = useState(0);
  const { pathname } = useLocation();
  useEffect(() => { window.scrollTo(0, 0); }, [pathname]);
  useEffect(() => {
    const sync = async () => {
      setOffline(!navigator.onLine);
      if (!navigator.onLine) return;
      serverConfig().then((c) => setConfig(c), () => {});
      const n = await recover();
      if (n) setRecovered((x) => x + n);
    };
    void sync();
    const t = setInterval(sync, 60_000);
    addEventListener("online", sync); addEventListener("offline", sync);
    return () => { clearInterval(t); removeEventListener("online", sync); removeEventListener("offline", sync); };
  }, []);
  // While charging there is one thing to do and one way back.
  const focus = pathname === "/vender" || pathname === "/cobrar";
  return (
    <div className="min-h-dvh md:pl-28">
      <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-xl focus:bg-card focus:p-4">Saltar al contenido</a>
      <div role="status">
        {config?.trialLimitCentavos != null && <p className="bg-warn px-4 py-2 text-center font-bold text-on-warn">PRUEBA CON DINERO REAL: cobros CoDi de {money(config.trialLimitCentavos)} como máximo</p>}
        {config?.paymentMode === "demo" && <p className="bg-warn px-4 py-2 text-center font-bold text-on-warn">DEMO: no se mueve dinero</p>}
        {offline && <p className="bg-card px-4 py-2 text-center font-semibold">Sin internet. Cobra en efectivo.</p>}
        {recovered > 0 && <p className="bg-lime px-4 py-2 text-center font-semibold text-on-lime">Se confirmaron {recovered} {recovered === 1 ? "pago pendiente" : "pagos pendientes"}. <button type="button" className="min-h-11 px-2 underline" onClick={() => setRecovered(0)}>Entendido</button></p>}
      </div>
      <Outlet />
      <nav aria-label="Principal" className={`fixed inset-x-0 bottom-0 z-10 border-t-2 border-line bg-card pb-[env(safe-area-inset-bottom)] md:block md:inset-y-0 md:right-auto md:w-28 md:border-t-0 md:border-r-2 ${focus ? "hidden" : ""}`}>
        <p aria-hidden className="hidden py-6 text-center font-brand text-3xl font-extrabold text-brand md:block">koy.</p>
        <ul className="grid grid-cols-3 md:grid-cols-1">
          {tabs.map(([to, label, Icon]) => <li key={to}><NavLink to={to} end={to === "/"} className="group flex min-h-22 flex-col items-center justify-center gap-0.5 text-lg font-semibold text-soft aria-[current=page]:text-brand"><span className="rounded-full px-5 py-1 group-aria-[current=page]:bg-lime group-aria-[current=page]:text-on-lime"><Icon aria-hidden className="size-8" /></span>{label}</NavLink></li>)}
        </ul>
      </nav>
    </div>
  );
}
export const App = () => (
  <BrowserRouter>
    <Routes>
      <Route path="/pagar/:token" element={<Pay />} />
      <Route element={<Shell />}>
        <Route index element={<Home />} />
        <Route path="vender" element={<Sell />} />
        <Route path="cobrar" element={<Charge />} />
        <Route path="inventario" element={<Inventory />} />
        <Route path="ventas" element={<Sales />} />
        <Route path="corte" element={<CashUp />} />
        <Route path="mercado" element={<Market />} />
        <Route path="mercado/publicar" element={<Publish />} />
        <Route path="mercado/:id" element={<ListingPage />} />
        <Route path="actividad" element={<Activity />} />
        <Route path="encuentro" element={<Meet />} />
        <Route path="mas" element={<MoreMenu />} />
        <Route path="perfil" element={<Profile />} />
        <Route path="*" element={<Home />} />
      </Route>
    </Routes>
  </BrowserRouter>
);
