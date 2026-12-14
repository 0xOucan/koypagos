# Tareas

El detalle de pruebas está en [docs/BUILD-STATUS.md](docs/BUILD-STATUS.md). Lo que depende de terceros, en [docs/BLOCKERS.md](docs/BLOCKERS.md).

## P0

- [x] Punto de venta: productos, existencias, efectivo, cambio, corte de caja, exportar ventas (web)
- [x] Uso sin internet en PWA
- [x] APK firmado
- [x] APK probado en emulador: venta, reinicio, Keystore, botón Atrás
- [ ] APK probado en un teléfono: escáner con cámara, TalkBack
- [x] Cobro CoDi: creación, webhook firmado, conciliación, recuperación (con Pey simulado)
- [ ] Cobro CoDi real
- [x] API REST, OpenAPI, SDK de TypeScript y ejemplos
- [x] Sitio público y referencia de API, listos para desplegar
- [ ] Sitio en línea

## P1

- [x] Mercado, ofertas, reportes y fotos sin metadatos
- [x] Activación con un pago bancario
- [x] Pagar por ver un contacto, cifrado de extremo a extremo
- [x] Reputación por hechos y relayer
- [x] Contratos en Base Sepolia
- [x] Puntos de encuentro
- [ ] Revisión humana de los puntos de encuentro
- [ ] Panel para atender reportes (hoy se leen en la base)

## P2

- [x] Respaldo anónimo con prueba de conocimiento cero (STARK)
- [x] Firmas SLH-DSA para hechos y altas
- [ ] Prueba ZK de pago, CURP, reembolsos verificados, SDK de Rust
