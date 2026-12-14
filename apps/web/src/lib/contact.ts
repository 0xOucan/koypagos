import { openContact, sealContact, verifyKey, type Envelope, type RevealContext } from "@koy/crypto";
import type { Reveal } from "@koy/sdk";
import { master } from "./account";

const context = (r: Reveal): RevealContext => ({ requestId: r.id, listingId: r.listingId, scope: r.scope, buyerId: r.buyerId, sellerId: r.sellerId });

export async function seal(r: Reveal, text: string): Promise<Envelope> {
  if (!verifyKey(r.buyerId, r.buyerAuthKey, r.buyerEncKey, r.buyerEncKeySig)) throw new Error("La llave del comprador no es auténtica. No compartas tus datos");
  return sealContact(await master(), r.buyerEncKey, context(r), text);
}
export const open = async (r: Reveal): Promise<string> => openContact(await master(), r.sellerAuthKey, context(r), r.envelope as Envelope);
