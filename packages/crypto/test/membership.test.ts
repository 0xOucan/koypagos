import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { memberCommitment, proveEndorsement, scopeOf } from "../src/membership.ts";

const wasm = readFileSync(new URL("../wasm/koy_members_stark_bg.wasm", import.meta.url));
const masters = [1, 2, 3].map((n) => n.toString(16).padStart(64, "0"));
const at = "0x891bd3a9EC300Ff103cCAc8Eb8D7D61f608ad854";

describe("anonymous endorsements", () => {
  it("gives a member one nullifier per place, and different proofs", async () => {
    const members = await Promise.all(masters.map((m) => memberCommitment(m, wasm)));
    expect(new Set(members).size).toBe(3);
    const park = scopeOf(84532, at, "parque-hundido");
    const [a, b] = [await proveEndorsement(masters[1]!, members, park), await proveEndorsement(masters[1]!, members, park)];
    expect([b.root, b.nullifier]).toEqual([a.root, a.nullifier]);
    expect(Buffer.from(a.proof).equals(Buffer.from(b.proof))).toBe(false);
    // One transaction must stay under the 128 KB that nodes accept.
    expect(a.proof.length).toBeLessThan(127 * 1024);
    expect((await proveEndorsement(masters[0]!, members, park)).nullifier).not.toBe(a.nullifier);
    expect((await proveEndorsement(masters[1]!, members, scopeOf(84532, at, "otro"))).nullifier).not.toBe(a.nullifier);
    await expect(proveEndorsement("f".repeat(64), members, park)).rejects.toThrow("not a member");
  }, 120_000);
  it("binds the scope to chain, contract and place", () => {
    const s = (c: number, a: string, p: string) => Buffer.from(scopeOf(c, a, p)).toString("hex");
    expect(new Set([s(84532, at, "a"), s(1, at, "a"), s(84532, at.replace("0x8", "0x9"), "a"), s(84532, at, "b")]).size).toBe(4);
  });
});
