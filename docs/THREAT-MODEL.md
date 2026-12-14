# Modelo de amenazas

Qué protegemos, en orden: dinero del comerciante, contactos de las personas, historial de ventas, reputación.

| Amenaza | Defensa | Probado | Riesgo que queda |
|---|---|---|---|
| Captura falsa de "ya pagué" | Solo cuenta la confirmación del proveedor | Sí | Ninguno conocido en la app |
| Webhook falso, viejo, alterado o repetido | Firma Standard Webhooks, ventana de tiempo, transacción única por pago | Sí | Robo del secreto del webhook |
| Pago de otro monto o a otra cuenta | Pasa a conciliación, no a pagado | Sí | Requiere una persona |
| Webhook perdido o Pey caído | Consulta periódica; no se vence un cobro sin respuesta de Pey | Sí, con Pey simulado | Demora |
| El mismo QR pagado dos veces | Se guarda como pago extra, no como otra venta | Sí, con Pey simulado | La devolución es manual |
| Demo confundida con dinero real | Modo explícito, QR que ningún banco lee, aviso fijo, fuera de las sumas | Sí | Ninguno conocido |
| Servidor curioso o base filtrada | Contactos cifrados de extremo a extremo, llaves con hash, CLABE sin guardar | Sí | Se ven montos, conceptos, anuncios y quién trató con quién |
| Servidor malicioso cambia la llave del comprador | Quien vende verifica la firma de esa llave contra el id de cuenta | Sí | Un servidor puede inventar un comprador completo |
| Alguien guarda los mensajes hoy para descifrarlos con una computadora cuántica | Llave de cada mensaje con ML-KEM-768 y X25519 juntos (X-Wing) | Sí, con vectores de NIST y del borrador de X-Wing | Contactos de apps anteriores (`v: 1`); las firmas no son poscuánticas |
| Servidor oculta la llave poscuántica para forzar el cifrado viejo | La llave X25519 firmada lleva una marca; sin la llave híbrida, quien vende se niega a cifrar | Sí | Puede presentar la llave que la cuenta firmó antes de actualizarse |
| Vendedor cobra y no entrega el contacto | Plazo de 48 h, hecho negativo que el vendedor no puede borrar | Sí | El dinero no se recupera por KOY |
| Cuentas falsas | Un pago desde una cuenta bancaria distinta por cuenta | Sí | Quien controla varias cuentas bancarias |
| Saber quién respaldó un lugar | Prueba ZK, petición sin sesión | Sí | La API ve la dirección IP; con pocos miembros se puede adivinar |
| Relayer comprometido | Tareas con formato fijo, firma del emisor, topes de gasto | Sí | Pierde el saldo de gas; puede demorar envíos |
| Llave del emisor robada | El dueño la retira y pausa | Contrato sí, simulacro no | Hechos falsos hasta el retiro |
| Teléfono perdido | Aislamiento de Android, clave en Keystore | Keystore en emulador | Con el teléfono desbloqueado se ve todo |
| XSS en la PWA | CSP estricta, sin HTML de usuarios, sin terceros | CSP activa en las pruebas | La clave está en el navegador |
| Ubicación en fotos | Se recodifica en el dispositivo y en el servidor | Servidor sí | Lo que se ve en la foto |
| Abuso de la API | Límite por dirección y por llave, tamaños máximos | Parcial | Ataques distribuidos |
| Encuentro peligroso | Lugares públicos, aviso claro | No aplica | KOY no puede garantizar seguridad |
