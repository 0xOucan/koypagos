/**
 * Client-side keys and contact encryption. Primitives come from the audited
 * @noble packages; this file only composes them.
 */
import { xchacha20poly1305 } from "@noble/ciphers/chacha.js";
import { ed25519, x25519 } from "@noble/curves/ed25519.js";
import { hkdf } from "@noble/hashes/hkdf.js";
import { sha256 } from "@noble/hashes/sha2.js";
import { bytesToHex, concatBytes, hexToBytes, randomBytes, utf8ToBytes } from "@noble/hashes/utils.js";

export { bytesToHex, hexToBytes };

export interface Account {
  id: string;
  authKey: string;
  encKey: string;
  encKeySignature: string;
  sign(message: string): string;
}
export interface Envelope {
  v: 1;
  ephemeralKey: string;
  nonce: string;
  ciphertext: string;
  signature: string;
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

export function openAccount(master: string): Account {
  if (!/^[0-9a-f]{64}$/.test(master)) throw new Error("La clave de respaldo no es válida");
  const authSecret = derive(master, "auth");
  const authKey = bytesToHex(ed25519.getPublicKey(authSecret));
  const encKey = bytesToHex(x25519.getPublicKey(derive(master, "contact")));
  return {
    id: accountId(authKey),
    authKey,
    encKey,
    encKeySignature: bytesToHex(ed25519.sign(encKeyMessage(encKey), authSecret)),
    sign: (message) => bytesToHex(ed25519.sign(utf8ToBytes(message), authSecret)),
  };
}

// Length-free concatenation is safe: ids and scopes never contain "|".
const contextBytes = (c: RevealContext) =>
  utf8ToBytes(["koy/reveal/v1", c.requestId, c.listingId, c.scope, c.buyerId, c.sellerId].join("|"));

function messageKey(shared: Uint8Array, ephemeral: Uint8Array, buyer: Uint8Array, context: Uint8Array) {
  return hkdf(sha256, shared, concatBytes(ephemeral, buyer), context, 32);
}
const signedBytes = (context: Uint8Array, e: Omit<Envelope, "signature">) =>
  concatBytes(context, utf8ToBytes(`|${e.ephemeralKey}|${e.nonce}|${e.ciphertext}`));

/** Checks that the buyer key really belongs to the buyer id, so the server cannot swap it alone. */
export function verifyKey(id: string, authKey: string, encKey: string, signature: string): boolean {
  try {
    return accountId(authKey) === id && ed25519.verify(hexToBytes(signature), encKeyMessage(encKey), hexToBytes(authKey), { zip215: false });
  } catch {
    return false;
  }
}

export function sealContact(sellerMaster: string, buyerEncKey: string, context: RevealContext, plaintext: string): Envelope {
  const ctx = contextBytes(context);
  const ephemeralSecret = randomBytes(32);
  const ephemeral = x25519.getPublicKey(ephemeralSecret);
  const buyer = hexToBytes(buyerEncKey);
  const key = messageKey(x25519.getSharedSecret(ephemeralSecret, buyer), ephemeral, buyer, ctx);
  const nonce = randomBytes(24);
  // Fixed-size padding hides the length of the phone number or address.
  const raw = utf8ToBytes(plaintext);
  if (raw.length > 510) throw new Error("El texto es demasiado largo");
  const padded = new Uint8Array(512);
  new DataView(padded.buffer).setUint16(0, raw.length);
  padded.set(raw, 2);
  const body = {
    v: 1 as const,
    ephemeralKey: bytesToHex(ephemeral),
    nonce: bytesToHex(nonce),
    ciphertext: bytesToHex(xchacha20poly1305(key, nonce, ctx).encrypt(padded)),
  };
  return { ...body, signature: bytesToHex(ed25519.sign(signedBytes(ctx, body), derive(sellerMaster, "auth"))) };
}

export function openContact(buyerMaster: string, sellerAuthKey: string, context: RevealContext, e: Envelope): string {
  const ctx = contextBytes(context);
  const fail = () => new Error("No se pudo comprobar que el mensaje sea del vendedor");
  if (accountId(sellerAuthKey) !== context.sellerId) throw fail();
  if (!ed25519.verify(hexToBytes(e.signature), signedBytes(ctx, e), hexToBytes(sellerAuthKey), { zip215: false })) throw fail();
  const secret = derive(buyerMaster, "contact");
  const ephemeral = hexToBytes(e.ephemeralKey);
  const key = messageKey(x25519.getSharedSecret(secret, ephemeral), ephemeral, x25519.getPublicKey(secret), ctx);
  const padded = xchacha20poly1305(key, hexToBytes(e.nonce), ctx).decrypt(hexToBytes(e.ciphertext));
  const length = new DataView(padded.buffer, padded.byteOffset).getUint16(0);
  return new TextDecoder().decode(padded.subarray(2, 2 + length));
}
