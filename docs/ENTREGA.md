# Entrega: Hackatón México 2026

## Nombre

koy. — El mercado del barrio donde el spam no entra

## Resumen

koy. es un mercado de barrio de código abierto donde ver el contacto de un vendedor cuesta desde un centavo. Para un vecino no es nada; para quien manda spam a miles, deja de ser negocio. Se paga con CoDi, de banco a banco, con la API de Pey. El teléfono viaja cifrado de extremo a extremo, la reputación se comprueba en blockchain, con firmas poscuánticas, y las pruebas de conocimiento cero permiten recomendar un lugar sin revelar quién lo hizo. Incluye un punto de venta con letra grande que vende sin internet. koy. nunca custodia el dinero.

## Descripción

**El problema.** Publicar tu teléfono en un anuncio atrae spam y estafas. Esconderlo hace que nadie te encuentre.

**Qué hace.** En koy. el contacto tiene una puerta de un centavo. Doña Lupita busca quién arregle su bici, paga $0.01 desde la app de su banco y Don Chuy le comparte su teléfono cifrado. Solo ella puede abrirlo; ni koy. puede leerlo. Después deja su opinión y pueden acordar verse en un lugar público. Si un vendedor cobra y no contesta en 48 horas, queda en su reputación.

**Cómo usa la API de Pey.** Cada contacto y cada venta con CoDi crea un cobro con `POST /codi/qr`, con su monto, concepto y vencimiento. koy. confirma el resultado con los datos de Pey: consulta las transacciones de ese QR y acepta su webhook firmado. Una captura de pantalla no cuenta. Al confirmarse el pago, el vendedor recibe el aviso para compartir su contacto, o la venta se cierra y se descuenta del inventario. Si el monto o la cuenta no coinciden, el cobro se aparta para revisión. El dinero va de banco a banco: koy. nunca lo custodia.

**También incluye.** Un punto de venta con letra grande, pensado para personas mayores: cobra en efectivo sin internet, calcula el cambio y hace el corte de caja.

**Una reputación que nadie puede borrar, con blockchain y firmas poscuánticas.**
- Cifrado de extremo a extremo (XChaCha20-Poly1305) con intercambio de llaves híbrido, clásico y poscuántico: X25519 y ML-KEM-768. Las firmas de las cuentas no son poscuánticas.
- Reputación: los hechos de cada vendedor se registran en Base Sepolia, una red de pruebas, y nadie puede borrarlos después. Cada hecho lleva una firma poscuántica (SLH-DSA, estándar FIPS 205) que el contrato comprueba. La app calcula el código del vendedor y lee el contrato sin pasar por el servidor de koy.
- Pruebas de conocimiento cero (STARK, solo funciones hash) para recomendar lugares de encuentro sin revelar quién. La red Base no es poscuántica y nada de esto tiene auditoría.

**Tecnología.** Rust, TypeScript, React, PostgreSQL, Android (Tauri) y Solidity. Licencia Apache 2.0.

## Cómo probarlo

Necesitas una computadora y un teléfono con la app de un banco que tenga CoDi. Son cobros **reales de $0.01**, van a la cuenta de pruebas que publica Pey y no se devuelven. No hay usuario ni contraseña: la cuenta se crea sola.

1. En la computadora abre https://app.koypagos.xyz y entra a **Mercado**.
2. Abre **Arreglo tu bici a domicilio (anuncio de prueba)** y toca **Ver contacto por $0.01**.
3. La primera vez se pide un pago de $0.01 para activar tu cuenta. Escanea el QR con la app de tu banco. Una cuenta bancaria activa una sola cuenta de koy.
4. Toca de nuevo **Pagar $0.01 con CoDi** y escanea el segundo QR. En total pagas dos centavos.
5. El pago se confirma solo, normalmente en unos 15 segundos. Un vendedor automático responde con un teléfono ficticio: ábrelo en **Más, Avisos, Ver contacto**.
6. Puedes calificarlo y ver su reputación en el anuncio.

**Punto de venta, sin pagar:** en **Inicio, Vender** agrega un producto y cobra en efectivo. Funciona aunque desconectes el internet.

Durante la prueba solo cobran con CoDi las cuentas de koy. El registro de otros vendedores se abrirá con la autorización de Pey. Para probar sin dinero, `make dev` abre la versión con pagos simulados y un aviso que lo dice.

## Componentes de terceros

El proyecto se construyó durante el hackatón. Usa estos componentes, cada uno con su licencia:

- **Pagos:** API de Pey, CoDi.
- **Servidor:** Rust, Axum, SQLx, PostgreSQL, Caddy, Standard Webhooks.
- **App:** React, Vite, Tailwind CSS, Tauri, Lucide.
- **Cifrado:** bibliotecas noble.
- **Blockchain:** Plonky3 y el verificador STARK de p00rtal, OpenZeppelin, Foundry, red de pruebas Base Sepolia.
- **Datos:** lugares de OpenStreetMap (ODbL).
- **Video:** voz sintética de Chatterbox (MIT) y HyperFrames.
- **Desarrollo:** asistido con inteligencia artificial.
