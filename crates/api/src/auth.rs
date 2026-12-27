use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::Response,
};
use std::env;

pub async fn verify_token(req: Request, next: Next) -> Result<Response, StatusCode> {
    let auth_header = req.headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok());

    let token = match auth_header {
        Some(h) if h.starts_with("Bearer ") => &h[7..],
        _ => return Err(StatusCode::UNAUTHORIZED),
    };

    let copier_token = env::var("TOKEN_COPIER").unwrap_or_else(|_| "copier_secret_token".to_string());
    let trade_token = env::var("TOKEN_TRADE_JOURNAL").unwrap_or_else(|_| "trade_secret_token".to_string());
    let research_token = env::var("TOKEN_RESEARCH_JOURNAL").unwrap_or_else(|_| "research_secret_token".to_string());

    if token == copier_token || token == trade_token || token == research_token {
        Ok(next.run(req).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}
