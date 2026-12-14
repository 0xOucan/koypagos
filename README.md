# koy.

Punto de venta gratis para negocios pequeños de México. Funciona sin internet, cobra con **CoDi** directo al banco del comerciante y conecta un mercado de barrio donde el contacto se comparte cifrado. Código abierto, sin custodia de dinero.

> Versión 0.1.0, de prueba. Lo que está probado y lo que no está en [docs/BUILD-STATUS.md](docs/BUILD-STATUS.md).

**English:** free, local-first point of sale for small Mexican shops. Works offline, charges through CoDi (Mexico's central-bank instant payments) straight into the merchant's own bank account, and adds a neighbourhood market with end-to-end encrypted contact sharing and anonymous endorsements.

## Qué hace

| Para quien vende | Para quien compra | Para quien desarrolla |
|---|---|---|
| Inventario, escáner, efectivo, corte de caja, todo sin internet | Busca cosas y servicios cerca | API REST con OpenAPI y SDK de TypeScript |
| Cobro CoDi confirmado por el banco, no por captura de pantalla | Paga por ver un contacto, cifrado solo para quien pagó | Llaves con permisos, idempotencia y ejemplos |
| Botones grandes, alto contraste, lector de pantalla | Reputación basada en hechos | Servidor propio con Docker o Podman |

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
| KoyAttestations | `0x9Cc3c1BAAC1D993FF5F2115A69a5E2491E68f206` |
| KoyMembers | `0x6C630a0743eE0Eb98c8185710e67C70C0b5842d0` |
| Semaphore v4 (de terceros) | `0xC10E5102A2Cc077BE3B9740Fc0Ad7e27Ff8E0245` |

Transiciones, permisos y despliegue: [contracts/README.md](contracts/README.md).

## Documentación

[Instalación y operación](docs/INSTALL.md) · [Integración](docs/INTEGRATION.md) · [Guion de la demo](docs/DEMO.md) · [Seguridad](SECURITY.md) · [Retención de datos](docs/RETENTION.md) · [Lista legal para México](docs/LEGAL-MX.md) · [Tareas](TASKS.md) · [Ruta](ROADMAP.md)

## Licencia

MIT o Apache-2.0, a tu elección. Puntos de encuentro © colaboradores de OpenStreetMap, ODbL.

Hecho por [@0xoucan](https://x.com/0xoucan).

Los cobros CoDi se generan y confirman con la API de [Pey](https://pey.mx). koy. no es un banco ni una institución financiera y no está afiliada a Banco de México ni a Pey.
