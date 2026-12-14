// Prints a developer key for a new merchant on a demo API. Used by scripts/examples-test.sh.
import { newMasterSecret, openAccount } from "../src/index";

const api = process.env.KOY_API_URL!;
const a = openAccount(newMasterSecret());
async function post(path: string, body: unknown, token = "") {
  const r = await fetch(api + path, { method: "POST", headers: { "content-type": "application/json", authorization: `Bearer ${token}` }, body: JSON.stringify(body) });
  if (!r.ok) throw new Error(`${path}: ${r.status} ${await r.text()}`);
  return r.json();
}
const c = await post("/auth/challenge", { authKey: a.authKey });
const { token } = await post("/auth/verify", { challenge: c.challenge, signature: a.sign(c.message), encKey: a.encKey, encKeySignature: a.encKeySignature, hybridKey: a.hybridKey, hybridKeySignature: a.hybridKeySignature });
await post("/merchants", { name: "Tienda de ejemplo", clabe: "012180000000000002", isBusiness: false, acceptsTerms: true }, token);
console.log((await post("/developers/keys", { name: "ejemplos", scopes: ["payments:write", "payments:read"] }, token)).apiKey);
