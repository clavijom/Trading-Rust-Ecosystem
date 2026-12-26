# Análisis de Solo Lectura de `ref-copier/`

**Nota:** `ref-copier/` es solo lectura local y está **IGNORADO EN GIT** (`.gitignore`). Este documento es un análisis de referencia únicamente.

## Alcance

`ref-copier/` contiene una implementación de referencia del motor de copia (TraderApp copier) utilizada como base de análisis para el desarrollo del crate `crates/copier/`.

## Hallazgos clave

* Motor de copia de baja latencia conectado a terminales mediante Windows Named Pipes.
* Envío de eventos de ejecución (`EXECUTION_EVENT`) y snapshots (`POSITION_SNAPSHOT`) hacia la API en la nube mediante canal asíncrono acotado.
* La latencia de red o caída de la API nunca bloquea el envío de órdenes locales.

## Restricciones

* Este directorio no se versiona en el repositorio Git.
* Sirve únicamente como referencia local de solo lectura.
