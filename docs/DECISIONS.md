# Decisiones

| Decisión | Razón | Costo aceptado |
|---|---|---|
| Tauri 2 con la misma interfaz web | Un solo código para APK y PWA; lógica de ventas en Rust | El WebView de teléfonos viejos limita |
| Ventas en SQLite local, sin sincronizar | Una tienda debe vender sin internet y sus ventas son suyas | Cambiar de teléfono no mueve el inventario |
| Postgres como cola de trabajos | Un servicio menos. Webhook y hecho de reputación se guardan en la misma transacción | Menos rendimiento que un broker; sobra para esto |
| Cobro decidido por una función pura (`koy_core::judge`) | Se prueba sin red ni base | Ninguno |
| La cuenta es un par de llaves | No pedimos correo ni teléfono | Perder la clave es perder la cuenta |
| Una cuenta bancaria activa una cuenta | Encarece crear perfiles falsos | Excluye a quien no tiene banco de publicar; puede vender en efectivo |
| Contacto cifrado en el dispositivo | El servidor no puede filtrar lo que no puede leer | No podemos revisar que el dato sea correcto; para eso hay disputa y reputación |
| Cifrado híbrido X-Wing (ML-KEM-768 y X25519) | Sigue siendo seguro si falla uno de los dos; combinación publicada, no propia | Llave de 1216 bytes y 1120 más por mensaje; biblioteca sin auditoría independiente |
| La llave híbrida se anuncia en el bit de la llave X25519 que el algoritmo ignora | Las apps anteriores siguen funcionando y el servidor no puede ocultar la llave nueva | Un detalle poco común, explicado en el código |
| Dos contratos, solo hechos y pertenencia | Lo demás no gana nada con ser público | La reputación depende de que KOY firme con honestidad |
| Circuito STARK propio en lugar de Semaphore | Solo usa funciones hash: sin ceremonia y diseñado para resistir a una computadora cuántica | Sin auditoría; prueba de 120 KB y 9.5 millones de gas |
| Firmas SLH-DSA (FIPS 205) para hechos, altas y dueño | Estándar de NIST basado solo en hashes; su llave pública cabe en 32 bytes | Firma de 7,856 bytes; casi un millón de gas por hecho |
| El código de un perfil en la cadena se calcula desde su cuenta | Cualquiera comprueba de quién es un registro sin creerle a KOY | Quien conozca una cuenta puede buscar sus hechos |
| Relayer en otro servidor, con tareas fijas | Si cae, los cobros siguen; si lo roban, no hay datos personales | Dos servidores |
| Sin CURP ni "identidad verificada" | No hay proveedor autorizado contratado | Solo decimos "activó con un banco" |
| Sin correo, analítica ni cookies | Cada dato guardado es un riesgo | Menos métricas de uso |
| Sin webhooks salientes en 0.1 | Hacerlos mal abre SSRF y entregas perdidas | Quien integra consulta el estado |
