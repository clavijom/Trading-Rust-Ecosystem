# TraderApp Ecosystem

Ecosistema de trading compuesto por aplicaciones estrictamente independientes que se comunican únicamente a través de una API central desplegada en la nube y su base de datos.

**Versión:** v1.0.0

## Estructura del repositorio

```
traderapp-ecosystem/
├── Cargo.toml                  # Cargo Workspace raíz
├── .env.example                # Variables de entorno (sin secretos reales)
├── .gitignore                  # Excluye ref-copier/, .env, *.db, processed_ids.*, logs, binarios
├── docs/                       # Documentación técnica y operativa
│   ├── contracts/
│   │   ├── pipe_protocol.md    # v1.0.1: Layout exacto en bytes (Rust, MQL5, C#)
│   │   ├── api_contract.md     # v1.0.0: Endpoints, scopes Bearer y reglas de aislamiento
│   │   └── research_schema.json# v1.0.0: Esquema JSON de Investigación
│   ├── API_INSTALL.md          # Instructivo de instalación y despliegue de la API en la nube
│   ├── DECISIONS.md            # Registro de decisiones de arquitectura (ADR)
│   ├── REF_COPIER_ANALYSIS.md  # Análisis de solo lectura de ref-copier/
│   ├── RUNBOOK_V1.md           # Guía de despliegue en nube, apps Windows, backups y migración NSSM
│   └── V1_REPORT.md            # Matriz ABI, tests reales, latencias y pendientes externos
├── crates/
│   ├── shared_contracts/       # ABI binaria y DTOs HTTP
│   ├── api/                    # API Gateway en la nube + BD + reconciliación + permisos
│   ├── copier/                 # TraderApp copier (Windows: Named Pipes + cola asíncrona + UI Slint)
│   ├── trade_journal/          # Módulo Diario de Trades (cliente HTTP + vistas Slint)
│   └── research_journal/       # Módulo Diario de Investigación (ingesta 3 niveles + JSON + vistas Slint)
├── bots/
│   ├── mt5/                    # Conector MQL5 (EA)
│   └── nt8/                    # Conector C# (Core + Adaptador NinjaTrader 8)
├── deploy/
│   ├── cloud/                  # Configuración de despliegue de la API en la nube (Dockerfile / infra)
│   └── nssm/                   # Vacío en v1.0.0 (reservado para v1.1)
└── ref-copier/                 # Solo lectura local (IGNORADO EN GIT)
```

## Componentes

1. **`crates/api/`** (Rust — Axum + SQLx, nube): Servicio central, persistencia, idempotencia, reconciliación y control de acceso mediante tokens Bearer con scopes.
2. **`crates/copier/`** (Rust + Slint, escritorio Windows): Motor de copia de baja latencia vía Windows Named Pipes.
3. **`crates/trade_journal/`** y **`crates/research_journal/`** (Rust + Slint, escritorio Windows): Diario de trades y diario de investigación aislados.
4. **`bots/mt5/`** (MQL5) y **`bots/nt8/`** (C#): Conectores locales de terminales.
5. **`crates/shared_contracts/`** (Rust): Definiciones de structs binarios, helpers LE, CRC32, escala numérica y DTOs.

## Documentación obligatoria

* `docs/API_INSTALL.md`: Instructivo paso a paso de instalación y despliegue de la API en la nube.

## Repositorio

`ref-copier/` es solo lectura local y está ignorado en Git (`.gitignore`).
