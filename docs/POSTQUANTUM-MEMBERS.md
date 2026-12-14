# Respaldos anónimos con pruebas poscuánticas (experimento)

`KoyMembersPQ` hace lo mismo que `KoyMembers`, respaldar un lugar una sola vez sin decir quién eres, pero la prueba es un STARK: solo usa funciones hash, sin emparejamientos ni curvas elípticas. Corre en Base Sepolia. **No está auditado y la app todavía no lo usa.**

## Qué se demuestra

"Conozco la llave de una hoja de este árbol de miembros, y este es mi anulador para este lugar." La prueba no dice cuál hoja. El anulador depende solo de la llave y del lugar: el contrato rechaza el segundo. Circuito: [`air.rs`](../crates/koy-members-stark/src/air.rs). Contrato: [`KoyMembersPQ.sol`](../contracts/src/pq/KoyMembersPQ.sol).

## Qué es poscuántico y qué no

| Parte | ¿Resiste una computadora cuántica? |
|---|---|
| Prueba de membresía y voto único | Diseñada para resistir: se apoya en Keccak-256 y Poseidon2 |
| Firma del emisor al dar de alta, y llaves del dueño | **No.** Son ECDSA |
| La red Base y sus transacciones | **No.** Usan ECDSA |

Por eso no decimos "contratos poscuánticos", sino "respaldos con una prueba poscuántica".

**Seguridad:** 62 bits demostrados (decodificación única). Unos 101 con la lectura de Johnson, que es una pregunta abierta para este tipo de FRI. Las cuentas son las del kit de p00rtal con el tamaño de este circuito, y son clásicas: frente a Grover, la búsqueda sobre los hashes rinde menos bits.

## Qué está probado

- Circuito, 20 pruebas de Rust: pruebas honestas en varias posiciones del árbol y en un árbol lleno. Se rechazan llaves ajenas, caminos falsos, cada uno de los 24 valores públicos cambiado, 13 trazas deshonestas, un segundo anulador del mismo miembro y 250 bytes cambiados a lo largo de la prueba.
- Al quitar la restricción que une el anulador con la hoja, la prueba de "voto doble" falla. O sea, esa prueba sí detecta el hueco.
- Rust y Solidity dan el mismo veredicto en 571 casos: 4 válidos y 567 rechazados.
- Contrato, 8 pruebas: un respaldo por lugar, otro lugar sí, otra cadena no, raíz vencida no, altas solo con firma del emisor, y el árbol igual a uno reconstruido desde cero.
- En Base Sepolia: un respaldo real aceptado y su repetición rechazada. Direcciones y transacciones en [`84532-pq.json`](../contracts/deployments/84532-pq.json). Los cinco miembros son de prueba y sus llaves son públicas.

## Costos medidos

| | |
|---|---|
| Respaldar | 9.5 millones de gas, en una sola transacción |
| Alta de un miembro | 0.2 a 0.4 millones de gas |
| Tamaño de la prueba | 115 a 121 KB |
| Crear la prueba | 1.6 a 10 s nativo y 2.2 a 5 s en WebAssembly, en una PC con mucha carga |
| Verificarla fuera de la cadena | cerca de 0.1 s |
| Módulo para el navegador | 446 KB |

La transacción queda cerca del límite de 128 KB que aceptan muchos nodos.

## Repetir las pruebas

```bash
make pq-test
```

`cargo run --release --bin members-gen` regenera el verificador de Solidity. `members-fixtures corpus` regenera los casos. El código de terceros está en [`crates/vendor`](../crates/vendor/README.md).

## Qué falta para conectarlo a la app

1. Derivar la llave de miembro de la llave maestra, separada de las demás, y publicar el nuevo compromiso al activar la cuenta.
2. Que la API firme altas para `KoyMembersPQ` y que la API y el relayer acepten una prueba de unos 120 KB. El límite de la API es hoy 64 KB.
3. Cargar el módulo WebAssembly en un *worker* y medirlo en teléfonos modestos.
4. Desplegar de nuevo con el emisor real. El contrato actual tiene miembros de prueba.
5. Una auditoría externa antes de cualquier uso con valor.
