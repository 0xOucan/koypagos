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

Solo lo que gana con ser público: hechos de reputación que nadie puede borrar, y respaldos anónimos que ni KOY puede atribuir. Los contratos solo aceptan firmas y pruebas basadas en funciones hash, diseñadas para resistir a una computadora cuántica. La red Base todavía usa ECDSA. Qué cubre y qué no: [docs/POSTQUANTUM.md](docs/POSTQUANTUM.md). El dinero, los anuncios y los datos personales se quedan fuera.

| Contrato en Base Sepolia (84532) | Dirección |
|---|---|
| KoyAttestationsPQ | [`0x7711E2eF67f47291a0A98e8Db9b35C74a3F758d7`](https://base-sepolia.blockscout.com/address/0x7711E2eF67f47291a0A98e8Db9b35C74a3F758d7?tab=read_contract) |
| KoyMembersPQ | [`0x891bd3a9EC300Ff103cCAc8Eb8D7D61f608ad854`](https://base-sepolia.blockscout.com/address/0x891bd3a9EC300Ff103cCAc8Eb8D7D61f608ad854?tab=read_contract) |
| KoyMembersVerifier | [`0xB58a5c9F150611bF1eB4B25836F8534ca21FeA30`](https://base-sepolia.blockscout.com/address/0xB58a5c9F150611bF1eB4B25836F8534ca21FeA30) |

El código de los cuatro contratos (estos y Poseidon2BB24Hasher) está verificado en Blockscout.

Transiciones, permisos y despliegue: [contracts/README.md](contracts/README.md).

## Documentación

[Instalación y operación](docs/INSTALL.md) · [Integración](docs/INTEGRATION.md) · [Modelo de negocio](docs/BUSINESS-MODEL.md) · [Guion de la demo](docs/DEMO.md) · [Seguridad](SECURITY.md) · [Retención de datos](docs/RETENTION.md) · [Lista legal para México](docs/LEGAL-MX.md) · [Tareas](TASKS.md) · [Ruta](ROADMAP.md)

## Licencia

[Apache-2.0](LICENSE). Los componentes de terceros conservan la suya; ver [crates/vendor](crates/vendor/README.md). Puntos de encuentro © colaboradores de OpenStreetMap, ODbL.

Hecho por [@0xoucan](https://x.com/0xoucan).

Los cobros CoDi se generan y confirman con la API de [Pey](https://pey.mx). koy. no es un banco ni una institución financiera y no está afiliada a Banco de México ni a Pey.
