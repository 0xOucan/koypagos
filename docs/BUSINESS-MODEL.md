# Modelo de negocio

**Es una propuesta. Hoy koy. no cobra nada y este cobro no está programado.**

## En una frase

El vendedor decide cuánto cuesta ver su contacto y recibe ese dinero directo en su banco. koy. le cobra aparte **5 centavos fijos por cada contacto entregado**. Los primeros 100 son gratis.

## Quién paga qué

| Quién | Qué paga | A quién |
|---|---|---|
| Quien compra | El precio del contacto, desde $0.01 | Directo al banco del vendedor |
| Quien vende | La tarifa de koy. por contacto entregado | A koy., en un cobro aparte |
| Quien usa solo el punto de venta | Nada | |

koy. solo cuenta un contacto cuando el pago está confirmado **y** el vendedor ya lo compartió.

## Tarifa por contacto

| Contactos entregados por vendedor | Tarifa de koy. |
|---|---|
| Los primeros 100 | Gratis |
| Todos los demás | $0.05 fijos |

Ya sin los gratuitos, una vecina que recibe 30 contactos al mes paga $1.50 y un negocio con 1,000 paga $50. La tarifa no depende del precio que ponga el vendedor ni de lo que venda.

Una sola tarifa se explica en una frase y no premia abrir otra cuenta para volver a un tramo barato. Los 100 gratis cuestan como mucho $5 por vendedor y se cuentan por cuenta bancaria registrada, no por perfil.

## Por qué no se cobra en el mismo QR

Un QR de CoDi paga a una sola cuenta. Para partirlo, koy. tendría que recibir el dinero y repartirlo: dejaría de ser cierto que no lo tocamos, y las condiciones de la API de Pey prohíben las cuentas concentradoras (cláusula 5.4). Pedir dos QR por unos centavos espantaría a cualquiera.

Por eso el vendedor compra contactos por adelantado: **un solo cobro CoDi de $10 a la cuenta de koy. cubre 200**. Es el pago de un servicio: no es dinero guardado, no se transfiere ni se retira.

## ¿Alcanza?

Los dos servidores cuestan unos 0.96 USD al día, cerca de **$525 MXN al mes** (suponiendo 18 pesos por dólar; sin contar trabajo, soporte ni impuestos).

A 5 centavos hacen falta **10,500 contactos de pago al mes, unos 350 al día**, sin contar los gratuitos ni lo que Pey llegue a cobrar.

| Contactos de pago al mes por vendedor | Vendedores necesarios |
|---|---|
| 10 | 1,050 |
| 30 | 350 |
| 100 | 105 |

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

1. **El precio de Pey.** Su documentación dice que la API no tiene costo "por el momento" y sus términos piden avisar 30 días antes de cobrar. Cada contacto usa un cobro de Pey, así que si cuesta más que nuestra tarifa, perdemos dinero en cada uno. Regla: la tarifa de koy. nunca baja del costo de Pey. Los 5 centavos son "por ahora".
2. **Permiso de Pey.** Generar cobros a favor de cuentas de terceros requiere su autorización previa y por escrito (cláusulas 3.3 y 5.4). Hace falta antes de operar con dinero real.
3. **Facturación e impuestos.** koy. necesita una cuenta de negocio y emitir CFDI. Lo revisa una persona contadora.
4. **El mercado empieza vacío.** El punto de venta gratis da una razón para usar koy. todos los días mientras crece.

## Qué medir en un piloto

Un barrio, 20 vendedores, un mes: anuncios activos, contactos pagados por anuncio, cuántos se responden antes de 48 horas, reportes de spam, y cuántos vendedores pagarían $10 cuando se les acabe lo gratis.

Fuentes: [documentación de Pey](https://docs.pey.mx) y [términos de su API](https://pey.mx/legal/terminos-api), consultados el 14 de diciembre de 2026.
