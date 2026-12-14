import { keccak_256 } from "@noble/hashes/sha3.js";
import { bytesToHex, utf8ToBytes } from "@noble/hashes/utils.js";

/** Read by the visitor's browser straight from a public Base Sepolia node, not from the KOY API. */
export const REGISTRY = "0x7711E2eF67f47291a0A98e8Db9b35C74a3F758d7";
export const EXPLORER = "https://base-sepolia.blockscout.com";
const RPC = "https://sepolia.base.org";
/** Same order as KoyAttestationsPQ.Kind. */
const KINDS = ["CONTACT_REVEALED", "REFUND_CONFIRMED", "UNRESOLVED_REQUEST", "GOODS_COMPLETED", "SERVICE_COMPLETED", "REVIEW_RECEIVED"];

/**
 * The account's code in the contract, computed here: the account id is a hash of its key and this is
 * a hash of the account id, so nobody can pass another seller's record off as theirs.
 */
export const subjectOf = (accountId: string) => `0x${bytesToHex(keccak_256(utf8ToBytes(`koy:subject:${accountId}`)))}`;

/** KoyAttestationsPQ.countsOf(subject): the profile's facts, by kind. */
export async function onchainCounts(subject: string): Promise<Record<string, number>> {
  const r = await fetch(RPC, {
    method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "eth_call", params: [{ to: REGISTRY, data: `0x9a3c9c21${subject.slice(2)}` }, "latest"] }),
  });
  const { result } = await r.json() as { result?: string };
  if (!/^0x[0-9a-f]{384}$/.test(result ?? "")) throw new Error("No se pudo leer la blockchain. Intenta de nuevo");
  return Object.fromEntries(KINDS.map((k, i) => [k, Number(`0x${result!.slice(2 + 64 * i, 66 + 64 * i)}`)]));
}
