mod pipe_client;
mod async_queue;
mod api_client;
mod ui;

use slint;
use tracing_subscriber;

slint::include_modules!();

fn main() {
    tracing_subscriber::fmt::init();

    // Ventana principal de TraderApp copier
    let _ui = ui::AppWindow::new();

    tracing::info!("TraderApp copier iniciado (modo placeholder v1.0.0)");
    println!("TraderApp copier - App de escritorio Windows (Rust + Slint + Named Pipes)");
    println!("Ejecutar en el equipo con terminales MT5/NT8 para conectar mediante Named Pipes.");
}
