/**
 * Client-side keys and contact encryption. Primitives come from the @noble
 * packages; this file only composes them. @noble/post-quantum has no
 * independent audit yet: that is one reason the new format is a hybrid.
 */
import { xchacha20poly1305 } from "@noble/ciphers/chacha.js";
import { ed25519, x25519 } from "@noble/curves/ed25519.js";
import { ml_kem768_x25519 as xwing } from "@noble/post-quantum/hybrid.js";
import { hkdf } from "@noble/hashes/hkdf.js";
import { sha256 } from "@noble/hashes/sha2.js";
import { bytesToHex, concatBytes, hexToBytes, randomBytes, utf8ToBytes } from "@noble/hashes/utils.js";

export { bytesToHex, hexToBytes };

export interface Account {
  id: string;
  authKey: string;
  encKey: string;
  encKeySignature: string;
  /** X-Wing public key (ML-KEM-768 + X25519), signed together with encKey. */
  hybridKey: string;
  hybridKeySignature: string;
  sign(message: string): string;
}
export interface Envelope {
  /** 1: X25519. 2: X-Wing, so a recording is safe unless both X25519 and ML-KEM-768 are broken. */
  v: 1 | 2;
  /** v1: ephemeral X25519 key, 32 bytes. v2: X-Wing encapsulation, 1120 bytes. */
  ephemeralKey: string;
  nonce: string;
  ciphertext: string;
  signature: string;
}
/** What the server says are the buyer's keys. The seller checks them before sealing. */
export interface BuyerKeys {
  id: string;
  authKey: string;
  encKey: string;
  encKeySignature: string;
  hybridKey?: string | null;
  hybridKeySignature?: string | null;
}
/** Everything the ciphertext is bound to. Changing any field breaks decryption. */
export interface RevealContext {
  requestId: string;
  listingId: string;
  scope: string;
  buyerId: string;
  sellerId: string;
}

export const newMasterSecret = (): string => bytesToHex(randomBytes(32));

/** One independent 32-byte key per purpose. */
export const derive = (master: string, purpose: string): Uint8Array =>
  hkdf(sha256, hexToBytes(master), utf8ToBytes("koy/v1"), utf8ToBytes(purpose), 32);

/** Must match `account_id` in services/api/src/auth.rs. */
export const accountId = (authKey: string): string => `koy_${bytesToHex(sha256(hexToBytes(authKey))).slice(0, 40)}`;

const encKeyMessage = (encKey: string) => utf8ToBytes(`KOY llave de cifrado v1\n${encKey}`);
/** Must match `hybrid_key_message` in services/api/src/auth.rs. */
const hybridKeyMessage = (encKey: string, hybridKey: string) => utf8ToBytes(`KOY llave de cifrado v2\n${encKey}\n${hybridKey}`);

// X25519 ignores the top bit of a public key (RFC 7748, section 5). An account with a
// hybrid key sets it, so the signature that old apps already check also says "there is a
// hybrid key": a server that hides it is caught instead of getting the weaker format.
const MARK = 0x80;
const marked = (encKey: string) => (hexToBytes(encKey)[31]! & MARK) !== 0;

export function openAccount(master: string): Account {
  if (!/^[0-9a-f]{64}$/.test(master)) throw new Error("La clave de respaldo no es válida");
  const authSecret = derive(master, "auth");
  const authKey = bytesToHex(ed25519.getPublicKey(authSecret));
  const enc = x25519.getPublicKey(derive(master, "contact"));
  enc[31]! |= MARK;
  const encKey = bytesToHex(enc);
  const hybridKey = bytesToHex(xwing.keygen(derive(master, "contact-hybrid")).publicKey);
  return {
    id: accountId(authKey),
    authKey,
    encKey,
    encKeySignature: bytesToHex(ed25519.sign(encKeyMessage(encKey), authSecret)),
    hybridKey,
    hybridKeySignature: bytesToHex(ed25519.sign(hybridKeyMessage(encKey, hybridKey), authSecret)),
    sign: (message) => bytesToHex(ed25519.sign(utf8ToBytes(message), authSecret)),
  };
}

// Length-free concatenation is safe: ids and scopes never contain "|".
const contextBytes = (v: 1 | 2, c: RevealContext) =>
  utf8ToBytes([`koy/reveal/v${v}`, c.requestId, c.listingId, c.scope, c.buyerId, c.sellerId].join("|"));

function messageKey(shared: Uint8Array, ephemeral: Uint8Array, buyer: Uint8Array, context: Uint8Array) {
  return hkdf(sha256, shared, concatBytes(ephemeral, buyer), context, 32);
}
const signedBytes = (context: Uint8Array, e: Omit<Envelope, "signature">) =>
  concatBytes(context, utf8ToBytes(`|${e.ephemeralKey}|${e.nonce}|${e.ciphertext}`));

/** Checks that the keys really belong to the buyer id, so the server can neither swap one nor hide the hybrid one. */
export function verifyKeys(b: BuyerKeys): boolean {
  try {
    const auth = hexToBytes(b.authKey);
    const signed = (message: Uint8Array, signature: string) => ed25519.verify(hexToBytes(signature), message, auth, { zip215: false });
    if (accountId(b.authKey) !== b.id || !signed(encKeyMessage(b.encKey), b.encKeySignature)) return false;
    if (!b.hybridKey) return !marked(b.encKey);
    return signed(hybridKeyMessage(b.encKey, b.hybridKey), b.hybridKeySignature ?? "");
  } catch {
    return false;
  }
}

/** Seals for a buyer. Accounts of apps older than the hybrid key get v1; everyone else v2, never v1. */
export function sealContact(sellerMaster: string, b: BuyerKeys, context: RevealContext, plaintext: string): Envelope {
  if (b.id !== context.buyerId || !verifyKeys(b)) throw new Error("La llave del comprador no es auténtica. No compartas tus datos");
  const v = b.hybridKey ? 2 : 1;
  const ctx = contextBytes(v, context);
  let buyer: Uint8Array, ephemeral: Uint8Array, shared: Uint8Array;
  if (b.hybridKey) {
    buyer = hexToBytes(b.hybridKey);
    ({ cipherText: ephemeral, sharedSecret: shared } = xwing.encapsulate(buyer));
  } else {
    const ephemeralSecret = randomBytes(32);
    buyer = hexToBytes(b.encKey);
    ephemeral = x25519.getPublicKey(ephemeralSecret);
    shared = x25519.getSharedSecret(ephemeralSecret, buyer);
  }
  const nonce = randomBytes(24);
  // Fixed-size padding hides the length of the phone number or address.
  const raw = utf8ToBytes(plaintext);
  if (raw.length > 510) throw new Error("El texto es demasiado largo");
  const padded = new Uint8Array(512);
  new DataView(padded.buffer).setUint16(0, raw.length);
  padded.set(raw, 2);
  const body = {
    v: v as 1 | 2,
    ephemeralKey: bytesToHex(ephemeral),
    nonce: bytesToHex(nonce),
    ciphertext: bytesToHex(xchacha20poly1305(messageKey(shared, ephemeral, buyer, ctx), nonce, ctx).encrypt(padded)),
  };
  return { ...body, signature: bytesToHex(ed25519.sign(signedBytes(ctx, body), derive(sellerMaster, "auth"))) };
}

export function openContact(buyerMaster: string, sellerAuthKey: string, context: RevealContext, e: Envelope): string {
  if (e.v !== 1 && e.v !== 2) throw new Error("Este contacto se cifró con una versión más nueva de koy. Actualiza la app");
  const ctx = contextBytes(e.v, context);
  const fail = () => new Error("No se pudo comprobar que el mensaje sea del vendedor");
  if (accountId(sellerAuthKey) !== context.sellerId) throw fail();
  if (!ed25519.verify(hexToBytes(e.signature), signedBytes(ctx, e), hexToBytes(sellerAuthKey), { zip215: false })) throw fail();
  const ephemeral = hexToBytes(e.ephemeralKey);
  let shared: Uint8Array, buyer: Uint8Array;
  if (e.v === 2) {
    const k = xwing.keygen(derive(buyerMaster, "contact-hybrid"));
    buyer = k.publicKey;
    shared = xwing.decapsulate(ephemeral, k.secretKey);
  } else {
    const secret = derive(buyerMaster, "contact");
    buyer = x25519.getPublicKey(secret);
    shared = x25519.getSharedSecret(secret, ephemeral);
  }
  const decrypt = (key: Uint8Array) => xchacha20poly1305(messageKey(shared, ephemeral, key, ctx), hexToBytes(e.nonce), ctx).decrypt(hexToBytes(e.ciphertext));
  let padded: Uint8Array;
  try { padded = decrypt(buyer); }
  catch (err) {
    if (e.v === 2) throw err;
    // v1 was sealed to the published key, which carries the mark since the hybrid key exists.
    buyer[31]! |= MARK;
    padded = decrypt(buyer);
  }
  const length = new DataView(padded.buffer, padded.byteOffset).getUint16(0);
  return new TextDecoder().decode(padded.subarray(2, 2 + length));
}
