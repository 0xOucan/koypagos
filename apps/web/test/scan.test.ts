import { expect, it } from "vitest";
import { normalCode, sameCode, validCode } from "../src/lib/scan";

it("accepts only barcodes whose check digit is right", () => {
  for (const ok of ["7501055300075", "036000291452", "96385074", "ABC-123"]) expect(validCode(ok), ok).toBe(true);
  for (const bad of ["7501055300076", "036000291453", "96385075", "12345", ""]) expect(validCode(bad), bad).toBe(false);
});
it("treats a UPC-A and its EAN-13 spelling as the same product", () => {
  expect(normalCode("036000291452")).toBe("0036000291452");
  expect(sameCode("036000291452", "0036000291452")).toBe(true);
  expect(sameCode("7501055300075", "7501055300082")).toBe(false);
  expect(sameCode(null, "7501055300075")).toBe(false);
});
