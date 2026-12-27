mod ingestion;
mod export;
mod ui;

use tracing_subscriber;

fn main() {
    tracing_subscriber::fmt::init();

    let _ui = ui::AppWindow::new();

    tracing::info!("TraderApp research_journal iniciado (modo placeholder v1.0.0)");
    println!("TraderApp research - Módulo Diario de Investigación (Rust + Slint)");
    println!("Aislado por defecto. Requiere X-Manual-Consent: true para exportar del Journal.");
}
