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
/** The guided backup that comes before any action with the account. Returns the saved file. */
async function saveKey(page: Page) {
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
async function register(page: Page) {
  await page.goto("/perfil");
  await page.getByRole("button", { name: "Registrar mi cuenta" }).click();
  await saveKey(page);
  const d = page.getByRole("dialog", { name: "Registrar mi cuenta" });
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
  await activate(s); // publishes by itself once active
  await expect(s.getByText("Es tu publicación")).toBeVisible();

  await b.goto("/mercado");
  await shot(b, "mercado");
  await b.getByRole("link", { name: /Mecánico de bicicletas/ }).click();
  await b.getByRole("button", { name: /Ver contacto por/ }).click();
  await b.getByRole("button", { name: /Pagar .* con CoDi/ }).click();
  const key = await saveKey(b);
  await activate(b); // goes on to the contact's QR by itself
  await b.getByRole("button", { name: "Simular pago" }).click();
  await expect(b.getByText("Pago CoDi confirmado")).toBeVisible({ timeout: 15_000 });
  await expect(b.getByText("Esperando al vendedor", { exact: true })).toBeVisible();

  await s.goto("/actividad");
  await s.getByRole("button", { name: "Compartir mi contacto" }).click();
  const d = s.getByRole("dialog");
  await d.getByLabel("Teléfono").fill("55 1234 5678");
  await d.getByLabel("Es un dato mío").check();
  const sent = s.waitForRequest((r) => r.url().endsWith("/authorize"));
  await d.getByRole("button", { name: "Cifrar y enviar" }).click();
  const body = (await sent).postData()!;
  // Not "1234" alone: random hex contains it now and then.
  for (const plain of ["55 1234 5678", "5512345678", Buffer.from("1234 5678").toString("hex")]) expect(body).not.toContain(plain);
  expect(JSON.parse(body).envelope.v).toBe(2);
  await expect(s.getByText("Contacto compartido")).toBeVisible();

  // The contact opens in the same window, and later from the listing without paying again.
  await expect(b.getByText("55 1234 5678")).toBeVisible({ timeout: 15_000 });
  await b.reload();
  await b.getByRole("button", { name: "Ver el contacto que ya pediste" }).click();
  await expect(b.getByText("55 1234 5678")).toBeVisible();
  await b.getByRole("link", { name: "Ver mis contactos en Avisos" }).click();
  await b.getByRole("button", { name: "Ver contacto" }).click();
  await expect(b.getByText("55 1234 5678")).toBeVisible();
  await b.getByRole("button", { name: "Calificar" }).click();
  await b.getByLabel("Comentario público").fill("Muy amable");
  await b.getByRole("button", { name: "Publicar opinión" }).click();
  await expect(b.getByRole("dialog")).toBeHidden();
  await b.goto("/mercado");
  await b.getByRole("link", { name: /Mecánico de bicicletas/ }).click();
  await expect(b.getByText("5.0 de 5")).toBeVisible();

  // Another browser with only the saved file gets the account and the paid contact back.
  const other = await (await browser.newContext()).newPage();
  await other.goto("/perfil");
  await other.getByRole("button", { name: "Recuperar otra cuenta" }).click();
  await other.getByLabel("Archivo respaldo-koy.txt").setInputFiles(key);
  await other.getByRole("button", { name: "Recuperar", exact: true }).click();
  await expect(other.getByRole("dialog")).toBeHidden();
  await other.goto("/actividad");
  await other.getByRole("button", { name: "Ver contacto" }).click();
  await expect(other.getByText("55 1234 5678")).toBeVisible();
});

test("escanear un producto nuevo abre su formulario y lo deja abierto", async ({ page }) => {
  await page.addInitScript(() => { navigator.mediaDevices.getUserMedia = () => Promise.resolve((window as unknown as { barcode(): MediaStream }).barcode()); });
  // EAN-13 7501055300075, painted on a canvas that plays the camera.
  await page.addInitScript(() => Object.assign(window, { barcode: () => {
    const L = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
    const R = L.map((x) => [...x].map((c) => (c === "1" ? "0" : "1")).join("")), G = R.map((x) => [...x].reverse().join(""));
    const code = "7501055300075", parity = "LGLGLG";
    const all = "101" + [...parity].map((p, i) => (p === "L" ? L : G)[+code[i + 1]!]).join("") + "01010" + [...code.slice(7)].map((d) => R[+d]).join("") + "101";
    const c = document.createElement("canvas"); c.width = 640; c.height = 480; const g = c.getContext("2d")!;
    setInterval(() => { g.fillStyle = "#fff"; g.fillRect(0, 0, 640, 480); g.fillStyle = "#000"; [...all].forEach((b, i) => { if (b === "1") g.fillRect(130 + i * 4, 120, 4, 240); }); }, 50);
    return c.captureStream(20);
  } }));
  await page.goto("/inventario");
  await page.getByRole("button", { name: "Escanear código" }).click();
  const d = page.getByRole("dialog", { name: "Producto nuevo" });
  await expect(d).toBeVisible({ timeout: 10_000 });
  await page.waitForTimeout(600);
  await expect(d).toBeVisible();
  await d.getByText("Más opciones").click();
  await expect(d.getByLabel("Código de barras")).toHaveValue("7501055300075");
  await page.waitForFunction(() => history.state?.sheet);
  await page.goBack();
  await expect(d).toBeHidden();
  await expect(page).toHaveURL(/\/inventario$/);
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
