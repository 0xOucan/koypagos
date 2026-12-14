# Estado de la versión 0.1.0

Actualizado el 14 de diciembre de 2026. Cada "sí" viene de una ejecución, no de una lectura del código.

## Resultados

| Comprobación | Resultado |
|---|---|
| `cargo test --workspace` | 43 pasan: dinero 7, punto de venta 10, API 7 unitarias y 16 de integración con Postgres, relayer 3 |
| `pnpm -r test` | 21 pasan: cifrado 7, SDK 6, web 8 |
| Contratos | 9 unitarias y fuzz (1000 casos cada una), 5 de fork con una prueba ZK real |
| Slither | 0 hallazgos en los contratos propios. No es una auditoría |
| `make e2e` | 7 pasan: venta sin internet, alta de producto con escáner, cobro y recuperación, contacto pagado y cifrado, botón Atrás, WCAG AA automático en claro y oscuro |
| `tests/android/smoke.py` | 4 pasan en emulador Android 14 con el APK de producción x86_64 |
| `make testnet-smoke` | Pasa contra Base Sepolia real con contenedores Podman. Los contadores del perfil coinciden entre base y contrato |
| CI en GitHub | Pasa completo |
| `scripts/examples-test.sh` | Los 5 ejemplos terminan |

## Funciona

- Punto de venta sin internet en navegador y Android (emulador): productos, cobro en efectivo, cambio, existencias.
- Clave de la cuenta en Android Keystore; sobrevive a reinicios.
- **Cobro CoDi real desde la tablet Android:** el 14 de diciembre de 2026 la app generó un QR de $0.01 con el servidor público y la API de Pey. Se pagó con CoDi, el servidor lo confirmó 8 segundos después y la tablet mostró "Pago CoDi confirmado". La confirmación llegó al consultar a Pey, no por webhook.
- Recuperación del cobro si se cierra la app (probada en modo demo).
- Mercado, ofertas, contacto cifrado, reputación.
- Reputación y respaldos anónimos escritos en Base Sepolia.

- https://koypagos.xyz, https://app.koypagos.xyz y https://api.koypagos.xyz: las 6 pruebas de navegador pasan contra ellos, y el relayer confirmó dos eventos en Base Sepolia.

## Parcial

- **CoDi real:** el 13 de diciembre de 2026 se cobró **$0.01 de verdad** con la API de Pey, desde una API local: cuenta registrada y activa, QR generado, pagado con Spin by OXXO y marcado como pagado por KOY al consultar a Pey. La app de Santander leyó el mismo QR pero rechazó el pago; no sabemos la causa. **Falta probar el webhook real.** Mientras, el servidor consulta a Pey cada 10 segundos durante los primeros minutos.
- **Accesibilidad:** pasa la revisión automática. Falta probar con TalkBack y con personas mayores.
- **Contacto pagado con dinero real:** el anuncio de prueba está publicado y su vendedor automático está en línea, pero nadie ha completado aún ese flujo con un pago real. En modo demo pasa completo.
- **Servidores:** en línea desde el 13 de diciembre de 2026 y con **cobros reales de $0.01 como máximo** desde el 14. Solo cobran las cuentas de koy., hacia la cuenta de pruebas que publica Pey. Con HTTPS, cortafuegos y WireGuard entre los dos. Falta probar `backup.sh` y una restauración.
- **Reportes del mercado:** se guardan, pero no hay panel para atenderlos.

## Sin probar

- El APK está instalado y abre en una tablet Samsung con Android 16. Faltan el escáner con cámara, la vibración y TalkBack.

## No está hecho

CURP, prueba ZK de pago, reembolsos verificados, SDK de Rust, webhooks salientes, traducciones, detección de root, compilación reproducible comprobada por terceros.

## Artefactos

- APK: `release/koy-0.1.0.apk`, arm64, 12.6 MB, sin permisos de ubicación ni contactos.
  SHA-256 `8f6713e06f32d66980309ca776e748c41d0c48acf19d1174d2b9e3e41e948aa6`
- Contratos: [contracts/deployments/84532.json](../contracts/deployments/84532.json)
