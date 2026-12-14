import { keccak_256 } from "@noble/hashes/sha3.js";
import { bytesToHex, hexToBytes, utf8ToBytes } from "@noble/hashes/utils.js";
import { KoyClient } from "@koy/sdk";
import { api, master, serverUrl, withAccount } from "./account";

const pad = (hex: string) => hex.padStart(64, "0");
/** Same value as KoyMembers.scopeOf(keccak256("meet:<id>")). */
export function scopeFor(chainId: number, contract: string, pointId: string): string {
  const topic = bytesToHex(keccak_256(utf8ToBytes(`meet:${pointId}`)));
  return BigInt(`0x${bytesToHex(keccak_256(hexToBytes(pad(chainId.toString(16)) + pad(contract.slice(2).toLowerCase()) + topic)))}`).toString();
}

/** Returns "joined" the first time: the membership must be confirmed onchain before proving. */
export async function endorse(pointId: string): Promise<"joined" | "sent"> {
  const { memberCommitment, proveEndorsement } = await import("@koy/crypto/membership");
  const secret = await master();
  const mine = memberCommitment(secret);
  const group = await api().meet.group();
  if (!group.members.includes(mine)) {
    await withAccount((c) => c.meet.join(mine));
    return "joined";
  }
  // Prover files are served by this app, so no third party sees the request.
  const p = await proveEndorsement(secret, group.members, scopeFor(group.chainId, group.contract, pointId), { wasm: "/semaphore/semaphore-16.wasm", zkey: "/semaphore/semaphore-16.zkey" });
  // Sent without a session token: the server cannot tie it to this account.
  await new KoyClient({ baseUrl: serverUrl() }).meet.endorse(pointId, {
    merkleTreeDepth: p.merkleTreeDepth, merkleTreeRoot: String(p.merkleTreeRoot), nullifier: String(p.nullifier), scope: String(p.scope), points: p.points.map(String),
  });
  return "sent";
}
