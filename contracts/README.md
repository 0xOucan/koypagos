# Contratos

Solidity 0.8.28, OpenZeppelin 5.7, Foundry. Red: Base Sepolia. Sin auditoría externa, sin fondos: ningún contrato recibe ni guarda ETH o tokens.

## Transiciones

| Función | Quién la llama | Por qué la llama | Si nadie la llama |
|---|---|---|---|
| `KoyAttestationsPQ.attest` | Cualquiera con una firma SLH-DSA del emisor. En la práctica, el relayer | KOY lo paga para que la reputación se pueda comprobar | El hecho sigue en Postgres con estado pendiente. Cualquiera con la firma puede enviarlo |
| `KoyAttestationsPQ.revoke` | Un emisor activo o el dueño, con el hecho y su firma original | Corregir un hecho equivocado; lo resta del perfil | La constancia sigue vigente |
| `KoyMembersPQ.addMember` | Cualquiera con firma del emisor | Dar de alta a una cuenta activada | Esa persona no puede respaldar lugares todavía |
| `KoyMembersPQ.endorse` | Cualquiera con una prueba STARK válida | Respaldar un lugar sin decir quién es | No se suma el respaldo |
| `setIssuer`, `setPaused`, `setOwner` | Cualquiera con la firma SLH-DSA del dueño | Cambiar una llave comprometida o frenar | Todo sigue igual |

## Leer un perfil

Cada perfil ocupa un solo espacio de almacenamiento con seis contadores `uint32`. Se lee con una llamada, sin indexador ni búsqueda de eventos (los RPC públicos limitan ese rango):

```bash
curl https://api.TU-SERVIDOR/v1/reputation/CUENTA     # trae "subject"
cast keccak koy:subject:CUENTA                        # el mismo código, sin preguntarle a KOY
cast call REGISTRO 'countsOf(bytes32)(uint32[6])' 0xSUBJECT --rpc-url https://sepolia.base.org
```

Orden: contacto compartido, devolución confirmada, solicitud sin responder, venta terminada, servicio terminado, opinión recibida. La app lee de Postgres y no necesita el RPC; el contrato sirve para comprobar que KOY no altera la cuenta. Promedios y puntajes se calculan fuera de la cadena.

## Riesgos y salida

- **Censura:** el relayer no es obligatorio; una firma o una prueba se puede enviar desde cualquier cartera. Pausar detiene altas nuevas, no borra hechos.
- **Confianza en el emisor:** KOY firma los hechos. La cadena demuestra que los firmó y cuándo, no que sean ciertos.
- **Privacidad:** solo hay seudónimos, tipo de hecho y hora. El código de un perfil sale de su cuenta pública: quien conozca la cuenta encuentra sus hechos. La hora puede correlacionarse con actividad pública. Con pocos miembros, un respaldo "anónimo" tiene un conjunto de anonimato pequeño.
- **Dueño:** una llave SLH-DSA de pruebas. Antes de una red principal debe repartirse entre varias personas.
- **Verificadores propios y de p00rtal:** sin ceremonia de confianza, pero sin auditoría.
- **Un miembro, una cuenta bancaria:** la API decide quién entra. Las pruebas necesitan la lista completa de miembros, así que no agregues miembros fuera de la API.

## Probar

```bash
make contracts-test           # con firmas y pruebas reales
make circuit-test             # el circuito
make onchain-e2e              # navegador, API, relayer y contratos en un fork local
slither contracts
```

## Desplegar

```bash
cast wallet import koy-deployer --interactive
cargo build --release -p koy-sign
target/release/koy-sign keygen dueno.key && target/release/koy-sign keygen emisor.key   # guárdalas fuera del repositorio
export PQ_OWNER=$(target/release/koy-sign public dueno.key) PQ_ISSUER=$(target/release/koy-sign public emisor.key) ACCOUNT=koy-deployer
make contracts-deploy-testnet
```

El script rechaza cualquier red que no sea Base Sepolia y un dueño igual al emisor. Copia las dos direcciones a `infra/app.env` y `infra/relayer.env`.

Verificar el código (publica las fuentes en Sourcify):

```bash
cd contracts
forge verify-contract --chain 84532 --verifier sourcify DIRECCION src/pq/KoyAttestationsPQ.sol:KoyAttestationsPQ
forge verify-contract --chain 84532 --verifier sourcify DIRECCION src/pq/KoyMembersPQ.sol:KoyMembersPQ
```

Despliegue actual: [deployments/84532.json](deployments/84532.json).

Qué es poscuántico y qué no: [POSTQUANTUM.md](../docs/POSTQUANTUM.md).
