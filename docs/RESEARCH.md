# Investigación

Consultado en diciembre de 2026.

## Pey

- `POST /codi/qr` recibe pesos con decimales, concepto de hasta 40 caracteres y vencimiento de 0 o desde 360 segundos. KOY convierte centavos a texto decimal sin usar coma flotante.
- **No hay llave de idempotencia.** KOY guarda el cobro antes de llamar y no repite a ciegas si la respuesta se pierde.
- **Un QR se puede pagar varias veces** hasta que vence. KOY acepta el primero y marca los demás como extra.
- Los webhooks siguen Standard Webhooks (HMAC-SHA256).
- No hay sandbox. Las cuentas tardan hasta 5 días hábiles en activarse.
- No hay reembolsos por API (términos, 2.7).

## Hackathon

- Las bolsas de Shopify y WordPress piden AWS CDK, Lambda en Python y DynamoDB. KOY no cumple y compite por los premios generales.

## Onchain

- Guía usada: ethskills.com. De ahí salen el máximo de tres contratos, hechos onchain y puntajes fuera, y la tabla de transiciones.
- La versión anterior usaba Semaphore v4 (Groth16) en Base Sepolia. Se cambió por un STARK: ver [POSTQUANTUM.md](POSTQUANTUM.md).
- Las cuentas públicas de prueba de Anvil tienen código delegado en Base Sepolia. En un fork hay que usar llaves nuevas.

## Puntos de encuentro

- Diez lugares tomados de OpenStreetMap. Las coordenadas de Reforma 222, Alameda Central y Parque México vienen de elementos internos y hay que corregirlas a mano.
