/**
 * Seller for the public trial: publishes one listing and answers paid contact
 * requests with a made-up phone number, so anyone can see the whole flow.
 * It uses the same public API and the same encryption as the app.
 *
 * KOY_API      https://api.example.mx/v1
 * KOY_SELLER   64 hex characters, the account's backup key
 * KOY_PHOTO    optional path to the listing photo
 * `node seller.mjs id` prints the account id and exits.
 */
import { readFile } from "node:fs/promises";
import { openAccount, sealContact, verifyKey } from "@koy/crypto";
import { KoyApiError, KoyClient } from "@koy/sdk";

const { KOY_API, KOY_SELLER, KOY_PHOTO } = process.env;
if (!/^[0-9a-f]{64}$/.test(KOY_SELLER ?? "")) throw new Error("KOY_SELLER must be 64 hex characters");
const me = openAccount(KOY_SELLER);
if (process.argv[2] === "id") { console.log(me.id); process.exit(0); }

const FAKE_CONTACT = { PHONE: "55 0000 0000 (número ficticio de prueba)", BUSINESS_ADDRESS: "Calle de Prueba 123 (dirección ficticia)" };
const LISTING = {
  kind: "SERVICES",
  title: "Arreglo tu bici a domicilio (anuncio de prueba)",
  description: "Frenos, cambios y parches. Este anuncio es de koy. y sirve para probar el flujo con dinero real: pagas un centavo con CoDi y recibes un contacto ficticio cifrado en unos segundos. El centavo va a la cuenta de pruebas de Pey y no se devuelve.",
  category: "bicicletas", priceCentavos: 12000, area: "Narvarte", contactPriceCentavos: 1,
};

let token;
const koy = new KoyClient({ baseUrl: KOY_API, apiKey: () => token });
async function signIn() {
  token = undefined;
  const c = await koy.identity.challenge(me.authKey);
  if (c.message !== `KOY inicio de sesion v1\n${c.challenge}`) throw new Error("unexpected sign-in message");
  token = (await koy.identity.verify({ challenge: c.challenge, signature: me.sign(c.message), encKey: me.encKey, encKeySignature: me.encKeySignature })).token;
}

let published = false;
async function publish() {
  const mine = (await koy.listings.list({ seller: me.id })).length > 0;
  if (!mine) {
    const l = await koy.listings.create(LISTING);
    if (KOY_PHOTO) await koy.listings.uploadPhoto(l.id, new Blob([await readFile(KOY_PHOTO)]));
    console.log("published", l.id);
  }
  published = true;
}
async function answer() {
  for (const r of await koy.reveal.list()) {
    if (r.sellerId !== me.id || r.status !== "PAYMENT_VERIFIED") continue;
    if (!verifyKey(r.buyerId, r.buyerAuthKey, r.buyerEncKey, r.buyerEncKeySig)) { console.warn("bad buyer key", r.id); continue; }
    const context = { requestId: r.id, listingId: r.listingId, scope: r.scope, buyerId: r.buyerId, sellerId: r.sellerId };
    await koy.reveal.authorize(r.id, sealContact(KOY_SELLER, r.buyerEncKey, context, FAKE_CONTACT[r.scope]));
    console.log("answered", r.id);
  }
}

for (;;) {
  try {
    if (!token) await signIn();
    if (!published) await publish();
    await answer();
  } catch (e) {
    if (e instanceof KoyApiError && e.status === 401) token = undefined;
    console.warn(e instanceof Error ? e.message : e);
    await new Promise((r) => setTimeout(r, 10_000));
  }
  await new Promise((r) => setTimeout(r, 4000));
}
