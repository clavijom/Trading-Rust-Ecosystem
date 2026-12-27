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

    tracing::info!("Iniciando TraderApp API v1.0.0...");
    tracing::info!("Intentando conectar con la base de datos MongoDB...");

    let (client, db) = match db::init_db().await {
        Ok(res) => {
            tracing::info!("Base de datos inicializada correctamente.");
            res
        }
        Err(e) => {
            tracing::error!(error = ?e, "FATAL: Error al inicializar la base de datos MongoDB. Abortando.");
            std::process::exit(1);
        }
    };
    let app_state = routes::AppState { client, db };

    let copier_routes = Router::new()
        .route("/api/v1/executions", post(routes::post_execution))
        .route("/api/v1/reconciliation/snapshots", post(routes::post_snapshot))
        .layer(middleware::from_fn(auth::verify_copier));

    let alert_routes = Router::new()
        .route("/api/v1/reconciliation/alerts", get(routes::get_alerts))
        .layer(middleware::from_fn(auth::verify_copier_or_trade_journal));

    let trade_journal_routes = Router::new()
        .route("/api/v1/trades", get(routes::list_trades))
        .route("/api/v1/trades/:trade_id", get(routes::get_trade_detail))
        .layer(middleware::from_fn(auth::verify_trade_journal));

    let research_routes = Router::new()
        .route("/api/v1/research/accounts/:account_id/export", get(routes::export_research))
        .layer(middleware::from_fn(auth::verify_research_journal));

    let protected_routes = Router::new()
        .merge(copier_routes)
        .merge(alert_routes)
        .merge(trade_journal_routes)
        .merge(research_routes);

    let app = Router::new()
        .route("/api/v1/health", get(routes::health))
        .merge(protected_routes)
        .with_state(app_state);

    let host = std::env::var("API_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = std::env::var("API_PORT").unwrap_or_else(|_| "8080".to_string());
    let addr: SocketAddr = format!("{}:{}", host, port).parse().unwrap();
    
    tracing::info!("TraderApp API escuchando en {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    use routes::{ExecutionRequest, compute_trade_transition};

    fn test_app() -> Router {
        let client = mongodb::Client::with_options(mongodb::options::ClientOptions::default()).unwrap();
        let db = client.database("traderapp_test");
        let app_state = routes::AppState { client, db };

        let copier_routes = Router::new()
            .route("/api/v1/executions", post(routes::post_execution))
            .route("/api/v1/reconciliation/snapshots", post(routes::post_snapshot))
            .layer(middleware::from_fn(auth::verify_copier));

        let alert_routes = Router::new()
            .route("/api/v1/reconciliation/alerts", get(routes::get_alerts))
            .layer(middleware::from_fn(auth::verify_copier_or_trade_journal));

        let trade_journal_routes = Router::new()
            .route("/api/v1/trades", get(routes::list_trades))
            .route("/api/v1/trades/:trade_id", get(routes::get_trade_detail))
            .layer(middleware::from_fn(auth::verify_trade_journal));

        let research_routes = Router::new()
            .route("/api/v1/research/accounts/:account_id/export", get(routes::export_research))
            .layer(middleware::from_fn(auth::verify_research_journal));

        let protected_routes = Router::new()
            .merge(copier_routes)
            .merge(alert_routes)
            .merge(trade_journal_routes)
            .merge(research_routes);

        Router::new()
            .route("/api/v1/health", get(routes::health))
            .merge(protected_routes)
            .with_state(app_state)
    }

    #[tokio::test]
    async fn test_health_check() {
        std::env::set_var("TOKEN_COPIER", "copier_token");
        let app = test_app();
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_auth_unauthorized_and_forbidden() {
        std::env::set_var("TOKEN_COPIER", "copier_secret");
        std::env::set_var("TOKEN_TRADE_JOURNAL", ""); // empty trade journal token makes any other token be recognized as invalid scope rather than valid
        std::env::set_var("TOKEN_RESEARCH_JOURNAL", "research_secret");

        let app = test_app();

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/trades")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        // Using a valid token from copier scope on trade journal route -> 403 when trade journal token is configured or unmatched
        std::env::set_var("TOKEN_TRADE_JOURNAL", "trade_secret");
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/trades")
                    .header("Authorization", "Bearer copier_secret")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn test_research_export_manual_consent() {
        std::env::set_var("TOKEN_RESEARCH_JOURNAL", "research_secret");
        let app = test_app();

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/research/accounts/ACC123/export")
                    .header("Authorization", "Bearer research_secret")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/research/accounts/ACC123/export")
                    .header("Authorization", "Bearer research_secret")
                    .header("X-Manual-Consent", "false")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    #[test]
    fn test_compute_trade_transition_logic() {
        let req_open = ExecutionRequest {
            idempotency_id: "id_1".to_string(),
            trade_id: "trade_1".to_string(),
            account_id: "acc_1".to_string(),
            terminal_id: "term_1".to_string(),
            symbol: "EURUSD".to_string(),
            side: "BUY".to_string(),
            action: 1,
            fill_volume_scaled: 100_000_000,
            fill_price_scaled: 1_10000000,
            commission_scaled: -50,
            is_manual_close: false,
            executed_at: "2026-06-06T00:00:00Z".to_string(),
        };

        let (trade_open, _) = compute_trade_transition(None, &req_open).unwrap();
        assert_eq!(trade_open.state, "OPEN");
        assert_eq!(trade_open.direction, "BUY");
        assert_eq!(trade_open.net_volume_scaled, 100_000_000);
        assert_eq!(trade_open.total_commission_scaled, -50);

        let req_bad_comm = ExecutionRequest {
            idempotency_id: "id_2".to_string(),
            trade_id: "trade_1".to_string(),
            account_id: "acc_1".to_string(),
            terminal_id: "term_1".to_string(),
            symbol: "EURUSD".to_string(),
            side: "BUY".to_string(),
            action: 1,
            fill_volume_scaled: 100_000_000,
            fill_price_scaled: 1_10000000,
            commission_scaled: 10,
            is_manual_close: false,
            executed_at: "2026-06-06T00:00:00Z".to_string(),
        };
        assert!(compute_trade_transition(None, &req_bad_comm).is_err());
    }

    #[tokio::test]
    #[ignore = "Requires running MongoDB replica set"]
    async fn test_mongo_integration_transaction() {
    }
}
