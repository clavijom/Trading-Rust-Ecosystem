mod auth;
mod db;
mod routes;

use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use tracing_subscriber;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let pool = db::init_db().await.expect("Failed to initialize database");
    let app_state = routes::AppState { db: pool };

    let protected_routes = Router::new()
        .route("/api/v1/executions", post(routes::post_execution))
        .route("/api/v1/reconciliation/snapshots", post(routes::post_snapshot))
        .route("/api/v1/reconciliation/alerts", get(routes::get_alerts))
        .route("/api/v1/trades", get(routes::list_trades))
        .route("/api/v1/trades/:trade_id", get(routes::get_trade_detail))
        .route("/api/v1/research/accounts/:account_id/export", get(routes::export_research))
        .layer(middleware::from_fn(auth::verify_token))
        .with_state(app_state.clone());

    let app = Router::new()
        .route("/api/v1/health", get(routes::health))
        .merge(protected_routes)
        .with_state(app_state);

    let addr: SocketAddr = "0.0.0.0:8080".parse().unwrap();
    tracing::info!("TraderApp API escuchando en {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
