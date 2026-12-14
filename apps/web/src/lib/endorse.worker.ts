import { proveEndorsement } from "@koy/crypto/membership";

export interface Ask { secret: string; members: string[]; scope: Uint8Array }
self.onmessage = async ({ data }: MessageEvent<Ask>) => {
  try { self.postMessage({ ok: await proveEndorsement(data.secret, data.members, data.scope) }); }
  catch (e) { self.postMessage({ error: String(e) }); }
};
