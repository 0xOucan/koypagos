# Instalación y operación

## Local

```bash
git clone --recurse-submodules https://github.com/0xOucan/koypagos && cd koypagos
```

```bash
make setup && make dev
```

Postgres corre en el contenedor `koy-test-pg`, puerto 55432. La app queda en `http://localhost:5173` y la API en `http://localhost:8080`.

## Android

```bash
make android-debug      # para desarrollo; permite http://localhost
make android-release    # APK firmado en release/ con SHA256SUMS
```

Variables: `ANDROID_HOME`, `NDK_HOME`, `JAVA_HOME`. La primera vez se crea la llave de firma en `~/.config/koy-release/`. **Respáldala:** sin ella no se pueden actualizar las apps ya instaladas.

El APK necesita la dirección de tu API. `make android-release` usa `https://api.koypagos.xyz/v1`; cámbiala con `VITE_API_URL=...` al compilar, o en la app en Ajustes, Opciones avanzadas. El APK de producción solo acepta HTTPS.

Con un teléfono por USB y el APK de depuración:

```bash
adb install -r apps/android/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
adb reverse tcp:8080 tcp:8080
```

## Servidores

Dos servidores Linux con Docker, acceso SSH solo con llave y hora sincronizada.

| | VPS 01 | VPS 02 |
|---|---|---|
| Contiene | Caddy, sitio, app, API, Postgres | Relayer |
| Mínimo | 1 vCPU, 1 GB y 2 GB de swap | 1 vCPU, 1 GB |
| Puertos públicos | 22, 80, 443 | 22, 51820/udp |
| Nunca tiene | La llave del relayer | Llaves de Pey, llave del emisor, base de datos |

Las imágenes se compilan en tu computadora con Podman (`ENGINE=docker` para Docker) y se envían por SSH. El servidor no compila nada.

### 1. DNS

Registros A hacia VPS 01: el dominio, `app.` y `api.`. Caddy obtiene los certificados solo.

### 2. Cortafuegos y SSH

```bash
# En los dos. Confirma que entras con llave ANTES de apagar las contraseñas.
sudo ufw default deny incoming && sudo ufw allow OpenSSH
sudo sed -i 's/^#\?PasswordAuthentication.*/PasswordAuthentication no/' /etc/ssh/sshd_config && sudo systemctl reload ssh
# VPS 01
sudo ufw allow 80,443/tcp && sudo ufw allow 443/udp
# VPS 02: WireGuard solo desde VPS 01
sudo ufw allow from IP_VPS_01 to any port 51820 proto udp
sudo ufw enable
```

Docker abre puertos por encima de ufw. Por eso el relayer publica el suyo solo en la dirección de WireGuard.

### 3. WireGuard

En cada servidor: `sudo apt install wireguard && wg genkey | sudo tee /etc/wireguard/key | wg pubkey`.

```ini
# VPS 01: /etc/wireguard/wg0.conf          # VPS 02: /etc/wireguard/wg0.conf
[Interface]                                # [Interface]
Address = 10.77.0.1/24                     # Address = 10.77.0.2/24
PrivateKey = ...                           # PrivateKey = ...
                                           # ListenPort = 51820
[Peer]                                     # [Peer]
PublicKey = (de VPS 02)                    # PublicKey = (de VPS 01)
AllowedIPs = 10.77.0.2/32                  # AllowedIPs = 10.77.0.1/32
Endpoint = IP_VPS_02:51820
PersistentKeepalive = 25
```

`sudo systemctl enable --now wg-quick@wg0` y prueba `ping 10.77.0.2`.

### 4. Configuración

Copia `infra/app.env.example` a `~/koy/infra/app.env` en VPS 01, e `infra/relayer.env.example` a `~/koy/infra/relayer.env` en VPS 02. Permisos `600`. Cada archivo explica sus variables.

`PAYMENT_MODE` no tiene valor por omisión: la API no arranca sin él.

### 5. Desplegar

```bash
make deploy-relayer HOST=koy@vps02
make deploy-app HOST=koy@vps01
curl https://api.tu-dominio/readyz
```

Se envía el último commit, no los cambios sin guardar. Para volver atrás: `git checkout <commit anterior>` y repite el comando. Las migraciones no se revierten: restaura el respaldo si una versión nueva cambió la base.

### 6. Pey

1. Crea la llave en el panel de Pey y activa tu cuenta bancaria (hasta 5 días hábiles).
2. Registra el webhook `https://api.tu-dominio/v1/webhooks/pey` con los eventos `codi.qr.payment_received` y `bank.account.updated`.
3. Copia `PEY_API_KEY` y `PEY_WEBHOOK_SECRET` y pon `PAYMENT_MODE=live`.
4. Haz un cobro de $0.01 contra tu propia cuenta y comprueba que pase a "Pagado".

Lee antes [BLOCKERS.md](BLOCKERS.md): hay una duda contractual que resolver con Pey.

### 7. Respaldos

```bash
make backup HOST=koy@vps01 AGE_RECIPIENT=age1...
```

Cifra con [age](https://age-encryption.org) y guarda en `backups/`. Prueba una restauración antes de confiar en ellos; el comando está en `scripts/backup.sh`.

## Vigilar

- `GET /healthz`: el proceso vive. `GET /readyz`: también la base o el RPC.
- Relayer: `GET /metrics` en la red privada, con gasto, cola y último bloque.
- Un cobro en `RECONCILIATION_REQUIRED` necesita una persona: llegó dinero que no coincide.
