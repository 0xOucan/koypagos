// Regenerates contracts/test/fixtures/endorsement.json with a real Groth16 proof.
import { writeFileSync } from "node:fs";
import { encodeAbiParameters, keccak256, stringToHex } from "viem";
import { memberCommitment, proveEndorsement } from "../src/membership.ts";

const contract = "0x00000000000000000000000000000000004B6f79";
const topic = keccak256(stringToHex("meet:parque-hundido"));
const scope = BigInt(keccak256(encodeAbiParameters([{ type: "uint256" }, { type: "address" }, { type: "bytes32" }], [84532n, contract, topic])));
// Throwaway test secrets.
const masters = [1, 2, 3].map((n) => n.toString(16).padStart(64, "0"));
const members = masters.map(memberCommitment);
const p = await proveEndorsement(masters[1]!, members, scope.toString());
const s = (x: unknown) => String(x);
writeFileSync(new URL("../../../contracts/test/fixtures/endorsement.json", import.meta.url), JSON.stringify({
  contract, topic, members, depth: s(p.merkleTreeDepth), root: s(p.merkleTreeRoot), nullifier: s(p.nullifier), message: s(p.message), scope: s(p.scope), points: p.points.map(s),
}, null, 2) + "\n");
process.exit(0);
