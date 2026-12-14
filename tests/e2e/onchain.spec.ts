import { execFileSync } from "node:child_process";
import { expect, test } from "@playwright/test";
import { saveKey } from "./save-key";

const cast = (...a: string[]) => execFileSync("cast", a[0] === "keccak" ? a : [...a, "--rpc-url", process.env.RPC!]).toString().trim();

test("respaldo anónimo con prueba ZK, del navegador al contrato", async ({ page }) => {
  test.setTimeout(150_000);
  await page.goto("/encuentro");
  const card = page.getByRole("listitem").filter({ hasText: "Parque España" });
  const vote = card.getByRole("button", { name: "Respaldar en anónimo" });
  await vote.click();
  await saveKey(page);
  const d = page.getByRole("dialog", { name: "Activa tu cuenta" });
  await d.getByRole("button", { name: "Generar QR" }).click();
  await d.getByRole("button", { name: "Simular pago" }).click();
  await expect(d).toBeHidden({ timeout: 15_000 });
  await vote.click();
  await expect(page.getByText("Te estamos registrando")).toBeVisible();
  await expect.poll(async () => (await (await page.request.get("/v1/membership")).json()).members.length, { timeout: 60_000 }).toBe(1);

  const start = Date.now();
  const sent = page.waitForRequest((r) => r.url().endsWith("/endorse"));
  await vote.click();
  const request = await sent;
  console.log(`proof in the browser: ${Date.now() - start} ms`);
  expect(await request.headerValue("authorization")).toBeNull(); // the server cannot tell who it is
  await expect(page.getByText("Respaldo enviado de forma anónima")).toBeVisible({ timeout: 60_000 });
  await expect.poll(async () => Object.values(await (await page.request.get("/v1/meet/endorsements")).json()), { timeout: 60_000 }).toEqual([1]);

  // Same person, same place: the nullifier blocks it.
  await vote.click();
  await expect(page.getByText("Ya respaldaste este lugar")).toBeVisible({ timeout: 60_000 });
  // Read it back from the contracts, not from our API.
  const topic = cast("keccak", `meet:${Object.keys(await (await page.request.get("/v1/meet/endorsements")).json())[0]}`);
  const { nullifier } = request.postDataJSON() as { nullifier: string };
  expect(cast("call", process.env.MEMBERS_ADDRESS!, "isUsed(bytes32,uint256)(bool)", topic, nullifier)).toBe("true");
  expect(cast("call", process.env.MEMBERS_ADDRESS!, "size()(uint256)")).toBe("1");

  // A new account's own record, read by the browser from the official contract: nothing yet.
  await page.goto("/perfil");
  await page.getByRole("button", { name: "Comprobar en blockchain" }).click();
  await expect(page.getByText("0 opiniones recibidas")).toBeVisible({ timeout: 20_000 });
  await page.getByText("Comprobarlo por mi cuenta").click();
  const account = (await page.getByText(/^koy_[0-9a-f]{40}$/).first().textContent())!;
  await expect(page.getByText(cast("keccak", `koy:subject:${account}`))).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/perfil-blockchain.png`, fullPage: true });
});
