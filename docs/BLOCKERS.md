# Bloqueos

Cosas que el código no puede resolver.

1. **Permiso de Pey para la API pública.** Sus términos (4.3) prohíben ofrecer a terceros acceso directo o indirecto a su API como servicio propio. El punto 5.4 permite plataformas con varios comercios si cada uno se registra y cobra en su cuenta, que es como funciona KOY. La API y el SDK para terceros quedan en zona gris. **Pide respuesta escrita a Pey antes de abrir el registro con `PAYMENT_MODE=live`.**
   **Marca:** los términos (4.6) piden su permiso escrito para comunicar algo que sugiera alianza, y seguir sus lineamientos. La página de recursos de marca ofrece sus logotipos "para usar en tu checkout, app o documentación": se usa el logo oficial con "con tecnología de", sin sugerir respaldo. Conviene confirmarlo en el mismo correo.
2. **Integridad del dispositivo.** Los términos (5.5) piden detección de root e integridad en apps móviles. No está hecho. Play Integrity exige Google Play; hay que acordar una alternativa.
3. **Secreto del webhook de Pey.** Solo se crea desde su portal. Sin él los pagos se confirman consultando a Pey.
4. ~~Pago real de $0.01.~~ Resuelto el 14 de diciembre de 2026 desde la tablet.
5. ~~Servidores y DNS.~~ Resuelto: koypagos.xyz está en línea con cobros reales de $0.01 como máximo (`TRIAL_LIMIT_CENTAVOS`).
6. **Un teléfono Android.** Pasó en emulador. Faltan cámara, vibración y TalkBack en un equipo real.
7. **Revisión en persona de los puntos de encuentro.**
8. **Inscripción y entrega en el hackathon** antes del 15 de diciembre de 2026.
9. **Revisión legal** de [LEGAL-MX.md](LEGAL-MX.md), el aviso de privacidad y los términos.
