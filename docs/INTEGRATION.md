# Integración

La referencia completa está en `/docs` de cada servidor y el contrato en `/openapi.json`.

## Reglas cortas

1. Montos en **centavos enteros**: `$150.00` es `15000`.
2. Crea cobros desde tu **servidor**. La llave `koysk_` no va en un navegador ni en una app; el SDK lo impide.
3. Manda `Idempotency-Key` con tu número de pedido. Repetir la misma petición devuelve el mismo cobro.
4. Entrega solo con `status: "PAID"` **y** `mode: "live"`.
5. El estado `EXPIRED` puede pasar a `PAID` si el dinero llegó tarde. Guarda el id del cobro.

## Obtener una llave

En la app: Más, Ajustes. Registra tu cuenta en "Cobrar con CoDi" y luego abre Opciones avanzadas, "Conectar otro sistema". Se muestra una vez.

## TypeScript

El paquete `@koy/sdk` todavía no está en npm. Úsalo desde este repositorio.

```ts
import { KoyClient } from "@koy/sdk";

const koy = new KoyClient({ baseUrl: "https://api.tu-dominio/v1", apiKey: process.env.KOY_API_KEY });
const cobro = await koy.payments.create(
  { amountCentavos: 15_000, concept: "Pedido 1042" },
  { idempotencyKey: "pedido-1042" },
);
const final = await koy.payments.wait(cobro.id);
```

`KoyApiError` trae `code`, `status` y `requestId`. `KoyConnectionError` significa que no hubo respuesta: repite con la misma llave de idempotencia.

## Estados

| Estado | Significado |
|---|---|
| `CREATED` | Guardado, el QR todavía no existe. Se resuelve solo |
| `PENDING` | Hay QR. Esperando el pago |
| `PAID` | Monto y cuenta confirmados por el proveedor |
| `EXPIRED` | Venció sin pago conocido |
| `RECONCILIATION_REQUIRED` | Llegó dinero que no coincide. Revisa el banco |
| `FAILED` | No se pudo crear |

## Página de pago lista

Manda a tu cliente a `https://app.tu-dominio/pagar/{checkoutToken}`.

## Ejemplos

`make` no los instala; `scripts/examples-test.sh` los ejecuta todos contra una API en modo demo.

| Carpeta | Qué muestra |
|---|---|
| `examples/node-merchant` | Servidor de tienda sin dependencias extra |
| `examples/react-checkout` | Componente de pago para navegador |
| `examples/external-pos` | Conectar un punto de venta existente, Python estándar |
| `examples/rust-cli` | Cliente de terminal |
| `examples/curl` | Solo HTTP |

## Límites de esta versión

Sin webhooks salientes: consulta `GET /payments/{id}` cada 2 o 3 segundos mientras haya alguien esperando. Sin reembolsos por API: CoDi y Pey no los ofrecen.
