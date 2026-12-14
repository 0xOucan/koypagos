import { expect, type Page } from "@playwright/test";

/** The guided backup that comes before any action with the account. Returns the saved file. */
export async function saveKey(page: Page) {
  const d = page.getByRole("dialog", { name: "Primero, guarda tu clave" });
  await expect(d.getByRole("button", { name: "Continuar" })).toBeDisabled();
  const file = page.waitForEvent("download");
  await d.getByRole("button", { name: "Descargar clave" }).click();
  const path = await (await file).path();
  await d.getByLabel("Ya guardé mi clave").check();
  await d.getByRole("button", { name: "Continuar" }).click();
  await expect(d).toBeHidden();
  return path;
}
