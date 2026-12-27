mod api_client;
mod ui;

use tracing_subscriber;

fn main() {
    tracing_subscriber::fmt::init();

    let _ui = ui::AppWindow::new();

    tracing::info!("TraderApp trade_journal iniciado (modo placeholder v1.0.0)");
    println!("TraderApp journaling - Módulo Diario de Trades (Rust + Slint + API en la nube)");
    println!("Consume ejecuciones vía API con scope:trade_journal");
}
