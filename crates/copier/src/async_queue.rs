use shared_contracts::ExecutionEvent;
use tokio::sync::mpsc;
use tracing::{error, info, warn};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::Path;
use crate::api_client::ApiClient;

/// Cola asíncrona serial/FIFO para procesamiento de eventos de ejecución.
/// Garantiza idempotencia persistente (`processed_ids.*` en disco ANTES de enviar al bróker/API).

pub struct AsyncQueue {
    rx: mpsc::Receiver<ExecutionEvent>,
    api_client: ApiClient,
    idempotency_store_path: String,
}

impl AsyncQueue {
    pub fn new(rx: mpsc::Receiver<ExecutionEvent>, api_client: ApiClient, idempotency_store_path: &str) -> Self {
        Self {
            rx,
            api_client,
            idempotency_store_path: idempotency_store_path.to_string(),
        }
    }

    /// Inicia el bucle FIFO de procesamiento serial.
    pub async fn run(&mut self) {
        info!("Iniciando cola asíncrona FIFO (AsyncQueue)...");

        while let Some(event) = self.rx.recv().await {
            // Copiar campos fuera de la estructura packed para evitar referencias no alineadas (E0793)
            let idempotency_id = event.header.idempotency_id;
            let trade_id = event.trade_id;

            let idempotency_key = format!("exec_{}_{}", idempotency_id, trade_id);

            // 1. Verificar idempotencia persistente ANTES de enviar a la API
            if self.is_already_processed(&idempotency_key) {
                warn!("Evento con idempotency_id {} ya fue procesado previamente. Omitiendo duplicado.", idempotency_key);
                continue;
            }

            // 2. Marcar en disco COMO PROCESADO / EN-VUELO ANTES de enviar
            if let Err(e) = self.mark_as_processed(&idempotency_key) {
                error!("Error persistiendo idempotencia en disco para {}: {}", idempotency_key, e);
                continue;
            }

            // 3. Enviar a la API central en la nube
            info!("Procesando ExecutionEvent en FIFO: idempotency_key={}", idempotency_key);
            if let Err(e) = self.api_client.send_execution(&event).await {
                error!("Error enviando ExecutionEvent a la API: {}. El evento quedará registrado en idempotencia.", e);
            } else {
                info!("ExecutionEvent enviado exitosamente a la API central.");
            }
        }
    }

    fn is_already_processed(&self, key: &str) -> bool {
        let path = Path::new(&self.idempotency_store_path);
        if !path.exists() {
            return false;
        }

        if let Ok(mut file) = OpenOptions::new().read(true).open(path) {
            let mut contents = String::new();
            if file.read_to_string(&mut contents).is_ok() {
                for line in contents.lines() {
                    if line.trim() == key {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn mark_as_processed(&self, key: &str) -> std::io::Result<()> {
        if let Some(parent) = Path::new(&self.idempotency_store_path).parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.idempotency_store_path)?;

        writeln!(file, "{}", key)?;
        file.sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_idempotency_persistence() {
        let dir = tempdir().unwrap();
        let store_path = dir.path().join("processed_ids.log");
        let store_str = store_path.to_str().unwrap();

        let (_tx, rx) = mpsc::channel(10);
        let api = ApiClient::new("http://localhost:8080", "test_token");
        let queue = AsyncQueue::new(rx, api, store_str);

        let key = "exec_12345_67890";
        assert!(!queue.is_already_processed(key));

        queue.mark_as_processed(key).unwrap();
        assert!(queue.is_already_processed(key));
    }
}
