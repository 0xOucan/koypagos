/**
 * Seller for the public trial: publishes a few listings and answers paid contact
 * requests with a made-up phone number, so anyone can see the whole flow.
 * It uses the same public API and the same encryption as the app.
 *
 * KOY_API      https://api.example.mx/v1
 * KOY_SELLER   64 hex characters, the account's backup key
 * KOY_PHOTOS   optional folder with the listing photos
 * `node seller.mjs id` prints the account id and exits.
 */
import { readFile } from "node:fs/promises";
import { openAccount, sealContact, verifyKeys } from "@koy/crypto";
import { KoyApiError, KoyClient } from "@koy/sdk";

const { KOY_API, KOY_SELLER, KOY_PHOTOS } = process.env;
if (!/^[0-9a-f]{64}$/.test(KOY_SELLER ?? "")) throw new Error("KOY_SELLER must be 64 hex characters");
const me = openAccount(KOY_SELLER);
if (process.argv[2] === "id") { console.log(me.id); process.exit(0); }

const FAKE_CONTACT = { PHONE: "55 0000 0000 (número ficticio de prueba)", BUSINESS_ADDRESS: "Calle de Prueba 123 (dirección ficticia)" };
const NOTE = " Es un anuncio de prueba de koy.: pagas un centavo real con CoDi y recibes un contacto ficticio, cifrado, en unos segundos. El centavo va a la cuenta de pruebas de Pey y no se devuelve.";
const listing = (photo, title, description, rest) => [photo, { kind: "SERVICES", contactPriceCentavos: 1, ...rest, title: `${title} (anuncio de prueba)`, description: description + NOTE }];
// Published oldest first, so the first one ends at the bottom of the market.
const LISTINGS = [
  listing("macetas", "Macetas de barro pintadas", "Hechas y pintadas a mano, tres tamaños.", { kind: "GOODS", condition: "NEW", category: "hogar", priceCentavos: 9000, area: "Coyoacán" }),
  listing("guitarra", "Clases de guitarra para empezar", "Una hora, a tu ritmo. Te presto guitarra.", { category: "clases", priceCentavos: 15000, area: "Roma Sur" }),
  listing("tamales", "Tamales por encargo", "Verdes, de mole y de rajas. Con un día de aviso.", { category: "alimentos", priceCentavos: 1800, area: "Narvarte" }),
  listing("bici", "Arreglo tu bici a domicilio", "Frenos, cambios y parches.", { category: "bicicletas", priceCentavos: 12000, area: "Narvarte" }),
];

let token;
const koy = new KoyClient({ baseUrl: KOY_API, apiKey: () => token });
async function signIn() {
  token = undefined;
  const c = await koy.identity.challenge(me.authKey);
  if (c.message !== `KOY inicio de sesion v1\n${c.challenge}`) throw new Error("unexpected sign-in message");
  token = (await koy.identity.verify({ challenge: c.challenge, signature: me.sign(c.message), encKey: me.encKey, encKeySignature: me.encKeySignature, hybridKey: me.hybridKey, hybridKeySignature: me.hybridKeySignature })).token;
}

let published = false;
async function publish() {
  const mine = new Set((await koy.listings.list({ seller: me.id })).map((l) => l.title));
  for (const [photo, l] of LISTINGS) {
    if (mine.has(l.title)) continue;
    const { id } = await koy.listings.create(l);
    if (KOY_PHOTOS) await koy.listings.uploadPhoto(id, new Blob([await readFile(`${KOY_PHOTOS}/${photo}.png`)]));
    console.log("published", id);
  }
  published = true;
}
async function answer() {
  for (const r of await koy.reveal.list()) {
    if (r.sellerId !== me.id || r.status !== "PAYMENT_VERIFIED") continue;
    const buyer = { id: r.buyerId, authKey: r.buyerAuthKey, encKey: r.buyerEncKey, encKeySignature: r.buyerEncKeySig, hybridKey: r.buyerHybridKey, hybridKeySignature: r.buyerHybridKeySig };
    if (!verifyKeys(buyer)) { console.warn("bad buyer key", r.id); continue; }
    const context = { requestId: r.id, listingId: r.listingId, scope: r.scope, buyerId: r.buyerId, sellerId: r.sellerId };
    await koy.reveal.authorize(r.id, sealContact(KOY_SELLER, buyer, context, FAKE_CONTACT[r.scope]));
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
