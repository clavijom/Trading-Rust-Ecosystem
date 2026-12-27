# AGENTS.md — TraderApp Ecosystem (v1.0.0)

## Repo en resumen
Cargo Workspace en la raíz con 5 crates Rust + 2 conectores externos (MQL5 en `bots/mt5/`, C# en `bots/nt8/`). Toda la comunicación entre módulos pasa por una API central en la nube (`crates/api/`) y su base de datos. Ningún módulo se acopla directamente a otro.

## Crates del workspace (`Cargo.toml` raíz)
| Crate | Purpose | Entry |
|-------|---------|-------|
| `shared_contracts` | ABI binaria, DTOs, CRC32, escala 10^8 | `src/lib.rs` (+ `src/main.rs` stub) |
| `api` | API Gateway Axum + SQLx (nube) | `src/main.rs` |
| `copier` | Desktop Windows: Named Pipes + Slint UI | `src/main.rs` |
| `trade_journal` | Diario de trades: HTTP + Slint UI | `src/main.rs` |
| `research_journal` | Diario investigación: ingesta JSON + Slint UI | `src/main.rs` |

## Comandos developer (desde la raíz del repo)
- `cargo build` — compila todo el workspace
- `cargo build --release --bin api` — build release del binario de la API
- `cargo build --release --bin copier` (y `--bin trade_journal`, `--bin research_journal`)
- `cargo test` — corre tests (solo `shared_contracts` tiene tests reales: tamaños de structs, CRC32 conocido, roundtrip de escala)
- `cargo check` — verificación rápida sin generar binarios

**Custom target-dir:** `.cargo/config.toml` establece `target-dir = "C:/Cargo/TradingEcosystem/target"`. No asumas `./target/`.

## Quirks y restricciones (no son obvios)

1. **`crates/api/src/main.rs` referencia `mod routes;`, `mod db;`, `mod auth;` pero esos archivos NO existen.** El crate `api` no compila como está. Si vas a tocarlo, necesitas crear esos módulos o quitar las declaraciones.
2. **`copier`, `trade_journal`, `research_journal` también son placeholders:** `main.rs` declara módulos (`pipe_client`, `async_queue`, `api_client`, `ui`, etc.) que no existen. Solo `shared_contracts` tiene implementación completa.
3. **`#[repr(C, packed)]` en `shared_contracts`:** Está prohibido usar `Cursor::get_*` / `Cursor::write_*` o tomar referencias directas a campos sin alinear en structs packed. Usar `read_unaligned`, `offset_of!`, `from_le_bytes` / `to_le_bytes`.
4. **Escala fija:** `SCALE = 100_000_000` (10^8). Precios, volúmenes, comisiones son `i64` escalados. Valor real = `scaled / SCALE`.
5. **CRC32 obligatorio:** Cada mensaje de Named Pipes lleva CRC32. Valor conocido para test: `crc32(b"123456789") == 0xCBF43926`.
6. **Idempotencia persistente:** `processed_ids.*` se escribe en disco ANTES de enviar orden al bróker. Está gitignorado (`.gitignore`).
7. **Header `X-Manual-Consent: true`:** Requerido para exportar datos de investigación. Sin él, la API responde `403 MANUAL_CONSENT_REQUIRED`.
8. **`.env` no se commitea:** Copiar `.env.example` a `.env` y completar con tokens reales por scope (`TOKEN_COPIER`, `TOKEN_TRADE_JOURNAL`, `TOKEN_RESEARCH_JOURNAL`). `.env` está en `.gitignore`.
9. **`ref-copier/` es solo lectura local y está ignorado en Git.** No modificar, no versionar.
10. **`deploy/nssm/` está vacío (reservado para v1.1).** En v1.0.0, los conectores corren en modo interactivo, no como servicio de Windows.

## Conectores externos
- `bots/mt5/TraderAppCopierEA.mq5` — compilar en MetaEditor, adjuntar al gráfico en modo interactivo.
- `bots/nt8/` — proyecto C# (`.csproj`), compilar con `dotnet build`, cargar en NinjaTrader 8. dotnet 11.0.101 disponible.

## Despliegue API
- Docker: `docker build -t traderapp-api -f deploy/cloud/Dockerfile .` y `docker run` con `--env-file .env` y `-p 8080:8080`.
- Binario: `cargo build --release --bin api` y ejecutar `./target/release/api` (o `C:/Cargo/TradingEcosystem/target/release/api`).
- Health check: `curl -i https://<dominio>/api/v1/health` (esperar `200 OK`).
- Endpoints clave: `POST /api/v1/executions`, `GET /api/v1/trades`, `GET /api/v1/research/accounts/{id}/export` (requiere `X-Manual-Consent: true`).

## Docs de referencia (leer antes de tocar código relacionado)
- `docs/contracts/api_contract.md` — endpoints, scopes, esquema BD, regla de reversión `REVERSADO`/`AMBAS`.
- `docs/contracts/pipe_protocol.md` — layout exacto en bytes (v1.0.1), prohibited `Cursor` en Rust.
- `docs/DECISIONS.md` — ADRs (API central, workspace compartido, packing 1 byte, idempotencia, investigación aislada, Slint UI).
- `docs/API_INSTALL.md` — pasos de despliegue de la API en la nube.
- `docs/RUNBOOK_V1.md` — despliegue, backups, migración NSSM.
- `docs/V1_REPORT.md` — estado v1.0.0, pendientes (tests E2E, idempotencia, reversión, latencias).

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- When graphify-out/graph.json exists, use the graph before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. For a precise structural lookup, run a terse `file:line` command — `graphify def NAME`, `graphify callers NAME` / `graphify callees NAME` (add `--depth 3` for callers of callers), `graphify chain FROM TO`, `graphify importers FILE`, `graphify tests NAME`, or `graphify outline FILE`; `callers` already cross-checks with rg, so do not grep again to confirm. Use `graphify query "<question>"` for a broad question about how a feature spans files. Read raw files only for the lines these commands point to. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.
