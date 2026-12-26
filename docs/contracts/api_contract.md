# Contrato de la API en la Nube (v1.0.0)

Este documento define los endpoints, scopes de autenticación, reglas de aislamiento y el esquema mínimo de base de datos del servicio central `crates/api/`.

## 1. Transporte y Autenticación

* **Transporte:** HTTPS (TLS) entre las aplicaciones Windows (`TraderApp copier`, `TraderApp journaling & research`) y la API en la nube.
* **Autenticación:** Bearer Token cargado desde `.env`, segmentado por *scopes*:
  * `scope:copier`
  * `scope:trade_journal`
  * `scope:research_journal`

## 2. Endpoints Principales

| Endpoint | Método | Descripción |
|----------|--------|-------------|
| `/api/v1/health` | GET | Estado del servicio (prueba de humo). |
| `/api/v1/executions` | POST | Registro transaccional atómico con `processed_ids`, detección de `OPEN` / `PARTIAL` / `CLOSED` y cruce de cero (`REVERSADO`). |
| `/api/v1/reconciliation/snapshots` | POST | Recepción de snapshots reales enviados por las terminales. |
| `/api/v1/reconciliation/alerts` | GET | Listado de desincronizaciones detectadas. |
| `/api/v1/trades` | GET | Listado paginado con filtros (`account_id`, `state`, `from`, `to`, `limit`, `offset`). |
| `/api/v1/trades/{trade_id}` | GET | Detalle del trade padre con todas sus ejecuciones hijas. |
| `/api/v1/research/accounts/{account_id}/export` | GET | Exportación de capital inicial/final y trades para Investigación. **Exige cabecera obligatoria `X-Manual-Consent: true`**; si falta, responde **`403 Forbidden`** con `"error": "MANUAL_CONSENT_REQUIRED"`. |

## 3. Reglas de Aislamiento

* Ningún módulo de aplicación puede acoplarse directamente a otro ni compartir acceso directo a la base de datos.
* Todas las comunicaciones entre aplicaciones pasan únicamente por la API central y su base de datos.
* El módulo de Investigación permanece aislado por defecto; solo accede a datos del Journal mediante acción manual explícita del usuario (`X-Manual-Consent: true`).

## 4. Esquema de Base de Datos Mínimo (`crates/api`)

### Tabla `processed_ids`

| Columna | Tipo | Descripción |
|---------|------|-------------|
| `idempotency_id` | PK | Identificador de idempotencia (clave primaria). |
| `created_at` | timestamp | Fecha de creación del registro. |

### Tabla `trades`

| Columna | Tipo | Descripción |
|---------|------|-------------|
| `trade_id` | PK | Identificador del trade padre (clave primaria). |
| `account_id` | text | Identificador de cuenta. |
| `symbol` | text | Símbolo del instrumento. |
| `direction` | text | Dirección del trade (`BUY`, `SELL`, `AMBAS`). |
| `state` | text | Estado (`OPEN`, `PARTIAL`, `CLOSED`, `REVERSADO`). |
| `net_volume_scaled` | bigint | Volumen neto escalado. |
| `total_commission_scaled` | bigint | Comisión total escalada (negativa = costo). |
| `net_pnl_scaled` | bigint | PnL neto escalado. |
| `opened_at` | timestamp | Fecha de apertura. |
| `closed_at` | timestamp | Fecha de cierre (nullable). |

### Tabla `executions`

| Columna | Tipo | Descripción |
|---------|------|-------------|
| `idempotency_id` | PK | Identificador de idempotencia (clave primaria). |
| `trade_id` | FK | Clave foránea a `trades.trade_id`. |
| `terminal_id` | text | Identificador de terminal. |
| `side` | text | Lado (`BUY` / `SELL`). |
| `action` | int | Acción (`1` = OPEN, `2` = CLOSE). |
| `fill_volume_scaled` | bigint | Volumen de llenado escalado. |
| `fill_price_scaled` | bigint | Precio de llenado escalado. |
| `commission_scaled` | bigint | Comisión escalada (negativa = costo). |
| `is_manual_close` | boolean | Cierre manual. |
| `executed_at` | timestamp | Fecha de ejecución. |

## 5. Regla de Reversión (`REVERSADO` / `AMBAS`)

* **Comisiones:** Se extraen directamente del libro de órdenes de las terminales y se almacenan en **negativo** (costo), permitiendo calcular el resultado neto sumando directamente todas las ejecuciones más las comisiones.
* **Cruce de cero (*Flip*):** Ejemplo: `BUY 1.0 (OPEN)` → `SELL 0.5 (CLOSE)` (volumen neto `+0.5`, estado `PARTIAL`) → `SELL 1.0 (CLOSE)` (volumen neto `-0.5`). El trade se mantiene bajo el **mismo `trade_id`**, cambia su estado a **`REVERSADO`** y su dirección a **`AMBAS`** para no distorsionar estadísticas puras de compras frente a ventas.
