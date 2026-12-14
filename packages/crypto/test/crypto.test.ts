import { describe, expect, it } from "vitest";
import { newMasterSecret, openAccount, openContact, sealContact, verifyKey, type RevealContext } from "../src/index.ts";

const [sellerM, buyerM, otherM] = [newMasterSecret(), newMasterSecret(), newMasterSecret()];
const [seller, buyer, other] = [openAccount(sellerM), openAccount(buyerM), openAccount(otherM)];
const ctx: RevealContext = { requestId: "rev_1", listingId: "lst_1", scope: "PHONE", buyerId: buyer.id, sellerId: seller.id };
const seal = () => sealContact(sellerM, buyer.encKey, ctx, "55 1234 5678 ñ");

describe("contact encryption", () => {
  it("only the buyer can read it", () => {
    const e = seal();
    expect(openContact(buyerM, seller.authKey, ctx, e)).toBe("55 1234 5678 ñ");
    expect(() => openContact(otherM, seller.authKey, ctx, e)).toThrow();
  });
  it("is bound to its request, listing, scope and parties", () => {
    const e = seal();
    for (const k of Object.keys(ctx) as (keyof RevealContext)[]) expect(() => openContact(buyerM, seller.authKey, { ...ctx, [k]: "x" }, e), k).toThrow();
  });
  it("rejects tampering and forged senders", () => {
    const e = seal();
    expect(() => openContact(buyerM, seller.authKey, ctx, { ...e, ciphertext: "00" + e.ciphertext.slice(2) })).toThrow();
    const forged = sealContact(otherM, buyer.encKey, ctx, "otro");
    expect(() => openContact(buyerM, seller.authKey, ctx, forged)).toThrow();
    expect(() => openContact(buyerM, other.authKey, ctx, forged)).toThrow();
  });
  it("hides length and never repeats", () => {
    const [a, b] = [seal(), sealContact(sellerM, buyer.encKey, ctx, "Av. Siempre Viva 742, local 3")];
    expect(a.ciphertext.length).toBe(b.ciphertext.length);
    expect(seal().ciphertext).not.toBe(a.ciphertext);
  });
});

describe("accounts", () => {
  it("restores the same account from the backup secret", () => expect(openAccount(sellerM).id).toBe(seller.id));
  it("detects a swapped encryption key", () => {
    expect(verifyKey(buyer.id, buyer.authKey, buyer.encKey, buyer.encKeySignature)).toBe(true);
    expect(verifyKey(buyer.id, buyer.authKey, other.encKey, buyer.encKeySignature)).toBe(false);
    expect(verifyKey(buyer.id, other.authKey, other.encKey, other.encKeySignature)).toBe(false);
  });
  it("rejects a malformed backup", () => expect(() => openAccount("hola")).toThrow());
});
