/** Read by the visitor's browser straight from a public Base Sepolia node, not from the KOY API. */
export const REGISTRY = "0x9Cc3c1BAAC1D993FF5F2115A69a5E2491E68f206";
export const EXPLORER = "https://base-sepolia.blockscout.com";
const RPC = "https://sepolia.base.org";
/** Same order as KoyAttestations.Kind. */
const KINDS = ["CONTACT_REVEALED", "REFUND_CONFIRMED", "UNRESOLVED_REQUEST", "GOODS_COMPLETED", "SERVICE_COMPLETED", "REVIEW_RECEIVED"];

/** KoyAttestations.countsOf(subject): the profile's facts, by kind. */
export async function onchainCounts(subject: string): Promise<Record<string, number>> {
  const r = await fetch(RPC, {
    method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "eth_call", params: [{ to: REGISTRY, data: `0x9a3c9c21${subject.replace(/^0x/, "")}` }, "latest"] }),
  });
  const { result } = await r.json() as { result?: string };
  if (!/^0x[0-9a-f]{384}$/.test(result ?? "")) throw new Error("No se pudo leer la blockchain. Intenta de nuevo");
  return Object.fromEntries(KINDS.map((k, i) => [k, Number(`0x${result!.slice(2 + 64 * i, 66 + 64 * i)}`)]));
}
