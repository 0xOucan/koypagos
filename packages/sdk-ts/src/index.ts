import type { components, paths } from "./schema";

type S = components["schemas"];
export type Payment = S["Payment"];
export type PaymentEvent = S["PaymentEvent"];
export type NewPayment = S["NewPayment"];
export type Checkout = S["Checkout"];
export type Merchant = S["Merchant"];
export type NewMerchant = S["NewMerchant"];
export type Listing = S["Listing"];
export type NewListing = S["NewListing"];
export type Offer = S["Offer"];
export type NewOffer = S["NewOffer"];
export type Reveal = S["Reveal"];
export type RevealEnvelope = S["Envelope"];
export type RevealStarted = S["RevealStarted"];
export type Reputation = S["Reputation"];
export type IdentityStatus = S["IdentityStatus"];
export type MeetingPoint = S["Point"];
export type PublicConfig = S["PublicConfig"];
export type KeyUsage = S["KeyUsage"];
export type ListingFilter = NonNullable<paths["/listings"]["get"]["parameters"]["query"]>;

export interface KoyOptions {
  /** For example `https://api.example.mx/v1` */
  baseUrl: string;
  /** Developer key (`koysk_`) on a server, or a session token in a first-party app. Never ship a developer key to a browser. */
  apiKey?: string | (() => string | undefined);
  /** Per attempt, in milliseconds. Default 20000. */
  timeoutMs?: number;
  /** Extra attempts for requests that are safe to repeat. Default 2. */
  retries?: number;
  fetch?: typeof globalThis.fetch;
}

/** The API answered with an error. */
export class KoyApiError extends Error {
  override name = "KoyApiError";
  constructor(readonly status: number, readonly code: string, message: string, readonly requestId?: string) {
    super(message);
  }
}
/** No usable answer. With an idempotency key it is safe to call again with the same key. */
export class KoyConnectionError extends Error {
  override name = "KoyConnectionError";
}

interface Call {
  body?: unknown;
  raw?: Blob;
  idempotencyKey?: string;
  signal?: AbortSignal;
}
const enc = encodeURIComponent;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** States that will not change without a new transfer. */
const FINAL = new Set(["PAID", "FAILED", "EXPIRED", "RECONCILIATION_REQUIRED"]);

export class KoyClient {
  readonly #o: Required<Omit<KoyOptions, "apiKey">> & Pick<KoyOptions, "apiKey">;

  constructor(options: KoyOptions) {
    const key = options.apiKey;
    if (typeof key === "string" && key.startsWith("koysk_") && "document" in globalThis) {
      throw new Error("No uses una llave de desarrollador en el navegador. Crea el cobro en tu servidor y pasa solo el checkoutToken.");
    }
    this.#o = {
      apiKey: key,
      baseUrl: options.baseUrl.replace(/\/+$/, ""),
      timeoutMs: options.timeoutMs ?? 20_000,
      retries: options.retries ?? 2,
      fetch: options.fetch ?? ((...a) => globalThis.fetch(...a)),
    };
  }

  async request<T>(method: string, path: string, { body, raw, idempotencyKey, signal }: Call = {}): Promise<T> {
    const { apiKey, baseUrl, timeoutMs, retries, fetch } = this.#o;
    const headers: Record<string, string> = { accept: "application/json" };
    const token = typeof apiKey === "function" ? apiKey() : apiKey;
    if (token) headers.authorization = `Bearer ${token}`;
    if (idempotencyKey) headers["idempotency-key"] = idempotencyKey;
    if (body !== undefined) headers["content-type"] = "application/json";
    // A mutation is repeated only when the server can recognize the repetition.
    const attempts = method === "GET" || idempotencyKey ? retries + 1 : 1;
    let last: unknown;
    for (let i = 0; i < attempts; i++) {
      if (i) await sleep(300 * 2 ** (i - 1) * (0.5 + Math.random()));
      const timeout = AbortSignal.timeout(timeoutMs);
      let res: Response;
      let text: string;
      try {
        res = await fetch(baseUrl + path, {
          method, headers, body: raw ?? (body === undefined ? undefined : JSON.stringify(body)),
          signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
        });
        text = await res.text();
      } catch (e) {
        if (signal?.aborted) throw e;
        last = new KoyConnectionError("No hay respuesta de KOY", { cause: e });
        continue;
      }
      if (res.ok) return (text ? JSON.parse(text) : undefined) as T;
      let err: { code?: string; message?: string; requestId?: string } = {};
      try { err = JSON.parse(text).error ?? {}; } catch { /* not a KOY error body */ }
      last = new KoyApiError(res.status, err.code ?? "unknown", err.message ?? `HTTP ${res.status}`, err.requestId);
      if (res.status !== 429 && res.status < 500) break;
    }
    throw last;
  }

  config = () => this.request<PublicConfig>("GET", "/config");

  payments = {
    /** Reuse `idempotencyKey` (for example your order id) to retry without charging twice. */
    create: (p: NewPayment, o: { idempotencyKey: string }) => this.request<Payment>("POST", "/payments", { body: p, ...o }),
    get: (id: string) => this.request<Payment>("GET", `/payments/${enc(id)}`),
    list: () => this.request<Payment[]>("GET", "/payments"),
    events: (id: string) => this.request<PaymentEvent[]>("GET", `/payments/${enc(id)}/events`),
    /** Polls until the charge leaves PENDING. Deliver goods only when status is PAID and mode is live. */
    wait: async (id: string, o: { intervalMs?: number; signal?: AbortSignal } = {}): Promise<Payment> => {
      for (;;) {
        o.signal?.throwIfAborted();
        const p = await this.payments.get(id);
        if (FINAL.has(p.status)) return p;
        await sleep(o.intervalMs ?? 2500);
      }
    },
  };
  /** Public and browser-safe: the token only opens one charge. */
  checkout = {
    get: (token: string) => this.request<Checkout>("GET", `/checkout/${enc(token)}`),
    /** Demo mode only. */
    simulate: (token: string) => this.request<void>("POST", `/demo/checkout/${enc(token)}/pay`, { body: {} }),
  };
  merchants = {
    create: (m: NewMerchant) => this.request<Merchant>("POST", "/merchants", { body: m }),
    me: () => this.request<Merchant>("GET", "/merchants/me"),
  };
  identity = {
    challenge: (authKey: string) => this.request<S["ChallengeRes"]>("POST", "/auth/challenge", { body: { authKey } }),
    verify: (r: S["VerifyReq"]) => this.request<S["SessionRes"]>("POST", "/auth/verify", { body: r }),
    status: () => this.request<IdentityStatus>("GET", "/identity/status"),
    enroll: (o: { idempotencyKey: string }) => this.request<Payment>("POST", "/identity/enroll", o),
  };
  listings = {
    list: (f: ListingFilter = {}) => {
      const q = new URLSearchParams(Object.entries(f).filter(([, v]) => v != null && v !== "").map(([k, v]) => [k, String(v)]));
      return this.request<Listing[]>("GET", `/listings${q.size ? `?${q}` : ""}`);
    },
    get: (id: string) => this.request<Listing>("GET", `/listings/${enc(id)}`),
    create: (l: NewListing) => this.request<Listing>("POST", "/listings", { body: l }),
    update: (id: string, p: S["PatchListing"]) => this.request<Listing>("PATCH", `/listings/${enc(id)}`, { body: p }),
    uploadPhoto: (id: string, photo: Blob) => this.request<void>("PUT", `/listings/${enc(id)}/photo`, { raw: photo }),
    photoUrl: (id: string) => `${this.#o.baseUrl}/listings/${enc(id)}/photo`,
    report: (id: string, reason: string) => this.request<void>("POST", `/listings/${enc(id)}/report`, { body: { reason } }),
  };
  offers = {
    create: (listingId: string, o: NewOffer) => this.request<Offer>("POST", `/listings/${enc(listingId)}/offers`, { body: o }),
    list: () => this.request<Offer[]>("GET", "/offers"),
    act: (id: string, action: "accept" | "reject" | "withdraw" | "complete") => this.request<Offer>("POST", `/offers/${enc(id)}/action`, { body: { action } }),
  };
  reveal = {
    request: (r: { listingId: string; scope: "PHONE" | "BUSINESS_ADDRESS" }, o: { idempotencyKey: string }) => this.request<RevealStarted>("POST", "/reveal/requests", { body: r, ...o }),
    list: () => this.request<Reveal[]>("GET", "/reveal/requests"),
    get: (id: string) => this.request<Reveal>("GET", `/reveal/requests/${enc(id)}`),
    authorize: (id: string, envelope: RevealEnvelope) => this.request<Reveal>("POST", `/reveal/requests/${enc(id)}/authorize`, { body: { envelope, consent: true } }),
    act: (id: string, action: "resolve" | "dispute" | "report_refund" | "confirm_refund") => this.request<Reveal>("POST", `/reveal/requests/${enc(id)}/action`, { body: { action } }),
  };
  reputation = {
    get: (accountId: string) => this.request<Reputation>("GET", `/reputation/${enc(accountId)}`),
    review: (r: S["NewReview"]) => this.request<void>("POST", "/reputation/reviews", { body: r }),
  };
  meet = {
    points: () => this.request<MeetingPoint[]>("GET", "/meet/points"),
    suggest: (r: S["Suggest"]) => this.request<S["Suggestion"][]>("POST", "/meet/suggest", { body: r }),
    endorsements: () => this.request<Record<string, number>>("GET", "/meet/endorsements"),
    endorse: (id: string, proof: S["Proof"]) => this.request<void>("POST", `/meet/points/${enc(id)}/endorse`, { body: proof }),
    group: () => this.request<S["GroupInfo"]>("GET", "/membership"),
    join: (commitment: string) => this.request<void>("POST", "/membership", { body: { commitment } }),
  };
  developers = {
    createKey: (k: S["NewKey"]) => this.request<S["CreatedKey"]>("POST", "/developers/keys", { body: k }),
    revokeKey: (id: string) => this.request<void>("DELETE", `/developers/keys/${enc(id)}`),
    usage: () => this.request<KeyUsage[]>("GET", "/developers/usage"),
  };
}
