mod pipe_client;
mod async_queue;
mod api_client;
mod ui;

use api_client::ApiClient;
use async_queue::AsyncQueue;
use pipe_client::PipeManager;
use tokio::sync::mpsc;
use tracing::info;
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    // Cargar variables de entorno si existe .env (sin fallar si no está presente)
    let _ = dotenvy::dotenv();

    let api_url = std::env::var("API_BASE_URL").unwrap_or_else(|_| "http://localhost:8080".to_string());
    let copier_token = std::env::var("TOKEN_COPIER").unwrap_or_else(|_| "mock_token_copier_123".to_string());
    let pipe_name = std::env::var("PIPE_NAME").unwrap_or_else(|_| "traderapp_copier".to_string());
    let idempotency_log = std::env::var("IDEMPOTENCY_LOG").unwrap_or_else(|_| "processed_ids.log".to_string());

    info!("Iniciando TraderApp Copier v1.0.0...");
    info!("API URL: {}, Pipe Name: {}", api_url, pipe_name);

    // Canal asíncrono acotado entre Named Pipes y la cola de procesamiento
    let (tx, rx) = mpsc::channel(1000);

    // Inicializar cliente API
    let api_client = ApiClient::new(&api_url, &copier_token);

    // Inicializar cola asíncrona FIFO con idempotencia en disco
    let mut async_queue = AsyncQueue::new(rx, api_client, &idempotency_log);
    tokio::spawn(async move {
        async_queue.run().await;
    });

    // Inicializar servidor de Named Pipes IPC
    let pipe_manager = PipeManager::new(&pipe_name);
    let pipe_tx = tx.clone();
    tokio::spawn(async move {
        if let Err(e) = pipe_manager.run_server(pipe_tx).await {
            tracing::error!("Servidor de Named Pipes finalizado con error: {}", e);
        }
    });

    // Inicializar UI (Slint placeholder / app window)
    let _ui_handle = ui::AppWindow::new();
    info!("TraderApp Copier corriendo en segundo plano y escuchando terminales.");

    // Mantener proceso vivo
    tokio::signal::ctrl_c().await?;
    info!("Apagando TraderApp Copier...");

    Ok(())
}
