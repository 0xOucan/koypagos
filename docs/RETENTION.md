# Retención de datos

| Dato | Dónde | Cuánto | Cómo se borra |
|---|---|---|---|
| Inventario, ventas en efectivo, cortes | Dispositivo | Hasta que la persona lo borre | Desinstalar o borrar datos |
| Clave de la cuenta | Dispositivo | Igual | Igual |
| Retos de inicio de sesión | Postgres | Minutos | Automático |
| Sesiones | Postgres | Hasta su vencimiento | Automático, o al cerrar sesión |
| Cobros y eventos | Postgres | Lo que exija la ley a quien opera. Consultar al contador: suele ser de 5 años o más | Manual |
| Contacto cifrado | Postgres | 90 días después de cerrar la solicitud (objetivo) | **Manual en 0.1**, falta automatizar |
| Anuncios y fotos | Postgres | Mientras existan | La persona los pausa; el borrado es manual |
| Huella de la cuenta bancaria | Postgres | Mientras exista la cuenta | Manual |
| Dirección IP | Memoria | Ventana del límite de peticiones | Automático. No se escribe en registros |
| Constancias onchain | Base Sepolia | Permanente | No se puede borrar, solo revocar |
