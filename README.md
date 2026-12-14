# koy.

**El mercado del barrio donde el spam no entra.** Ver el contacto de alguien cuesta desde un centavo, se paga con **CoDi** directo a su banco y el número viaja cifrado: ni koy. lo puede leer. Incluye un punto de venta que funciona sin internet. Código abierto, sin custodia de dinero.

> Versión 0.1.0, de prueba. Lo que está probado y lo que no está en [docs/BUILD-STATUS.md](docs/BUILD-STATUS.md).
>
> **Pruébalo en https://app.koypagos.xyz.** Los cobros son reales, de $0.01 como máximo, van a la cuenta de pruebas que publica Pey y no se devuelven. Pasos en [docs/ENTREGA.md](docs/ENTREGA.md#cómo-probarlo).

**English:** a neighbourhood market that prices spam out. Seeing someone's contact costs from one centavo, paid through CoDi (Mexico's central-bank instant payments) straight into the seller's own bank account, and the contact travels end-to-end encrypted. Reputation comes from paid contacts. Ships with a free point of sale that works offline.

## La puerta de un centavo

1. Doña Lupita busca quién le arregle la bici y encuentra a Don Chuy.
2. Paga $0.01 con CoDi. Va de su banco al de Don Chuy; koy. nunca lo recibe.
3. El banco confirma, no una captura de pantalla.
4. Don Chuy le comparte su teléfono, cifrado solo para ella.
5. Si cobra y no contesta en 48 horas, queda en su reputación.

Para una persona, un centavo no es nada. Quien manda miles de mensajes tendría que pagar cada contacto desde una cuenta de banco real. El vendedor pone el precio, y también puede compartir gratis. Cómo se sostiene: [docs/BUSINESS-MODEL.md](docs/BUSINESS-MODEL.md) (propuesta; hoy koy. no cobra nada).

## Qué hace

| Para quien compra | Para quien vende | Para quien desarrolla |
|---|---|---|
| Busca cosas y servicios cerca | Anuncia gratis y pone precio a su contacto | API REST con OpenAPI y SDK de TypeScript |
| Paga por ver un contacto, cifrado solo para quien pagó | Cobro CoDi confirmado por el banco, no por captura de pantalla | Llaves con permisos, idempotencia y ejemplos |
| Reputación basada en hechos y lugares públicos para verse | Inventario, escáner, efectivo y corte de caja, todo sin internet | Servidor propio con Docker o Podman |

Botones grandes, alto contraste y lector de pantalla para todas las edades.

## Probarlo en tu computadora

Necesitas Rust 1.97+, Node 24, pnpm 11, Foundry, `psql` y Docker o Podman.

```bash
make setup
make dev      # API en modo DEMO y app en http://localhost:5173
```

En modo DEMO los pagos son simulados y la app lo avisa en todas las pantallas. Los cobros reales necesitan una llave de Pey: ver [docs/INSTALL.md](docs/INSTALL.md).

`make help` lista todos los comandos.

## Cómo está hecho

```text
 Teléfono (Tauri, React, SQLite)      Navegador (PWA, IndexedDB)
              └──────────── HTTPS ─────────────┘
 VPS 01   Caddy ── koy-api (Rust) ── Postgres
                      │        └──── Pey ──── CoDi (Banxico)
                      │ WireGuard + HMAC
 VPS 02   koy-relayer (Rust) ── Base Sepolia
```

- `crates/koy-core`: dinero en centavos enteros y la regla que decide si una transferencia paga un cobro.
- `crates/koy-pos`: punto de venta en SQLite. `apps/android` lo empaqueta con Tauri 2.
- `apps/web`: la misma interfaz como PWA. `apps/site`: sitio público. `apps/docs`: referencia de la API.
- `services/api` y `services/relayer`: servidores.
- `contracts`: Solidity. `packages/crypto`, `packages/sdk-ts`: cliente.

Decisiones y razones: [docs/DECISIONS.md](docs/DECISIONS.md). Amenazas: [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md).

## Onchain

Solo lo que gana con ser público: hechos de reputación que KOY no puede ocultar después, y respaldos anónimos que ni KOY puede atribuir. El dinero, los anuncios y los datos personales se quedan fuera.

| Contrato en Base Sepolia (84532) | Dirección |
|---|---|
| KoyAttestations | [`0x9Cc3c1BAAC1D993FF5F2115A69a5E2491E68f206`](https://base-sepolia.blockscout.com/address/0x9Cc3c1BAAC1D993FF5F2115A69a5E2491E68f206?tab=read_contract) |
| KoyMembers | [`0x6C630a0743eE0Eb98c8185710e67C70C0b5842d0`](https://base-sepolia.blockscout.com/address/0x6C630a0743eE0Eb98c8185710e67C70C0b5842d0?tab=read_contract) |
| Semaphore v4 (de terceros) | `0xC10E5102A2Cc077BE3B9740Fc0Ad7e27Ff8E0245` |

Transiciones, permisos y despliegue: [contracts/README.md](contracts/README.md).

## Documentación

[Instalación y operación](docs/INSTALL.md) · [Integración](docs/INTEGRATION.md) · [Modelo de negocio](docs/BUSINESS-MODEL.md) · [Guion de la demo](docs/DEMO.md) · [Seguridad](SECURITY.md) · [Retención de datos](docs/RETENTION.md) · [Lista legal para México](docs/LEGAL-MX.md) · [Tareas](TASKS.md) · [Ruta](ROADMAP.md)

## Licencia

[Apache-2.0](LICENSE). Los componentes de terceros conservan la suya; por ejemplo, Semaphore es MIT. Puntos de encuentro © colaboradores de OpenStreetMap, ODbL.

Hecho por [@0xoucan](https://x.com/0xoucan).

Los cobros CoDi se generan y confirman con la API de [Pey](https://pey.mx). koy. no es un banco ni una institución financiera y no está afiliada a Banco de México ni a Pey.
