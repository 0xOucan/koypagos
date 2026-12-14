import { KoyClient } from "@koy/sdk";
import type { EndorsementProof } from "@koy/crypto/membership";
import { api, master, serverUrl, withAccount } from "./account";
import type { Ask } from "./endorse.worker";

/** In a worker, so the screen stays alive. The prover ships with the app: no third party sees a request. */
function prove(ask: Ask): Promise<EndorsementProof> {
  const worker = new Worker(new URL("./endorse.worker.ts", import.meta.url), { type: "module" });
  return new Promise<EndorsementProof>((ok, no) => {
    const fail = () => no(new Error("Este aparato no pudo crear la prueba. Intenta de nuevo"));
    worker.onmessage = ({ data }: MessageEvent<{ ok?: EndorsementProof }>) => (data.ok ? ok(data.ok) : fail());
    worker.onerror = fail;
    worker.postMessage(ask);
  }).finally(() => worker.terminate());
}
const base64 = (b: Uint8Array) => { let s = ""; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };

/** Returns "joined" the first time: the membership must be confirmed onchain before proving. */
export async function endorse(pointId: string): Promise<"joined" | "sent"> {
  const { memberCommitment, scopeOf } = await import("@koy/crypto/membership");
  const secret = await master();
  const mine = await memberCommitment(secret);
  const group = await api().meet.group();
  if (!group.members.includes(mine)) {
    await withAccount((c) => c.meet.join(mine));
    return "joined";
  }
  const p = await prove({ secret, members: group.members, scope: scopeOf(group.chainId, group.contract, pointId) });
  // Sent without a session token: the server cannot tie it to this account.
  await new KoyClient({ baseUrl: serverUrl() }).meet.endorse(pointId, { root: p.root, nullifier: p.nullifier, proof: base64(p.proof) });
  return "sent";
}
