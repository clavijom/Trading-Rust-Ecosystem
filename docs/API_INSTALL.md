# Instructivo de Instalación y Despliegue de la API (`crates/api/`)

Este documento cubre el despliegue reproducible del servicio central en la nube de **TraderApp**, tal como exige la especificación maestra v1.0.0.

---

## 1. Requisitos previos

* **Rust:** toolchain estable (1.75 o superior). Verificar con `rustc --version` y `cargo --version`.
* **Docker:** Docker Engine y Docker Compose (para despliegue en contenedor).
* **Servidor / proveedor cloud:** VPS, instancia EC2, Azure VM, GCE, o cualquier proveedor con acceso SSH y puerto 443/8080 expuesto.
* **Dominio y certificado TLS/HTTPS:** Un dominio apuntando a la IP del servidor y un certificado TLS válido (Let's Encrypt recomendado) para comunicación segura desde las apps Windows.

---

## 2. Configuración de entorno (`.env`)

Copiar `.env.example` a `.env` y completar con valores reales:

```bash
cp .env.example .env
```

Variables obligatorias:

| Variable | Descripción | Ejemplo |
|----------|-------------|---------|
| `API_HOST` | Host de escucha de la API | `0.0.0.0` |
| `API_PORT` | Puerto de escucha | `8080` |
| `DATABASE_URL` | Cadena de conexión a la base de datos | `sqlite://traderapp.db?mode=rwc` o `postgres://...` |
| `TOKEN_COPIER` | Bearer token para `scope:copier` | token secreto generado |
| `TOKEN_TRADE_JOURNAL` | Bearer token para `scope:trade_journal` | token secreto generado |
| `TOKEN_RESEARCH_JOURNAL` | Bearer token para `scope:research_journal` | token secreto generado |

> **Importante:** Nunca commitear `.env` con secretos reales. El archivo `.gitignore` ya excluye `.env`.

---

## 3. Compilación y despliegue

### Opción A: Contenedor Docker (recomendado)

El `Dockerfile` reside en `deploy/cloud/Dockerfile`.

```bash
# Construir la imagen
docker build -t traderapp-api -f deploy/cloud/Dockerfile .

# Levantar el contenedor (mount del .env y volumen de datos)
docker run -d \
  --name traderapp-api \
  --env-file .env \
  -p 8080:8080 \
  -v traderapp-data:/app/data \
  traderapp-api
```

### Opción B: Binario Release en el servidor

```bash
# Compilar en modo release
cargo build --release --bin api

# Ejecutir el binario
API_HOST=0.0.0.0 API_PORT=8080 DATABASE_URL=... \
  TOKEN_COPIER=... TOKEN_TRADE_JOURNAL=... TOKEN_RESEARCH_JOURNAL=... \
  ./target/release/api
```

Para ejecutar como servicio en Linux, crear un unit de `systemd` que apunte al binario release y cargue el `.env`.

---

## 4. Inicialización de base de datos y backups

### Migraciones

Al iniciar, `crates/api/` crea las tablas mínimas definidas en `docs/contracts/api_contract.md`:

* `processed_ids` (`idempotency_id` PK, `created_at`)
* `trades` (`trade_id` PK, `account_id`, `symbol`, `direction`, `state`, `net_volume_scaled`, `total_commission_scaled`, `net_pnl_scaled`, `opened_at`, `closed_at`)
* `executions` (`idempotency_id` PK, `trade_id` FK, `terminal_id`, `side`, `action`, `fill_volume_scaled`, `fill_price_scaled`, `commission_scaled`, `is_manual_close`, `executed_at`)

### Rutina recomendada de respaldo

* **SQLite:** copiar el archivo `*.db` periódicamente a un bucket de almacenamiento/object storage.
* **PostgreSQL:** `pg_dump` programado vía cron.
* Conservar al menos 7 días de backups diarios y 4 semanales.

---

## 5. Verificación post-instalación

### Prueba de humo (health)

```bash
curl -i https://<dominio>/api/v1/health
```

Respuesta esperada: `200 OK` con estado del servicio.

### Validación de autenticación

Sin token (debe responder `401`):

```bash
curl -i https://<dominio>/api/v1/trades
```

Con token inválido (debe responder `401`):

```bash
curl -i -H "Authorization: Bearer token_invalido" https://<dominio>/api/v1/trades
```

### Validación de cabecera `X-Manual-Consent` (Investigación)

Endpoint de exportación de investigación **sin** la cabecera (debe responder `403`):

```bash
curl -i -H "Authorization: Bearer <TOKEN_RESEARCH_JOURNAL>" \
  https://<dominio>/api/v1/research/accounts/{account_id}/export
```

Respuesta esperada: `403 Forbidden` con `"error": "MANUAL_CONSENT_REQUIRED"`.

Endpoint de exportación de investigación **con** la cabecera (debe responder `200`):

```bash
curl -i -H "Authorization: Bearer <TOKEN_RESEARCH_JOURNAL>" \
  -H "X-Manual-Consent: true" \
  https://<dominio>/api/v1/research/accounts/{account_id}/export
```

---

## 6. Conexión desde clientes Windows

### TraderApp copier

En el `.env` local del copier (Windows):

```
API_URL=https://<dominio>/api/v1
API_TOKEN=<TOKEN_COPIER>
```

El núcleo Rust gestiona la cabecera `Authorization: Bearer` internamente; el token no se expone en la UI ni en logs.

### TraderApp journaling & research

En el `.env` local del journaling (Windows):

```
API_URL=https://<dominio>/api/v1
TRADE_JOURNAL_TOKEN=<TOKEN_TRADE_JOURNAL>
RESEARCH_JOURNAL_TOKEN=<TOKEN_RESEARCH_JOURNAL>
```

Para la exportación de investigación, el cliente debe enviar `X-Manual-Consent: true` únicamente tras acción manual explícita del usuario.

---

## 7. Notas de seguridad

* Exponer solo el puerto necesario (443 HTTPS o 8080 detrás de reverse proxy).
* Tokens Bearer por scope; rotar periódicamente.
* No almacenar tokens en propiedades visibles de Slint ni en logs de la UI.
* Usar HTTPS/TLS obligatorio en producción.
