import { openContact, sealContact, type Envelope, type RevealContext } from "@koy/crypto";
import type { Reveal } from "@koy/sdk";
import { master } from "./account";

const context = (r: Reveal): RevealContext => ({ requestId: r.id, listingId: r.listingId, scope: r.scope, buyerId: r.buyerId, sellerId: r.sellerId });

export async function seal(r: Reveal, text: string): Promise<Envelope> {
  const buyer = { id: r.buyerId, authKey: r.buyerAuthKey, encKey: r.buyerEncKey, encKeySignature: r.buyerEncKeySig, hybridKey: r.buyerHybridKey, hybridKeySignature: r.buyerHybridKeySig };
  return sealContact(await master(), buyer, context(r), text);
}
export const open = async (r: Reveal): Promise<string> => openContact(await master(), r.sellerAuthKey, context(r), r.envelope as Envelope);
