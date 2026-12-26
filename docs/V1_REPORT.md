# Informe v1.0.0 (V1_REPORT)

Matriz de estado del ecosistema TraderApp en la versión v1.0.0.

## 1. Matriz ABI (Protocolo de Named Pipes)

| Struct | Tamaño (bytes) | Estado |
|--------|----------------|--------|
| `MsgHeader` | 20 | Definido |
| `OrderCmd` | 72 | Definido |
| `OrderAck` | 24 | Definido |
| `ExecutionEvent` | 64 | Definido |
| `POSITION_SNAPSHOT` (0x04) | 20 + items | Definido |

* Empaquetado: 1 byte (sin padding)
* Endianness: Little-Endian
* Escala: $10^8$
* Integridad: CRC32 obligatorio

## 2. Tests reales

* Pendiente: tests de integración end-to-end entre copier, API y conectores.
* Pendiente: tests de idempotencia persistente (`IN_FLIGHT → DONE`).
* Pendiente: tests de reversión (`REVERSADO` / `AMBAS`).

## 3. Latencias

* Pendiente: mediciones de latencia del motor de copia local.
* Pendiente: latencia de red hacia la API en la nube.

## 4. Pendientes externos

* `gh` CLI no disponible para creación automática de repositorio remoto.
* Cargo/Rust toolchain no instalado en este entorno (solo para estructura).
* dotnet 11.0.101 disponible para el conector NT8.
* `deploy/nssm/` vacío (reservado para v1.1).
* `ref-copier/` ignorado en Git (solo lectura local).
