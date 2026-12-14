import { describe, expect, it, vi } from "vitest";
import { KoyApiError, KoyClient, KoyConnectionError } from "../src/index";

const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status });
const client = (fetch: typeof globalThis.fetch, more = {}) => new KoyClient({ baseUrl: "https://koy.test/v1/", apiKey: "koysk_x", fetch, ...more });
const pay = { amountCentavos: 100, concept: "x" };

describe("KoyClient", () => {
  it("retries an idempotent charge with the same key", async () => {
    const f = vi.fn<typeof fetch>().mockRejectedValueOnce(new TypeError("red")).mockResolvedValueOnce(json(503, {})).mockResolvedValueOnce(json(200, { id: "pay_1" }));
    expect((await client(f).payments.create(pay, { idempotencyKey: "orden-1" })).id).toBe("pay_1");
    expect(f.mock.calls.map((c) => (c[1]!.headers as Record<string, string>)["idempotency-key"])).toEqual(["orden-1", "orden-1", "orden-1"]);
    expect(f.mock.calls[0]![0]).toBe("https://koy.test/v1/payments");
  });
  it("never repeats a mutation the server could not recognize", async () => {
    const f = vi.fn<typeof fetch>().mockRejectedValue(new TypeError("red"));
    await expect(client(f).reputation.review({ eventId: "e", rating: 5 })).rejects.toBeInstanceOf(KoyConnectionError);
    expect(f).toHaveBeenCalledTimes(1);
  });
  it("surfaces typed errors and does not retry refusals", async () => {
    const f = vi.fn<typeof fetch>().mockResolvedValue(json(409, { error: { code: "recipient_not_active", message: "m", requestId: "req_1" } }));
    const e = await client(f).payments.create(pay, { idempotencyKey: "k" }).catch((x) => x);
    expect(e).toBeInstanceOf(KoyApiError);
    expect([e.status, e.code, e.requestId]).toEqual([409, "recipient_not_active", "req_1"]);
    expect(f).toHaveBeenCalledTimes(1);
  });
  it("times out", async () => {
    const f: typeof fetch = (_u, i) => new Promise((_, no) => i!.signal!.addEventListener("abort", () => no(i!.signal!.reason)));
    await expect(client(f, { timeoutMs: 20, retries: 0 }).config()).rejects.toBeInstanceOf(KoyConnectionError);
  });
  it("waits for a final state", async () => {
    const f = vi.fn<typeof fetch>().mockResolvedValueOnce(json(200, { status: "PENDING" })).mockResolvedValueOnce(json(200, { status: "PAID" }));
    expect((await client(f).payments.wait("p", { intervalMs: 1 })).status).toBe("PAID");
  });
  it("refuses a developer key in a browser", () => {
    vi.stubGlobal("document", {});
    expect(() => client(fetch)).toThrow(/navegador/);
    vi.unstubAllGlobals();
  });
});
