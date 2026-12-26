# Registro de Decisiones de Arquitectura (ADR)

Este documento registra las decisiones de arquitectura clave del ecosistema TraderApp v1.0.0.

## ADR-001: Comunicación estrictamente mediante API central

**Estado:** Aceptado  
**Fecha:** v1.0.0

**Contexto:** El ecosistema contiene múltiples aplicaciones independientes (copier, journaling, research, conectores MT5/NT8) que necesitan intercambiar datos.

**Decisión:** Ningún módulo se acopla directamente a otro ni comparte acceso directo a la base de datos. Toda comunicación pasa por la API central desplegada en la nube y su base de datos.

**Consecuencias:** Desacoplamiento total entre módulos, pero dependencia de la disponibilidad de la API central y latencia de red.

---

## ADR-002: Cargo Workspace solo para `shared_contracts`

**Estado:** Aceptado  
**Fecha:** v1.0.0

**Contexto:** El repositorio usa Rust para varias piezas. ¿Es un único workspace o workspaces separados?

**Decisión:** Un único Cargo Workspace en la raíz que incluye `shared_contracts`, `api`, `copier`, `trade_journal` y `research_journal` exclusivamente para compartir definiciones de contratos. Cada pieza se compila y ejecuta de forma independiente.

**Consecuencias:** Reutilización de DTOs y ABI binaria entre Rust; aislamiento de dependencias por crate.

---

## ADR-003: Serialización binaria Little-Endian empaquetada a 1 byte para Named Pipes

**Estado:** Aceptado  
**Fecha:** v1.0.1

**Contexto:** Comunicación de baja latencia entre TraderApp copier y terminales MT5/NT8 en Windows.

**Decisión:** Layout binario compacto, Little-Endian, `#[repr(C, packed)]` en Rust, `#pragma pack(push, 1)` en MQL5, `Pack = 1` en C#. CRC32 obligatorio por mensaje. Escala fija $10^8$.

**Consecuencias:** Máxima compatibilidad multiplenguaje y tamaño mínimo de mensaje; prohibido usar `Cursor::get_*` / referencias directas sin alinear en Rust.

---

## ADR-004: Idempotencia persistente en terminales antes del envío al bróker

**Estado:** Aceptado  
**Fecha:** v1.0.0

**Contexto:** Las reintentos y recargas en caliente no deben duplicar órdenes.

**Decisión:** Cada orden tiene un `idempotency_id` único e inmutable. Los conectores persisten `IN_FLIGHT → DONE` en disco (`processed_ids.*`) **antes** de enviar la orden al bróker.

**Consecuencias:** Sobrevive a reinicios y recargas; evita duplicados.

---

## ADR-005: Investigación aislada por defecto con consentimiento manual

**Estado:** Aceptado  
**Fecha:** v1.0.0

**Contexto:** El módulo de investigación no debe leer automáticamente del Diario de Trades.

**Decisión:** El módulo de investigación permanece aislado por defecto. Solo accede a datos del Journal mediante acción manual explícita del usuario con cabecera `X-Manual-Consent: true`. La API responde `403 MANUAL_CONSENT_REQUIRED` si falta.

**Consecuencias:** Cumple con aislamiento de datos; requiere interacción del usuario para exportar.

---

## ADR-006: UI de escritorio con Slint + principios `impeccable`

**Estado:** Aceptado  
**Fecha:** v1.0.0

**Contexto:** Dos aplicaciones de escritorio Windows necesitan UI nativa de bajo consumo.

**Decisión:** Slint (Rust declarativo, sin WebView). Cero lógica de negocio en `.slint`; adaptadores Rust delgados como puente hacia el cliente HTTPS o configuración local. Tokens nunca expuestos en UI ni logs.

**Consecuencias:** UI nativa performante; separación estricta vista/logica.

---

## ADR-007: Terminales esclavas en modo interactivo en v1.0.0

**Estado:** Aceptado  
**Fecha:** v1.0.0

**Contexto:** ¿Ejecutar conectores MT5/NT8 como servicio de Windows en v1.0.0?

**Decisión:** Modo interactivo únicamente. El servicio de Windows con NSSM se reserva para v1.1 (`deploy/nssm/` permanece vacío en v1.0.0).

**Consecuencias:** Simplifica v1.0.0; posterga automatización de servicio.
