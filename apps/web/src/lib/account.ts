import { newMasterSecret, openAccount, type Account } from "@koy/crypto";
import { KoyApiError, KoyClient, type PublicConfig } from "@koy/sdk";
import { native, pos } from "./pos";

const DEFAULT_API = import.meta.env.VITE_API_URL || (native ? "http://localhost:8080/v1" : `${location.origin}/v1`);
let baseUrl = DEFAULT_API;
const KEYS = "2";
let token: string | undefined;
let client = make();

function make() { return new KoyClient({ baseUrl, apiKey: () => token }); }
/** Calls that work without an account. */
export const api = () => client;
export const serverUrl = () => baseUrl;

export async function loadServer() {
  baseUrl = (await pos.setting("server")) ?? DEFAULT_API;
  // Signing in publishes the encryption keys, so a session from before the hybrid key starts over.
  token = (await pos.setting("keys")) === KEYS ? (await pos.setting("token")) ?? undefined : undefined;
  client = make();
}
export async function setServer(url: string) {
  const u = new URL(url);
  if (u.protocol !== "https:" && u.hostname !== "localhost") throw new Error("El servidor debe usar https");
  await pos.setSetting("server", u.href.replace(/\/+$/, ""));
  await pos.setSetting("token", "");
  await loadServer();
}

let secret: string | null = null;
/** The account is created on first use: selling in cash never needs one. */
export async function master(): Promise<string> {
  if (secret) return secret;
  secret = await pos.readSecret();
  if (!secret) {
    const fresh = newMasterSecret();
    // Asks the browser not to clear this site's data on its own.
    void navigator.storage?.persist?.();
    await pos.writeSecret(fresh);
    secret = fresh;
  }
  return secret;
}
export const hasAccount = async () => (secret ?? (await pos.readSecret())) != null;
export const account = async (): Promise<Account> => openAccount(await master());
export async function restore(backup: string) {
  const value = backup.trim().toLowerCase();
  openAccount(value);
  await pos.writeSecret(value);
  secret = value;
  token = undefined;
  await pos.setSetting("token", "");
}

let signingIn: Promise<void> | null = null;
async function signIn() {
  const a = await account();
  const c = await client.identity.challenge(a.authKey);
  // Never sign text we do not recognize.
  if (c.message !== `KOY inicio de sesion v1\n${c.challenge}`) throw new Error("El servidor pidió firmar un mensaje desconocido");
  const s = await client.identity.verify({ challenge: c.challenge, signature: a.sign(c.message), encKey: a.encKey, encKeySignature: a.encKeySignature, hybridKey: a.hybridKey, hybridKeySignature: a.hybridKeySignature });
  token = s.token;
  await pos.setSetting("token", s.token);
  await pos.setSetting("keys", KEYS);
}
/** Runs a call with a session, signing in once if it is missing or expired. */
export async function withAccount<T>(call: (c: KoyClient) => Promise<T>): Promise<T> {
  const login = () => (signingIn ??= signIn().finally(() => { signingIn = null; }));
  if (!token) await login();
  try {
    return await call(client);
  } catch (e) {
    if (!(e instanceof KoyApiError) || e.status !== 401) throw e;
    await login();
    return call(client);
  }
}

let cached: PublicConfig | null = null;
export async function serverConfig(): Promise<PublicConfig> {
  return (cached = await client.config());
}
export const lastConfig = () => cached;
