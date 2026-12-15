# Estado de la versión 0.1.0

Actualizado el 14 de diciembre de 2026. Cada "sí" viene de una ejecución, no de una lectura del código.

## Resultados

| Comprobación | Resultado |
|---|---|
| `cargo test --workspace` | 46 pasan: firma SLH-DSA 1, dinero 7, punto de venta 10, API 8 unitarias y 17 de integración con Postgres, relayer 3 |
| `pnpm -r test` | 39 pasan: cifrado y respaldos 24 (con vectores de NIST para ML-KEM-768 y del borrador de X-Wing), SDK 6, web 9 |
| Contratos | 21 pasan, con firmas SLH-DSA y pruebas STARK reales y los 28 vectores de NIST. Circuito: 21. Los contratos están en Base Sepolia, verificados en Blockscout |
| Slither | Sin hallazgos de gravedad alta ni media en los contratos propios; quedan avisos por el uso de ensamblador, la hora del bloque y una llamada de bajo nivel. No es una auditoría |
| `make e2e` | 7 pasan: venta sin internet, alta de producto con escáner, cobro y recuperación, contacto pagado y cifrado, botón Atrás, WCAG AA automático en claro y oscuro |
| `KOY_WIPE_DEVICE=yes tests/android/smoke.py` (borra los datos de la app: solo en emulador) | 4 pasan en emulador Android 14 con el APK de producción x86_64 |
| `make testnet-smoke` | Pasa contra Base Sepolia real con contenedores Podman. Los contadores del perfil coinciden entre base y contrato |
| CI en GitHub | Pasa completo |
| `scripts/examples-test.sh` | Los 5 ejemplos terminan |

## Funciona

- Punto de venta sin internet en navegador y Android (emulador): productos, cobro en efectivo, cambio, existencias.
- Clave de la cuenta en Android Keystore; sobrevive a reinicios.
- **Cobro CoDi real desde la tablet Android:** el 14 de diciembre de 2026 la app generó un QR de $0.01 con el servidor público y la API de Pey. Se pagó con CoDi, el servidor lo confirmó 8 segundos después y la tablet mostró "Pago CoDi confirmado". La confirmación llegó al consultar a Pey, no por webhook.
- **Contacto pagado con dinero real:** el mismo día, desde la tablet, se pagó $0.01 por el contacto del anuncio de prueba. El vendedor automático lo entregó cifrado 7 segundos después, la tablet lo abrió, se publicó una opinión, y los dos hechos quedaron en Base Sepolia ([contacto](https://base-sepolia.blockscout.com/tx/0x1c8fbee8bdd4af646206d3bcc4817d6652cea8dd16dba0574069fb397aed4c9d), [opinión](https://base-sepolia.blockscout.com/tx/0x8ba0cca9494ed8a6bf5878b64b75506e710d1d5f03cb1efb4499619ab9ce6253)). La cuenta de la tablet ya estaba activada por el operador: falta probar con dinero real el pago de activación de una cuenta nueva.
- Recuperación del cobro si se cierra la app (probada en modo demo).
- Mercado, ofertas, contacto cifrado, reputación.
- Cifrado híbrido del contacto (ML-KEM-768 y X25519), en modo demo y en navegador: una app nueva recibe `v: 2`, una anterior sigue recibiendo `v: 1`, y una sesión vieja publica la llave nueva al abrir la app. No probado en Android ni con dinero real.
- Reputación y respaldos anónimos con firmas y pruebas poscuánticas, escritos en Base Sepolia. También dentro de la app de Android, en emulador con un servidor demo: la prueba se creó y se aceptó, y la segunda se rechazó. Tardó de 14 a 22 s con la computadora muy cargada; en un teléfono real no está medido.

- https://koypagos.xyz, https://app.koypagos.xyz y https://api.koypagos.xyz: las 6 pruebas de navegador pasan contra ellos, y el relayer confirmó dos eventos en Base Sepolia.

## Parcial

- **CoDi real:** el 13 de diciembre de 2026 se cobró **$0.01 de verdad** con la API de Pey, desde una API local: cuenta registrada y activa, QR generado, pagado con Spin by OXXO y marcado como pagado por KOY al consultar a Pey. La app de Santander leyó el mismo QR pero rechazó el pago; no sabemos la causa. **Falta probar el webhook real.** Mientras, el servidor consulta a Pey cada 10 segundos durante los primeros minutos.
- **Accesibilidad:** pasa la revisión automática. Falta probar con TalkBack y con personas mayores.
- **Servidores:** en línea desde el 13 de diciembre de 2026 y con **cobros reales de $0.01 como máximo** desde el 14. Solo cobran las cuentas de koy., hacia la cuenta de pruebas que publica Pey. Con HTTPS, cortafuegos y WireGuard entre los dos. Falta probar `backup.sh` y una restauración.
- **Reportes del mercado:** se guardan, pero no hay panel para atenderlos.

## Sin probar

- El APK está instalado y abre en una tablet Samsung con Android 16. El escáner con cámara cerraba la app en la versión optimizada; ya se corrigió y se probó en emulador con cámara virtual. Falta leer un código real en la tablet, la vibración y TalkBack.

## No está hecho

CURP, prueba ZK de pago, reembolsos verificados, SDK de Rust, webhooks salientes, traducciones, detección de root, compilación reproducible comprobada por terceros.

## Artefactos

- APK: `release/koy-0.1.0.apk`, arm64, 9.6 MB, sin permisos de ubicación ni contactos.
  SHA-256 `0b225a6d56c792d5e3dd06745ea5b7d88320e912f16d40b6d5dc45517f60efd3`
- Contratos: [contracts/deployments/84532.json](../contracts/deployments/84532.json)
