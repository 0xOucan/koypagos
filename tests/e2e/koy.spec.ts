import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const CLABE = "012180000000000002";
const shots = process.env.SHOTS;
const shot = (page: Page, name: string) => (shots ? page.screenshot({ path: `${shots}/${name}.png`, fullPage: true }) : null);

async function addProduct(page: Page, name: string, price: string, stock: string, barcode = "") {
  await page.goto("/inventario");
  await page.getByRole("button", { name: "Agregar" }).click();
  const d = page.getByRole("dialog");
  await d.getByLabel("Nombre").fill(name);
  await d.getByLabel("Precio").fill(price);
  await d.getByLabel("¿Cuántos tienes?").fill(stock);
  if (barcode) { await d.getByText("Más opciones").click(); await d.getByLabel("Código de barras").fill(barcode); }
  await d.getByRole("button", { name: "Guardar" }).click();
  await expect(d).toBeHidden();
}
async function register(page: Page) {
  await page.goto("/perfil");
  await page.getByRole("button", { name: "Registrar mi cuenta" }).click();
  const d = page.getByRole("dialog");
  await d.getByLabel("Nombre del titular").fill("Tienda Lupita");
  await d.getByLabel("CLABE").fill(CLABE);
  await d.getByLabel("La cuenta es mía").check();
  await d.getByRole("button", { name: "Registrar" }).click();
  await expect(page.getByText("Lista para cobrar")).toBeVisible();
}
async function activate(page: Page) {
  const d = page.getByRole("dialog", { name: "Activa tu cuenta" });
  await d.getByRole("button", { name: "Generar QR" }).click();
  await d.getByRole("button", { name: "Simular pago" }).click();
  await expect(d).toBeHidden({ timeout: 15_000 });
}

test("vende en efectivo sin internet y conserva todo al reiniciar", async ({ page, context }) => {
  await addProduct(page, "Refresco 600 ml", "18.50", "10", "7501055300075");
  await page.goto("/");
  // Wait until the service worker owns the page, then cut the network.
  await page.evaluate(async () => { await navigator.serviceWorker.ready; });
  await page.reload();
  await context.setOffline(true);
  await page.reload();
  await expect(page.getByText("Sin internet")).toBeVisible();
  await page.getByRole("link", { name: /^Vender/ }).click();
  // A USB scanner types the code and presses Enter.
  const search = page.getByLabel("Buscar producto o código");
  for (let i = 0; i < 2; i++) { await search.fill("7501055300075"); await search.press("Enter"); }
  await page.getByRole("button", { name: /^Cobrar \$/ }).click();
  await page.getByRole("button", { name: "Efectivo" }).click();
  await page.getByRole("button", { name: "$50.00" }).click();
  await page.getByRole("button", { name: "Terminar venta" }).click();
  await expect(page.getByText("$13.00")).toBeVisible();
  await page.getByRole("button", { name: "Nueva venta" }).click();
  await page.reload();
  await expect(page.getByText("Quedan 8 pza")).toBeVisible();
  await page.goto("/ventas");
  await expect(page.getByLabel("Resumen")).toContainText("$37.00");
});

test("cobra con CoDi, descuenta una vez y recupera un pago tras cerrar la app", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByText("DEMO: no se mueve dinero")).toBeVisible();
  await register(page);
  await addProduct(page, "Pan dulce", "12", "20");
  await page.goto("/vender");
  await page.getByRole("button", { name: /Pan dulce/ }).click();
  await page.getByRole("button", { name: /^Cobrar \$/ }).click();
  await page.getByRole("button", { name: "CoDi con QR" }).click();
  await expect(page.getByRole("img", { name: /Código QR/ })).toBeVisible();
  await shot(page, "codi");
  await page.getByRole("button", { name: "Simular pago" }).click();
  await expect(page.getByText("Pago CoDi confirmado")).toBeVisible({ timeout: 15_000 });
  await page.getByRole("button", { name: "Nueva venta" }).click();
  await expect(page.getByText("Quedan 19 pza")).toBeVisible();

  // Second sale: the app closes before the confirmation arrives.
  await page.getByRole("button", { name: /Pan dulce/ }).click();
  await page.getByRole("button", { name: /^Cobrar \$/ }).click();
  const created = page.waitForResponse((r) => r.url().endsWith("/v1/payments") && r.request().method() === "POST");
  await page.getByRole("button", { name: "CoDi con QR" }).click();
  const { checkoutToken } = await (await created).json();
  await expect(page.getByRole("img", { name: /Código QR/ })).toBeVisible();
  await page.goto("about:blank");
  expect((await page.request.post(`/v1/demo/checkout/${checkoutToken}/pay`, { data: {} })).status()).toBe(204);
  await page.goto("/vender");
  await expect(page.getByText("Se confirmaron 1 pago pendiente")).toBeVisible({ timeout: 15_000 });
  await page.reload();
  await expect(page.getByText("Quedan 18 pza")).toBeVisible();
  await page.goto("/ventas");
  await expect(page.getByLabel("Resumen")).toContainText("$0.00"); // demo money is never counted
});

test("pagar por ver un contacto, cifrado de extremo a extremo", async ({ browser }) => {
  const [seller, buyer] = await Promise.all([browser.newContext(), browser.newContext()]);
  const [s, b] = await Promise.all([seller.newPage(), buyer.newPage()]);
  await register(s);
  await s.goto("/mercado/publicar");
  await s.getByLabel("Título").fill("Mecánico de bicicletas");
  await s.getByLabel("Descripción").fill("Ajuste de frenos y cambios. Llevo herramienta.");
  await s.getByLabel("Categoría").selectOption("bicicletas");
  await s.getByLabel("Precio desde").fill("200");
  await s.getByLabel("Zona").fill("Narvarte");
  await s.getByLabel("Precio por ver tu contacto").fill("10");
  await s.getByRole("button", { name: "Publicar" }).click();
  await activate(s);
  await s.getByRole("button", { name: "Publicar" }).click();
  await expect(s.getByText("Es tu publicación")).toBeVisible();

  await b.goto("/mercado");
  await shot(b, "mercado");
  await b.getByRole("link", { name: /Mecánico de bicicletas/ }).click();
  await b.getByRole("button", { name: /Ver contacto por/ }).click();
  await b.getByRole("button", { name: /Pagar .* con CoDi/ }).click();
  await activate(b);
  await b.getByRole("button", { name: /Pagar .* con CoDi/ }).click();
  await b.getByRole("button", { name: "Simular pago" }).click();
  await expect(b.getByText("Pago confirmado. Esperando al vendedor")).toBeVisible({ timeout: 15_000 });

  await s.goto("/actividad");
  await s.getByRole("button", { name: "Compartir mi contacto" }).click();
  const d = s.getByRole("dialog");
  await d.getByLabel("Teléfono").fill("55 1234 5678");
  await d.getByLabel("Es un dato mío").check();
  const sent = s.waitForRequest((r) => r.url().endsWith("/authorize"));
  await d.getByRole("button", { name: "Cifrar y enviar" }).click();
  expect((await sent).postData()).not.toContain("1234");
  await expect(s.getByText("Contacto compartido")).toBeVisible();

  await b.reload();
  await b.getByRole("button", { name: "Ver contacto" }).click();
  await expect(b.getByText("55 1234 5678")).toBeVisible();
  await b.getByRole("button", { name: "Calificar" }).click();
  await b.getByLabel("Comentario público").fill("Muy amable");
  await b.getByRole("button", { name: "Publicar opinión" }).click();
  await expect(b.getByRole("dialog")).toBeHidden();
  await b.goto("/mercado");
  await b.getByRole("link", { name: /Mecánico de bicicletas/ }).click();
  await expect(b.getByText("5.0 de 5")).toBeVisible();
});

test("Atrás cierra la ventana abierta sin salir de la pantalla", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: /^Cobrar/ }).click();
  await page.getByRole("button", { name: "5", exact: true }).click();
  for (const close of [() => page.goBack(), () => page.getByRole("button", { name: "Cerrar" }).click()]) {
    await page.getByRole("button", { name: "Cobrar", exact: true }).click();
    await expect(page.getByRole("dialog")).toBeVisible();
    await page.waitForFunction(() => history.state?.sheet);
    await close();
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(page).toHaveURL(/\/cobrar$/);
  }
  await page.waitForFunction(() => !history.state?.sheet);
  await page.goBack();
  await expect(page.getByRole("heading", { name: /^Hola/ })).toBeVisible();
});

for (const theme of ["light", "dark"] as const) {
  test(`accesibilidad WCAG AA, tema ${theme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    for (const [path, name] of [["/", "inicio"], ["/vender", "vender"], ["/cobrar", "cobrar"], ["/inventario", "inventario"], ["/ventas", "ventas"], ["/corte", "corte"], ["/mercado", "mercado"], ["/mercado/publicar", "publicar"], ["/encuentro", "encuentro"], ["/actividad", "actividad"], ["/perfil", "perfil"], ["/mas", "mas"]] as const) {
      await page.goto(path);
      await page.waitForLoadState("networkidle");
      const r = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]).analyze();
      expect(r.violations.map((v) => `${path} ${v.id}: ${v.nodes[0]?.html}`)).toEqual([]);
      // The smallest common phone with the largest text.
      const size = page.viewportSize()!;
      await page.setViewportSize({ width: 360, height: 740 });
      await page.evaluate(() => { document.documentElement.dataset.text = "huge"; });
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${path} overflows`).toBe(true);
      await page.evaluate(() => { document.documentElement.dataset.text = "large"; });
      await page.setViewportSize(size);
      await shot(page, `${name}-${theme}`);
    }
  });
}
