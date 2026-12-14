# Modelo de negocio

**Es una propuesta. Hoy koy. no cobra nada y este cobro no está programado.**

## En una frase

El vendedor decide cuánto cuesta ver su contacto y recibe ese dinero directo en su banco. koy. le cobra aparte unos centavos por cada contacto entregado: los primeros casi no cuestan, y paga más quien más vende.

## Quién paga qué

| Quién | Qué paga | A quién |
|---|---|---|
| Quien compra | El precio del contacto, desde $0.01 | Directo al banco del vendedor |
| Quien vende | La tarifa de koy. por contacto entregado | A koy., en un cobro aparte |
| Quien usa solo el punto de venta | Nada | |

koy. solo cuenta un contacto cuando el pago está confirmado **y** el vendedor ya lo compartió.

## Tarifa por contacto

Se cuenta por vendedor, desde su primer contacto.

| Contactos entregados | Tarifa de koy. | Total acumulado al final del tramo |
|---|---|---|
| 1 a 1,000 | $0.01 | $10 |
| 1,001 a 11,000 | $0.02 | $210 |
| 11,001 en adelante | $0.05 | sin tope |

Una vecina que vende tamales quizá nunca pase de $10 en toda su vida. Un negocio con miles de clientes paga 5 centavos.

## Por qué no se cobra en el mismo QR

Un QR de CoDi paga a una sola cuenta. Para partirlo, koy. tendría que recibir el dinero y repartirlo: dejaría de ser cierto que no lo tocamos, y las condiciones de la API de Pey prohíben las cuentas concentradoras (cláusula 5.4). Pedir dos QR por dos centavos espantaría a cualquiera.

Por eso el vendedor compra contactos por adelantado: **un solo cobro CoDi de $10 a la cuenta de koy. cubre los primeros 1,000**. Es el pago de un servicio: no es dinero guardado, no se transfiere ni se retira.

## ¿Alcanza?

Los dos servidores cuestan unos 0.96 USD al día, cerca de **$525 MXN al mes** (suponiendo 18 pesos por dólar; sin contar trabajo, soporte ni impuestos).

| Si todos los contactos fueran de | Contactos al mes para pagar los servidores |
|---|---|
| $0.01 | 52,500 |
| $0.02 | 26,250 |
| $0.05 | 10,500 |

Los centavos **no sostienen koy. al principio**. Su trabajo es frenar el spam y medir interés real. Lo que puede pagar las cuentas desde temprano son extras opcionales:

| Extra | Precio por probar | Para pagar los servidores |
|---|---|---|
| Destacar un anuncio una semana, siempre marcado como anuncio | $10 | 53 al mes |
| koy. negocio: varios teléfonos, respaldo en la nube, más uso de la API | $49 al mes | 11 negocios |

Son hipótesis: nadie ha pagado todavía estos precios.

## Lo que no se vende

- Datos personales, ni listas de contactos.
- Mejor reputación, o borrar una mala.
- El punto de venta básico, la letra grande y la accesibilidad: se quedan gratis.

## Riesgos

1. **El precio de Pey.** Su documentación dice que la API no tiene costo "por el momento" y sus términos piden avisar 30 días antes de cobrar. Cada contacto usa un cobro de Pey, así que si cuesta más que nuestra tarifa, perdemos dinero en cada uno. Regla: la tarifa de koy. nunca baja del costo de Pey.
2. **Permiso de Pey.** Generar cobros a favor de cuentas de terceros requiere su autorización previa y por escrito (cláusulas 3.3 y 5.4). Hace falta antes de operar con dinero real.
3. **Cuentas nuevas para volver al tramo barato.** La tarifa se cuenta por cuenta bancaria registrada, no por perfil.
4. **Facturación e impuestos.** koy. necesita una cuenta de negocio y emitir CFDI. Lo revisa una persona contadora.
5. **El mercado empieza vacío.** El punto de venta gratis da una razón para usar koy. todos los días mientras crece.

## Qué medir en un piloto

Un barrio, 20 vendedores, un mes: anuncios activos, contactos pagados por anuncio, cuántos se responden antes de 48 horas, reportes de spam, y cuántos vendedores pagarían $10 cuando se les acabe lo gratis.

Fuentes: [documentación de Pey](https://docs.pey.mx) y [términos de su API](https://pey.mx/legal/terminos-api), consultados el 14 de diciembre de 2026.
