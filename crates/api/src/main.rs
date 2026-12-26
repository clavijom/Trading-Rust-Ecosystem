mod routes;
mod db;
mod auth;

use axum::{
    routing::get,
    Router,
};
use std::net::SocketAddr;
use tracing_subscriber;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let app = Router::new().route("/api/v1/health", get(health));

    let addr: SocketAddr = "0.0.0.0:8080".parse().unwrap();
    tracing::info!("TraderApp API escuchando en {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> &'static str {
    "ok"
}
