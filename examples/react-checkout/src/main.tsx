import { createRoot } from "react-dom/client";
import { KoyCheckout } from "./KoyCheckout";

// In your shop, your server returns this token (see examples/node-merchant).
const token = new URLSearchParams(location.search).get("token") ?? "";
createRoot(document.getElementById("root")!).render(
  <KoyCheckout apiUrl={import.meta.env.VITE_KOY_API_URL ?? "http://localhost:8080/v1"} token={token} onPaid={(c) => console.log("paid", c.mode)} />,
);
