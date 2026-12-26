# Protocolo Binario de Named Pipes (v1.0.1)

Este documento define el layout exacto en bytes del protocolo de comunicación entre **TraderApp copier** y las terminales MT5/NT8 mediante Windows Named Pipes.

## 1. Transporte

* **Canal:** Windows Named Pipes locales (`PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT`).
* **Pares:** `TraderApp copier` (servidor de pipe) ↔ terminales MT5/NT8 (clientes de pipe) en el mismo equipo Windows.

## 2. Serialización

* **Endianness:** Little-Endian en todos los campos numéricos.
* **Empaquetado:** estricto a **1 byte** (sin *padding* implícito).
* **Rust:** `#[repr(C, packed)]` con helpers explícitos `from_le_bytes` / `to_le_bytes`. Está **prohibido** usar `Cursor::get_*` / `Cursor::write_*` o tomar referencias directas a campos sin alinear. Usar `std::ptr::addr_of!` / `read_unaligned` / `offset_of!`.
* **MQL5:** `#pragma pack(push, 1)`.
* **C#:** `[StructLayout(LayoutKind.Sequential, Pack = 1, CharSet = CharSet.Ansi)]`.

## 3. Integridad

* **CRC32:** Verificación obligatoria en cada mensaje.

## 4. Escala Numérica (Punto Fijo)

Precios, volúmenes, comisiones y PnL se transmiten como enteros de 64 bits con signo (`i64` / `long`).

* Factor de escala global: `SCALE = 100_000_000` ($10^8$).
* Valor real = `valor_scaled / SCALE`.

## 5. Tamaños Base Requeridos

| Struct | Tamaño (bytes) |
|--------|----------------|
| `MsgHeader` | 20 |
| `OrderCmd` | 72 |
| `OrderAck` | 24 |
| `ExecutionEvent` | 64 |
| `POSITION_SNAPSHOT` (0x04) | 20 (cabecera) + layout fijo de items |

## 6. Enumeración `Action`

* `OPEN` = 1
* `CLOSE` = 2

Los estados `PARTIAL` y `REVERSADO` pertenecen **exclusivamente** a `TradeState` (dominio del diario de trades), no a `Action`.

## 7. Idempotencia Persistente en Terminales

* Cada orden incluye un `idempotency_id` único generado por el emisor que **no cambia** en reintentos.
* Los conectores MT5 y NT8 deben persistir en disco (`processed_ids.*`) el estado atómico `IN_FLIGHT` → `DONE` **antes** de enviar la orden al bróker, sobreviviendo a reinicios o recargas en caliente.
