/** Anonymous membership with Semaphore v4. Loaded on demand: the prover is heavy. */
import { Group, Identity, generateProof, verifyProof, type SemaphoreProof } from "@semaphore-protocol/core";
import { bytesToHex, derive } from "./index.ts";

/** Fixed depth: proofs look alike whatever the group size. Up to 65,536 members. */
export const DEPTH = 16;
export interface Artifacts { wasm: string; zkey: string }

export const memberIdentity = (master: string) => new Identity(bytesToHex(derive(master, "semaphore")));
export const memberCommitment = (master: string): string => memberIdentity(master).commitment.toString();

/** `members` in onchain insertion order, `scope` from KoyMembers.scopeOf(topic). */
export function proveEndorsement(master: string, members: string[], scope: string, artifacts?: Artifacts): Promise<SemaphoreProof> {
  return generateProof(memberIdentity(master), new Group(members), 1, scope, DEPTH, artifacts);
}
export { verifyProof };
