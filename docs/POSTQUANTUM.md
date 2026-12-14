# Qué es poscuántico en KOY

Los contratos de KOY aceptan un hecho, un alta, un respaldo o una orden del dueño solo con firmas y pruebas basadas en funciones hash. Corren en Base Sepolia, con el código verificado en Blockscout. **Nada de esto tiene auditoría.**

| Parte | ¿Diseñada para resistir una computadora cuántica? |
|---|---|
| Firma de cada hecho de reputación, de las altas y del dueño | Sí: SLH-DSA-SHA2-128s, estándar FIPS 205 |
| Respaldo anónimo y voto único | Sí: STARK sobre Keccak-256 y Poseidon2 |
| Llaves que cifran el contacto | Sí, híbrido: ML-KEM-768 y X25519. Ver [SECURITY.md](../SECURITY.md) |
| Firmas de las cuentas de KOY (Ed25519) | **No** |
| La red Base, sus transacciones y quién paga el gas | **No.** Usan ECDSA |

Quien rompa ECDSA podría gastar el gas del relayer o atacar la red misma, pero no hacer que estos contratos acepten un hecho que KOY no firmó.

## Comprobar la reputación de un vendedor

1. La cuenta (`koy_...`) es un hash de la llave del vendedor. Los mensajes de esa cuenta van firmados con esa llave.
2. El código en el contrato es `keccak256("koy:subject:" + cuenta)`. La app lo calcula en el teléfono; no lo toma del servidor.
3. `countsOf(código)` en el contrato devuelve sus hechos. El botón **Comprobar en blockchain** lo lee directo de un nodo público.

Una cuenta nueva empieza en cero: no se escribe nada hasta su primer hecho. Los registros no se editan ni se borran. KOY puede anular uno equivocado con `revoke`; baja el contador, y la anulación queda a la vista junto al registro original.

## Respaldo anónimo: qué se demuestra

"Conozco la llave de una hoja de este árbol de miembros, y este es mi anulador para este lugar." La prueba no dice cuál hoja. El anulador depende solo de la llave y del lugar: el contrato rechaza el segundo. Circuito: [`air.rs`](../crates/koy-members-stark/src/air.rs). Contrato: [`KoyMembersPQ.sol`](../contracts/src/pq/KoyMembersPQ.sol).

**Seguridad de la prueba:** 62 bits demostrados (decodificación única). Unos 101 con la lectura de Johnson, que es una pregunta abierta para este tipo de FRI. Las cuentas son las del kit de p00rtal con el tamaño de este circuito, y son clásicas: frente a Grover, la búsqueda sobre los hashes rinde menos bits.

## Qué está probado

- Circuito, 21 pruebas de Rust: pruebas honestas en varias posiciones del árbol y en un árbol lleno. Se rechazan llaves ajenas, caminos falsos, cada uno de los 24 valores públicos cambiado, 13 trazas deshonestas, un segundo anulador del mismo miembro y 250 bytes cambiados a lo largo de la prueba.
- Al quitar la restricción que une el anulador con la hoja, la prueba de "voto doble" falla. O sea, esa prueba sí detecta el hueco.
- Rust y Solidity dan el mismo veredicto en 571 casos: 4 válidos y 567 rechazados.
- Contrato, 8 pruebas: un respaldo por lugar, otro lugar sí, otra cadena no, raíz vencida no, altas solo con firma del emisor, y el árbol igual a uno reconstruido desde cero.
- Firma SLH-DSA en Solidity: los 28 casos oficiales de NIST con el veredicto correcto, 40 firmas al azar de la biblioteca de Rust aceptadas y 491 alteraciones rechazadas.
- Registro de hechos, 9 pruebas: firma ajena, dato cambiado, otra cadena, otro contrato, repetición y anulación.
- Navegador, API, relayer y contrato, de punta a punta: un hecho, una opinión, un alta y un respaldo confirmados en Base Sepolia, con contadores iguales en la base y en el contrato. Repetir cada transacción o cambiarle un bit hace que el contrato la rechace. Direcciones y transacciones en [`84532.json`](../contracts/deployments/84532.json).

## Costos medidos

| | |
|---|---|
| Respaldar | 9.5 millones de gas, en una sola transacción |
| Registrar un hecho | 0.96 millones de gas |
| Alta de un miembro | 1.2 a 1.5 millones de gas |
| Firma | 7,856 bytes |
| Tamaño de la prueba | 115 a 121 KB |
| Crear la prueba | 1.6 a 10 s nativo y 2.2 a 5 s en WebAssembly, en una PC con mucha carga |
| Verificarla fuera de la cadena | cerca de 0.1 s |
| Módulo para el navegador | 446 KB |

La transacción queda cerca del límite de 128 KB que aceptan muchos nodos.

## Repetir las pruebas

```bash
make contracts-test circuit-test onchain-e2e
```

`cargo run --release --bin members-gen` regenera el verificador de Solidity. `members-fixtures corpus` regenera los casos. El código de terceros está en [`crates/vendor`](../crates/vendor/README.md).

`scripts/build-members-wasm.sh` regenera el módulo del navegador.

## Qué falta

- Medir la prueba en teléfonos modestos.
- Una auditoría externa antes de cualquier uso con valor.
- Firmas poscuánticas para las cuentas.
