import { ml_kem768_x25519 as xwing } from "@noble/post-quantum/hybrid.js";
import { ml_kem768 } from "@noble/post-quantum/ml-kem.js";
import { bytesToHex as hex, concatBytes, hexToBytes as bytes } from "@noble/hashes/utils.js";
import { describe, expect, it } from "vitest";
import { newMasterSecret, openAccount, openContact, sealContact, verifyKeys, type Account, type BuyerKeys, type Envelope, type RevealContext } from "../src/index.ts";
import vectors from "./vectors.json" with { type: "json" };

const keys = (a: Account): BuyerKeys => ({ id: a.id, authKey: a.authKey, encKey: a.encKey, encKeySignature: a.encKeySignature, hybridKey: a.hybridKey, hybridKeySignature: a.hybridKeySignature });
const [sellerM, buyerM, otherM] = [newMasterSecret(), newMasterSecret(), newMasterSecret()];
const [seller, buyer, other] = [openAccount(sellerM), openAccount(buyerM), openAccount(otherM)];
const ctx: RevealContext = { requestId: "rev_1", listingId: "lst_1", scope: "PHONE", buyerId: buyer.id, sellerId: seller.id };
const seal = (text = "55 1234 5678 ñ") => sealContact(sellerM, keys(buyer), ctx, text);
/** Flips one bit of byte `i`. */
const flip = (h: string, i: number) => { const b = bytes(h); b[i]! ^= 1; return hex(b); };

describe("contact encryption", () => {
  it("uses the hybrid format and only the buyer can read it", () => {
    const e = seal();
    expect(e.v).toBe(2);
    expect(e.ephemeralKey).toHaveLength(1120 * 2);
    expect(openContact(buyerM, seller.authKey, ctx, e)).toBe("55 1234 5678 ñ");
    expect(() => openContact(otherM, seller.authKey, ctx, e)).toThrow();
  });
  it("is bound to its request, listing, scope and parties", () => {
    const e = seal();
    for (const k of Object.keys(ctx) as (keyof RevealContext)[]) expect(() => openContact(buyerM, seller.authKey, { ...ctx, [k]: "x" }, e), k).toThrow();
  });
  it("rejects tampering with any part, and forged senders", () => {
    const e = seal();
    const changed: Partial<Envelope>[] = [
      { ephemeralKey: flip(e.ephemeralKey, 0) }, { ephemeralKey: flip(e.ephemeralKey, 1119) },
      { ciphertext: flip(e.ciphertext, 0) }, { nonce: flip(e.nonce, 0) }, { signature: flip(e.signature, 0) }, { v: 1 },
    ];
    for (const c of changed) expect(() => openContact(buyerM, seller.authKey, ctx, { ...e, ...c }), Object.keys(c)[0]).toThrow();
    const forged = sealContact(otherM, keys(buyer), ctx, "otro");
    expect(() => openContact(buyerM, seller.authKey, ctx, forged)).toThrow();
    expect(() => openContact(buyerM, other.authKey, ctx, forged)).toThrow();
  });
  it("hides length and never repeats", () => {
    const [a, b] = [seal(), seal("Av. Siempre Viva 742, local 3")];
    expect(a.ciphertext.length).toBe(b.ciphertext.length);
    expect(seal().ciphertext).not.toBe(a.ciphertext);
  });
  it("refuses a format it does not know", () => expect(() => openContact(buyerM, seller.authKey, ctx, { ...seal(), v: 3 as 2 })).toThrow(/Actualiza/));
});

// The envelope signature already rejects changes; this checks the key exchange below it.
describe("both halves count", () => {
  const { secretKey, publicKey } = xwing.keygen(bytes("07".repeat(32)));
  const { cipherText, sharedSecret } = xwing.encapsulate(publicKey);
  const opened = (c: Uint8Array) => { try { return hex(xwing.decapsulate(c, secretKey)); } catch { return "error"; } };
  it("opens with both intact", () => expect(opened(cipherText)).toBe(hex(sharedSecret)));
  it.each([["ML-KEM-768", 0], ["ML-KEM-768", 1087], ["X25519", 1088], ["X25519", 1118]])("a changed %s part (byte %i) gives another key", (_, i) => {
    expect(opened(bytes(flip(hex(cipherText), i)))).not.toBe(hex(sharedSecret));
  });
  it.each([["ML-KEM-768", 0, 1088], ["X25519", 1088, 1120]])("replacing the %s part with one of another message gives another key", (_, from, to) => {
    const mixed = cipherText.slice();
    mixed.set(xwing.encapsulate(publicKey).cipherText.subarray(from, to), from);
    expect(opened(mixed)).not.toBe(hex(sharedSecret));
  });
});

describe("apps older than the hybrid key", () => {
  const old = vectors.koyV1;
  const [s, b] = [openAccount("11".repeat(32)), openAccount("22".repeat(32))];
  const c = { ...ctx, buyerId: b.id, sellerId: s.id };
  // Both envelopes were made with the 0.1.0 code.
  it("their messages still open, sealed to the old or the new public key", () => {
    expect(openContact("22".repeat(32), s.authKey, c, old.plain as Envelope)).toBe("55 0000 0001");
    expect(openContact("22".repeat(32), s.authKey, c, old.marked as Envelope)).toBe("55 0000 0002");
  });
  it("the key they know is the same point with the ignored bit set", () => {
    expect(b.encKey).not.toBe(old.encKey);
    const k = bytes(b.encKey); k[31]! &= 0x7f;
    expect(hex(k)).toBe(old.encKey);
  });
  it("a buyer with only the old key gets v1", () => {
    const legacy = legacyKeys("22".repeat(32), old.encKey);
    const e = sealContact("11".repeat(32), legacy, c, "55 0000 0003");
    expect(e.v).toBe(1);
    expect(openContact("22".repeat(32), s.authKey, c, e)).toBe("55 0000 0003");
  });
});

describe("accounts", () => {
  it("restores the same keys from the backup secret", () => expect(keys(openAccount(sellerM))).toEqual(keys(seller)));
  it("accepts its own keys", () => expect(verifyKeys(keys(buyer))).toBe(true));
  it("detects a swapped key", () => {
    const b = keys(buyer), o = keys(other);
    for (const bad of [{ encKey: o.encKey }, { hybridKey: o.hybridKey }, { hybridKey: o.hybridKey, hybridKeySignature: o.hybridKeySignature }, { encKey: o.encKey, encKeySignature: o.encKeySignature }, { ...o, id: b.id }]) {
      expect(verifyKeys({ ...b, ...bad })).toBe(false);
      expect(() => sealContact(sellerM, { ...b, ...bad }, ctx, "x")).toThrow();
    }
    expect(() => sealContact(sellerM, o, ctx, "x")).toThrow();
  });
  it("refuses a downgrade: the server cannot hide the hybrid key nor clear the mark", () => {
    const hidden = { ...keys(buyer), hybridKey: null, hybridKeySignature: null };
    expect(() => sealContact(sellerM, hidden, ctx, "x")).toThrow();
    const k = bytes(buyer.encKey); k[31]! &= 0x7f;
    expect(() => sealContact(sellerM, { ...hidden, encKey: hex(k) }, ctx, "x")).toThrow();
  });
  it("rejects a malformed backup", () => expect(() => openAccount("hola")).toThrow());
});

describe("published vectors", () => {
  it("X-Wing (IETF draft)", () => {
    for (const v of vectors.xwing) {
      const k = xwing.keygen(bytes(v.seed));
      expect(hex(k.publicKey)).toBe(v.pk);
      const e = xwing.encapsulate(bytes(v.pk), bytes(v.eseed));
      expect([hex(e.cipherText), hex(e.sharedSecret)]).toEqual([v.ct, v.ss]);
      expect(hex(xwing.decapsulate(bytes(v.ct), k.secretKey))).toBe(v.ss);
    }
  });
  it("ML-KEM-768 (NIST ACVP)", () => {
    for (const v of vectors.keyGen) {
      const k = ml_kem768.keygen(concatBytes(bytes(v.d), bytes(v.z)));
      expect([hex(k.publicKey), hex(k.secretKey)]).toEqual([v.ek, v.dk]);
    }
    for (const v of vectors.encaps) {
      const e = ml_kem768.encapsulate(bytes(v.ek), bytes(v.m));
      expect([hex(e.cipherText), hex(e.sharedSecret)]).toEqual([v.c, v.k]);
    }
    for (const v of vectors.decaps) expect(hex(ml_kem768.decapsulate(bytes(v.c), bytes(v.dk))), v.reason).toBe(v.k);
  });
});

/** What an account of the 0.1.0 app published. */
function legacyKeys(master: string, encKey: string): BuyerKeys {
  const a = openAccount(master);
  return { id: a.id, authKey: a.authKey, encKey, encKeySignature: a.sign(`KOY llave de cifrado v1\n${encKey}`) };
}
