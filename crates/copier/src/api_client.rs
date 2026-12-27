use reqwest::Client;
use shared_contracts::ExecutionEvent;
use std::time::Duration;
use tracing::{error, info};

/// Cliente HTTPS para la API central de la nube (con scopes TOKEN_COPIER).
pub struct ApiClient {
    client: Client,
    base_url: String,
    token: String,
}

impl ApiClient {
    pub fn new(base_url: &str, token: &str) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            token: token.to_string(),
        }
    }

    /// Envía un evento de ejecución (`ExecutionEvent`) al endpoint `/api/v1/executions`
    /// autenticado mediante Bearer token (`TOKEN_COPIER`).
    pub async fn send_execution(&self, event: &ExecutionEvent) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let url = format!("{}/api/v1/executions", self.base_url);

        // Copiar campos fuera de la estructura packed para evitar referencias no alineadas (E0793)
        let idempotency_id = event.header.idempotency_id;
        let trade_id = event.trade_id;
        let terminal_id = event.terminal_id;
        let side = event.side;
        let action = event.action;
        let fill_volume_scaled = event.fill_volume_scaled;
        let fill_price_scaled = event.fill_price_scaled;
        let commission_scaled = event.commission_scaled;
        let is_manual_close = event.is_manual_close;
        let executed_at = event.executed_at;

        // Mapear ExecutionEvent a ExecutionDto de shared_contracts
        let payload = shared_contracts::ExecutionDto {
            idempotency_id: idempotency_id.to_string(),
            trade_id: trade_id.to_string(),
            terminal_id: terminal_id.to_string(),
            side: match side {
                1 => "BUY".to_string(),
                _ => "SELL".to_string(),
            },
            action: match action {
                1 => "OPEN".to_string(),
                _ => "CLOSE".to_string(),
            },
            fill_volume_scaled,
            fill_price_scaled,
            commission_scaled,
            is_manual_close: is_manual_close != 0,
            executed_at: executed_at.to_string(),
        };

        info!("Enviando ejecución a API: {} (trade_id={})", url, trade_id);

        let response = self.client
            .post(&url)
            .bearer_auth(&self.token)
            .json(&payload)
            .send()
            .await?;

        if response.status().is_success() {
            info!("Ejecución aceptada correctamente por la API central.");
            Ok(())
        } else {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            error!("Error en respuesta de API central: HTTP {} - {}", status, text);
            Err(format!("API error status {}: {}", status, text).into())
        }
    }
}
