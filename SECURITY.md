# Seguridad

## Reportar un problema

Usa "Report a vulnerability" en la pestaña Security del repositorio. Si no puedes, escribe a [@0xoucan](https://x.com/0xoucan) para acordar un canal, sin detalles en público. No abras un issue público ni incluyas datos de otras personas. Es un proyecto sin presupuesto: no hay recompensas.

## Estado

KOY 0.1.0 **no tiene auditoría externa** ni verificación formal. Son poscuánticos el intercambio de llaves del contacto y las reglas de los contratos ([detalle](docs/POSTQUANTUM.md)); KOY en conjunto no lo es. No es un depósito en garantía: un pago CoDi y la entrega de un contacto son dos pasos separados.

## Lo que sí hace

- Un cobro se marca pagado solo con un webhook firmado por Pey o con una consulta a Pey, y solo si coinciden monto, cuenta receptora y modo. El navegador nunca decide.
- Las llaves de Pey, la de firma y la del relayer viven en el servidor. La app no contiene ninguna.
- La CLABE se envía a Pey y solo se guardan los últimos 4 dígitos.
- El contacto se cifra en el teléfono de quien vende (X-Wing, es decir ML-KEM-768 junto con X25519; XChaCha20-Poly1305; firma Ed25519) para una sola solicitud. Quien grabe hoy ese mensaje tendría que romper los dos algoritmos para leerlo después.
- Quien vende comprueba la firma de las llaves del comprador. Si el servidor oculta la llave poscuántica para forzar el cifrado anterior, la app se niega a compartir el contacto.
- En Android, la clave de la cuenta se cifra con una llave de Android Keystore. Los respaldos del sistema están apagados.
- El relayer acepta tres tareas con formato fijo. No puede recibir calldata libre ni mandar ETH, y tiene topes de gas, tarifa y gasto diario.

## Límites conocidos

- **Qué no es poscuántico:** las firmas Ed25519 de cuentas, sobres y llaves; las firmas de las transacciones y la red Base misma (ECDSA). Una computadora cuántica capaz permitiría suplantar cuentas desde ese momento, no leer los contactos ya enviados con el formato nuevo. La conexión HTTPS depende del servidor y del navegador: no la contamos.
- **Contratos y circuito sin auditoría:** el verificador STARK, su circuito y el verificador SLH-DSA en Solidity pasan nuestras pruebas y los vectores de NIST, nada más. Solo red de pruebas, sin dinero.
- **Emisor:** la cadena demuestra qué firmó KOY y cuándo, no que sea cierto.
- **Formato anterior:** si la app de quien compra o de quien vende es anterior a la llave híbrida, el contacto viaja con X25519 solo (`v: 1`). También los contactos enviados antes del cambio. Un servidor malicioso que guardó la llave vieja de una cuenta, con su firma, todavía puede presentarla.
- **Biblioteca sin auditoría independiente:** `@noble/post-quantum`. Por eso el cifrado es híbrido. X-Wing es un borrador del IETF; ML-KEM es el estándar FIPS 203.
- **Respaldo:** las llaves salen de la clave de respaldo. Quien la tenga lee todo, con o sin computadora cuántica.
- **PWA:** la clave queda en el almacenamiento del navegador. Un script malicioso o un equipo compartido podría leerla. La app de Android es la opción segura.
- **Android:** no hay detección de root ni atestación del dispositivo. Los términos de Pey (5.5) las piden para apps móviles; ver [docs/BLOCKERS.md](docs/BLOCKERS.md).
- **Base de ventas sin cifrar:** SQLite queda protegido por el aislamiento de apps de Android, no por cifrado propio.
- **Servidor web comprometido:** podría entregar una PWA alterada. El APK firmado no tiene ese problema.
- **Recuperación:** solo con la clave de respaldo. Si se pierde, se pierden cuenta y reputación.
- **Activación:** demuestra un pago desde una cuenta bancaria. Una persona con varias cuentas bancarias puede tener varias cuentas KOY.
