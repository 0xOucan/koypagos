# Código de terceros

`p00r-stark/` es una copia de `crates/p00r-stark` del kit de auditoría de p00rtal
(github.com/p00rtal/audit-kit, commit `4b7f86188aecbe1255c5823f9b05ba74a562e8a2`), con licencia
MIT o Apache-2.0, a elegir: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE). No está auditado. Único cambio: `serde` acepta cualquier versión 1, porque la fijada se retiró de crates.io.

Del mismo commit y con la misma licencia:

- `contracts/src/pq/vendor/StarkVerifier5.sol` y `BabyBear5.sol`, sin cambios.
- `contracts/src/pq/vendor/Poseidon2BB24Hasher.sol`, generado; solo cambian la versión de Solidity y los comentarios.
- `crates/koy-members-stark/src/{poseidon2,evalgen,solidity}.rs`, adaptados; cada archivo dice qué cambió.

El enunciado, su circuito (`air.rs`), el árbol, el contrato `KoyMembersPQ` y las pruebas son de KOY.
