/**
 * Anonymous endorsements: a hash-based proof (STARK) that a member endorses a place once, without
 * saying who. Built from crates/koy-members-stark. Loaded on demand and meant for a worker:
 * proving keeps a core busy for seconds.
 */
import { hkdf } from "@noble/hashes/hkdf.js";
import { sha256 } from "@noble/hashes/sha2.js";
import { keccak_256 } from "@noble/hashes/sha3.js";
import { bytesToHex, hexToBytes, utf8ToBytes } from "@noble/hashes/utils.js";
import init, { commitment, endorse, type InitInput } from "../wasm/koy_members_stark.js";

const FIELD = 2013265921;
/** Apart from every other key of the account: nothing that leaves here links back to it. */
const seed = (master: string) => hkdf(sha256, hexToBytes(master), utf8ToBytes("koy/v1"), utf8ToBytes("member-stark"), 64);
const word = (decimal: string) => hexToBytes(BigInt(decimal).toString(16).padStart(64, "0"));
const decimal = (w: Uint8Array) => BigInt(`0x${bytesToHex(w)}`).toString();

let ready: Promise<unknown> | undefined;
const load = (wasm?: InitInput) => (ready ??= init(wasm && { module_or_path: wasm }));

/** KoyMembersPQ.scopeOf(keccak256("meet:<id>")): bound to chain, contract and place. */
export function scopeOf(chainId: number, contract: string, pointId: string): Uint8Array {
  const pad = (hex: string) => hex.padStart(64, "0");
  const topic = bytesToHex(keccak_256(utf8ToBytes(`meet:${pointId}`)));
  const lanes = new DataView(keccak_256(hexToBytes(pad(chainId.toString(16)) + pad(contract.slice(2).toLowerCase()) + topic)).slice().buffer);
  for (let i = 0; i < 32; i += 4) lanes.setUint32(i, lanes.getUint32(i) % FIELD);
  return new Uint8Array(lanes.buffer);
}

export async function memberCommitment(master: string, wasm?: InitInput): Promise<string> {
  await load(wasm);
  return decimal(commitment(seed(master)));
}

export interface EndorsementProof { root: string; nullifier: string; proof: Uint8Array }
/** `members` in onchain order. Throws if this account is not one of them. */
export async function proveEndorsement(master: string, members: string[], scope: Uint8Array, wasm?: InitInput): Promise<EndorsementProof> {
  await load(wasm);
  const all = new Uint8Array(32 * members.length);
  members.forEach((m, i) => all.set(word(m), 32 * i));
  const e = endorse(seed(master), all, scope);
  try { return { root: decimal(e.root), nullifier: decimal(e.nullifier), proof: e.proof }; } finally { e.free(); }
}
