import { execFileSync } from "node:child_process";
import { expect, test } from "@playwright/test";

const cast = (...a: string[]) => execFileSync("cast", [...a, "--rpc-url", process.env.RPC!]).toString().trim();

test("respaldo anónimo con prueba ZK, del navegador al contrato", async ({ page }) => {
  test.setTimeout(150_000);
  await page.goto("/encuentro");
  const card = page.getByRole("listitem").filter({ hasText: "Parque España" });
  const vote = card.getByRole("button", { name: "Respaldar en anónimo" });
  await vote.click();
  const d = page.getByRole("dialog", { name: "Activa tu cuenta" });
  await d.getByRole("button", { name: "Generar QR" }).click();
  await d.getByRole("button", { name: "Simular pago" }).click();
  await expect(d).toBeHidden({ timeout: 15_000 });
  await vote.click();
  await expect(page.getByText("Te estamos registrando")).toBeVisible();
  await expect.poll(async () => (await (await page.request.get("/v1/membership")).json()).members.length, { timeout: 60_000 }).toBe(1);

  const sent = page.waitForRequest((r) => r.url().endsWith("/endorse"));
  await vote.click();
  const request = await sent;
  expect(await request.headerValue("authorization")).toBeNull(); // the server cannot tell who it is
  await expect(page.getByText("Respaldo enviado de forma anónima")).toBeVisible({ timeout: 60_000 });
  await expect.poll(async () => Object.values(await (await page.request.get("/v1/meet/endorsements")).json()), { timeout: 60_000 }).toEqual([1]);

  // Same person, same place: the nullifier blocks it.
  await vote.click();
  await expect(page.getByText("Ya respaldaste este lugar")).toBeVisible({ timeout: 60_000 });
  // Read it back from the contracts, not from our API.
  const group = cast("call", process.env.MEMBERS_ADDRESS!, "groupId()(uint256)").split(" ")[0]!;
  expect(cast("call", "0xC10E5102A2Cc077BE3B9740Fc0Ad7e27Ff8E0245", "getMerkleTreeSize(uint256)(uint256)", group)).toBe("1");
});
