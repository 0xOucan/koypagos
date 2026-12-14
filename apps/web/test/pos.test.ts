import "fake-indexeddb/auto";
import { beforeEach, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: vi.fn() }));
import { lineTotal, money, parseMoney, parseQuantity, plainMoney, quantity } from "../src/lib/format";
import type { NewSale, Product } from "../src/lib/pos";
import { createWebPos } from "../src/lib/pos-web";

// Mirrors crates/koy-pos tests: both stores must behave the same.
const coke: Product = { id: "p1", name: "Refresco", barcode: "7501055300075", priceCentavos: 1850, unit: "pza", stockMilli: 10_000, favorite: false };
const sale = (id: string, method: "cash" | "codi", milli = 1000): NewSale => ({ id, method, demo: false, now: 100, cashReceivedCentavos: null, items: [{ productId: "p1", name: "Refresco", unitPriceCentavos: 1850, quantityMilli: milli, lineCentavos: 0 }] });
let pos: ReturnType<typeof createWebPos>;
let n = 0;
beforeEach(async () => { pos = createWebPos(`t${n++}`); await pos.saveProduct(coke, 1); });
const stock = async () => (await pos.products())[0]!.stockMilli;

it("cash sale completes once even if resent", async () => {
  expect((await pos.createSale(sale("s1", "cash", 2000))).status).toBe("COMPLETED");
  await pos.createSale(sale("s1", "cash", 2000));
  expect(await stock()).toBe(8000);
});
it("codi moves stock exactly once, only when paid, under concurrency", async () => {
  await pos.createSale(sale("s1", "codi"));
  await pos.createSale(sale("s2", "codi")); // two without payment id must coexist
  await pos.attachPayment("s1", "pay_1", false);
  expect(await stock()).toBe(10_000);
  const r = await Promise.all([pos.completeCodi("pay_1", 200), pos.completeCodi("pay_1", 200), pos.completeCodi("pay_1", 200)]);
  expect(r.filter(Boolean)).toHaveLength(1);
  expect(await stock()).toBe(9000);
  expect((await pos.unsettled(0)).map((s) => s.id)).toEqual(["s2"]);
});
it("late payment revives a cancelled sale", async () => {
  await pos.createSale(sale("s1", "codi"));
  await pos.attachPayment("s1", "pay_1", false);
  await pos.cancelSale("s1");
  expect(await pos.completeCodi("pay_1", 200)).toBe(true);
});
it("movements add up to stock", async () => {
  await pos.createSale(sale("s1", "cash", 3000));
  await pos.saveProduct({ ...coke, stockMilli: 20_000 }, 2);
  expect((await pos.movements()).reduce((a, m) => a + m.deltaMilli, 0)).toBe(await stock());
});
it("cash closing counts only cash", async () => {
  await pos.openSession("c1", 5000, 50);
  await expect(pos.openSession("c2", 0, 51)).rejects.toThrow();
  await pos.createSale(sale("s1", "cash"));
  await pos.createSale(sale("s2", "codi"));
  expect((await pos.closeSession(6800, 200)).expectedCentavos).toBe(6850);
  expect(await pos.currentSession()).toBeNull();
});
it("rejects bad input and duplicate barcodes", async () => {
  await expect(pos.createSale({ ...sale("x", "cash"), items: [] })).rejects.toThrow();
  await expect(pos.createSale({ ...sale("x", "cash"), cashReceivedCentavos: 1 })).rejects.toThrow();
  await expect(pos.saveProduct({ ...coke, id: "p2" }, 3)).rejects.toThrow();
  expect(await stock()).toBe(10_000);
});
it("wraps the account secret", async () => {
  expect(await pos.readSecret()).toBeNull();
  await pos.writeSecret("ab".repeat(32));
  expect(await pos.readSecret()).toBe("ab".repeat(32));
});
it("parses money and quantities exactly", () => {
  expect([parseMoney("18.5"), parseMoney("0,01"), parseMoney("$ 1200"), parseMoney("1.005"), parseMoney("abc"), parseMoney("")]).toEqual([1850, 1, 120000, null, null, null]);
  expect([parseQuantity("0.250"), parseQuantity("2")]).toEqual([250, 2000]);
  expect(quantity(1250, "kg")).toBe("1.25 kg");
  expect([plainMoney(1850), plainMoney(1800), money(123456)]).toEqual(["18.50", "18", "$1,234.56"]);
  expect([lineTotal(1999, 250), lineTotal(1, 499)]).toEqual([500, 0]);
});
