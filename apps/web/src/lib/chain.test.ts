import { expect, it } from "vitest";
import { subjectOf } from "./chain";

it("computes the same onchain code as the API and `cast keccak`", () => {
  expect(subjectOf("koy_0123456789abcdef0123456789abcdef01234567")).toBe("0x26d20316f31e39daa7eac5aa5bd08df1f1f75e1b926779662682700b8c0d0b14");
});
