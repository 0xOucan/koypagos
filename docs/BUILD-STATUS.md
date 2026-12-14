# Estado de la versión 0.1.0

Actualizado el 13 de diciembre de 2026. Cada "sí" viene de una ejecución, no de una lectura del código.

## Resultados

| Comprobación | Resultado |
|---|---|
| `cargo test --workspace` | 42 pasan: dinero 7, punto de venta 10, API 7 unitarias y 15 de integración con Postgres, relayer 3 |
| `pnpm -r test` | 21 pasan: cifrado 7, SDK 6, web 8 |
| Contratos | 9 unitarias y fuzz (1000 casos cada una), 5 de fork con una prueba ZK real |
| Slither | 0 hallazgos en los contratos propios. No es una auditoría |
| `make e2e` | 6 pasan: venta sin internet, cobro y recuperación, contacto pagado y cifrado, botón Atrás, WCAG AA automático en claro y oscuro |
| `tests/android/smoke.py` | 4 pasan en emulador Android 14 con el APK de producción x86_64 |
| `make testnet-smoke` | Pasa contra Base Sepolia real con contenedores Podman. Los contadores del perfil coinciden entre base y contrato |
| `scripts/examples-test.sh` | Los 5 ejemplos terminan |

## Funciona

- Punto de venta sin internet en navegador y Android (emulador): productos, cobro en efectivo, cambio, existencias.
- Clave de la cuenta en Android Keystore; sobrevive a reinicios.
- Cobro CoDi **en modo demo**, con recuperación si se cierra la app.
- Mercado, ofertas, contacto cifrado, reputación.
- Reputación y respaldos anónimos escritos en Base Sepolia.

## Parcial

- **CoDi real:** la integración sigue el contrato publicado de Pey y se probó contra un servidor simulado. **Nunca se ha llamado a la API real de Pey ni se ha hecho un pago real.**
- **Accesibilidad:** pasa la revisión automática. Falta probar con TalkBack y con personas mayores.
- **Servidores:** imágenes construidas y configuración validada. Caddy, WireGuard, `deploy.sh` y `backup.sh` no se han ejecutado en un servidor.
- **Reportes del mercado:** se guardan, pero no hay panel para atenderlos.

## Sin probar

- El APK arm64 en un teléfono de verdad; el escáner con cámara; la vibración.
- El flujo de CI en GitHub.

## No está hecho

CURP, prueba ZK de pago, reembolsos verificados, SDK de Rust, webhooks salientes, traducciones, detección de root, compilación reproducible comprobada por terceros.

## Artefactos

- APK: `release/koy-0.1.0.apk`, arm64, 12.6 MB, sin permisos de ubicación ni contactos.
  SHA-256 `4dc552a0332a2b9477bcb4b728c982e395b4f80903ffeb184e344349681a676c`
- Contratos: [contracts/deployments/84532.json](../contracts/deployments/84532.json)
