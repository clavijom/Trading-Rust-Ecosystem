# Guía de Despliegue v1.0.0 (RUNBOOK)

Este documento cubre el despliegue en nube, las apps Windows, los backups y la migración futura a NSSM.

## 1. Despliegue de la API en la nube

Consultar `docs/API_INSTALL.md` para los pasos detallados de despliegue del servicio central (`crates/api/`).

Resumen:
1. Preparar servidor con Rust + Docker, dominio y certificado TLS.
2. Copiar `.env.example` a `.env` y configurar tokens por scope, `MONGODB_URI` y `MONGODB_DB=traderapp`.
3. Construir imagen Docker (stateless, sin volúmenes de datos) o compilar binario Release.
4. Verificar replica set de MongoDB y colecciones `processed_ids`, `trades`, `executions` (índices `_id` por `idempotency_id`/`trade_id`).
5. Verificar `GET /api/v1/health` y validar `401`/`403`.

## 2. Despliegue de apps Windows (TraderApp copier y Journaling & Research)

1. Compilar cada crate en modo Release para Windows (`cargo build --release`).
2. Configurar `.env` local de cada app con `API_URL` y el token Bearer correspondiente por scope.
3. Instalar y ejecutar en el equipo Windows donde corren las terminales MT5/NT8 (para el copier).

## 3. Conectores de terminales (bots/mt5 y bots/nt8)

* **MT5:** Compilar el Expert Advisor `.mq5` en MetaEditor y adjuntarlo al gráfico en modo interactivo.
* **NT8:** Compilar el core C# con `dotnet build` y cargar el adaptador en NinjaTrader 8.

## 4. Backups

* Base de datos de la API (MongoDB): `mongodump` programado contra la replica set, con copia de los metadatos de transacciones/sesiones necesarios para la idempotencia atómica de `POST /api/v1/executions`.
* `processed_ids.*` de terminales: persisten en disco local; incluir en respaldos del equipo.

## 5. Migración a NSSM (v1.1 — reservado)

En v1.0.0, `deploy/nssm/` permanece vacío. El copier y las terminales esclavas (MT5/NT8) corren en modo interactivo (ADR-007 en `docs/DECISIONS.md`).

Para v1.1, se planifica ejecutar los conectores como servicio de Windows mediante NSSM, con configuración en `deploy/nssm/`.
