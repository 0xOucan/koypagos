# Contratos

Solidity 0.8.28, OpenZeppelin 5.7, Foundry. Red: Base Sepolia. Sin auditoría externa, sin fondos: ningún contrato recibe ni guarda ETH o tokens.

## Transiciones

| Función | Quién la llama | Por qué la llama | Si nadie la llama |
|---|---|---|---|
| `KoyAttestations.attest` | Cualquiera con una firma EIP-712 del emisor. En la práctica, el relayer | KOY lo paga para que la reputación se pueda comprobar | El hecho sigue en Postgres con estado pendiente. Cualquiera con la firma puede enviarlo |
| `KoyAttestations.revoke` | Un emisor activo o el dueño, con el hecho y su firma original | Corregir un hecho equivocado; lo resta del perfil | La constancia sigue vigente |
| `KoyMembers.addMember` | Cualquiera con firma del emisor | Dar de alta a una cuenta activada | Esa persona no puede respaldar lugares todavía |
| `KoyMembers.endorse` | Cualquiera con una prueba Semaphore válida | Respaldar un lugar sin decir quién es | No se suma el respaldo |
| `setIssuer`, `pause`, `unpause` | Dueño | Cambiar una llave comprometida o frenar | Todo sigue igual |

## Leer un perfil

Cada perfil ocupa un solo espacio de almacenamiento con seis contadores `uint32`. Se lee con una llamada, sin indexador ni búsqueda de eventos (los RPC públicos limitan ese rango):

```bash
curl https://api.TU-SERVIDOR/v1/reputation/CUENTA     # trae "subject"
cast call REGISTRO 'countsOf(bytes32)(uint32[6])' 0xSUBJECT --rpc-url https://sepolia.base.org
```

Orden: contacto compartido, devolución confirmada, solicitud sin responder, venta terminada, servicio terminado, opinión recibida. La app lee de Postgres y no necesita el RPC; el contrato sirve para comprobar que KOY no altera la cuenta. Promedios y puntajes se calculan fuera de la cadena.

## Riesgos y salida

- **Censura:** el relayer no es obligatorio; una firma o una prueba se puede enviar desde cualquier cartera. Pausar detiene altas nuevas, no borra hechos.
- **Confianza en el emisor:** KOY firma los hechos. La cadena demuestra que los firmó y cuándo, no que sean ciertos.
- **Privacidad:** solo hay identificadores HMAC, tipo de hecho y hora. La hora puede correlacionarse con actividad pública. Con pocos miembros, un respaldo "anónimo" tiene un conjunto de anonimato pequeño.
- **Dueño:** cuenta simple de pruebas. Antes de una red principal debe pasar a un multisig.
- **Semaphore:** dependemos de su verificador y de su ceremonia de confianza.
- **Un miembro, una cuenta bancaria:** la API decide quién entra. Las pruebas necesitan la lista completa de miembros, así que no agregues miembros fuera de la API.

## Probar

```bash
make contracts-test           # unitarias y fuzz
make contracts-test FORK=1    # incluye una prueba ZK real contra Semaphore en Base Sepolia
make onchain-e2e              # navegador, API, relayer y contratos en un fork local
slither contracts
```

## Desplegar

```bash
cast wallet import koy-deployer --interactive
export CONTRACT_OWNER=0x... ATTESTER_ADDRESS=0x... ACCOUNT=koy-deployer
make contracts-deploy-testnet
```

El script rechaza cualquier red que no sea Base Sepolia y un dueño igual al emisor. Copia las dos direcciones a `infra/app.env` y `infra/relayer.env`.

Verificar el código (publica las fuentes en Sourcify):

```bash
cd contracts
forge verify-contract --chain 84532 --verifier sourcify DIRECCION src/KoyAttestations.sol:KoyAttestations
forge verify-contract --chain 84532 --verifier sourcify DIRECCION src/KoyMembers.sol:KoyMembers
```

Despliegue actual: [deployments/84532.json](deployments/84532.json).

`KoyMembersPQ` es un experimento con pruebas poscuánticas, sin auditar y fuera de la app: ver [POSTQUANTUM-MEMBERS.md](../docs/POSTQUANTUM-MEMBERS.md).
