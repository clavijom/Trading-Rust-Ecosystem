use axum::{
    extract::Request,
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::env;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Copier,
    TradeJournal,
    ResearchJournal,
}

#[derive(Clone)]
pub struct AuthConfig {
    pub copier_token: String,
    pub trade_journal_token: String,
    pub research_journal_token: String,
}

impl AuthConfig {
    pub fn from_env() -> Self {
        let copier_token = env::var("TOKEN_COPIER")
            .unwrap_or_else(|_| "change_me_secure_copier_token_123".to_string());
        let trade_journal_token = env::var("TOKEN_TRADE_JOURNAL")
            .unwrap_or_else(|_| "change_me_secure_trade_journal_token_456".to_string());
        let research_journal_token = env::var("TOKEN_RESEARCH_JOURNAL")
            .unwrap_or_else(|_| "change_me_secure_research_journal_token_789".to_string());

        Self {
            copier_token,
            trade_journal_token,
            research_journal_token,
        }
    }

    pub fn validate(&self, scope: Scope, token: &str) -> bool {
        match scope {
            Scope::Copier => !self.copier_token.is_empty() && token == self.copier_token,
            Scope::TradeJournal => !self.trade_journal_token.is_empty() && token == self.trade_journal_token,
            Scope::ResearchJournal => !self.research_journal_token.is_empty() && token == self.research_journal_token,
        }
    }
}

pub async fn verify_token_for_scope(
    req: Request,
    next: Next,
    scope: Scope,
) -> Response {
    let auth_header = req.headers().get(header::AUTHORIZATION);
    
    let token = match auth_header {
        Some(value) => {
            let s = match value.to_str() {
                Ok(v) => v,
                Err(_) => return StatusCode::UNAUTHORIZED.into_response(),
            };
            if let Some(t) = s.strip_prefix("Bearer ") {
                t.trim()
            } else {
                return StatusCode::UNAUTHORIZED.into_response();
            }
        }
        None => return StatusCode::UNAUTHORIZED.into_response(),
    };

    let config = AuthConfig::from_env();
    if !config.validate(scope, token) {
        let valid_any = config.validate(Scope::Copier, token)
            || config.validate(Scope::TradeJournal, token)
            || config.validate(Scope::ResearchJournal, token);

        if valid_any {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "FORBIDDEN_SCOPE", "message": "Token does not have required scope." })),
            )
                .into_response();
        } else {
            return StatusCode::UNAUTHORIZED.into_response();
        }
    }

    next.run(req).await
}

pub async fn verify_copier(req: Request, next: Next) -> Response {
    verify_token_for_scope(req, next, Scope::Copier).await
}

pub async fn verify_trade_journal(req: Request, next: Next) -> Response {
    verify_token_for_scope(req, next, Scope::TradeJournal).await
}

pub async fn verify_research_journal(req: Request, next: Next) -> Response {
    verify_token_for_scope(req, next, Scope::ResearchJournal).await
}

pub async fn verify_copier_or_trade_journal(req: Request, next: Next) -> Response {
    let auth_header = req.headers().get(header::AUTHORIZATION);
    let token = match auth_header {
        Some(value) => {
            match value.to_str() {
                Ok(s) => {
                    if let Some(t) = s.strip_prefix("Bearer ") {
                        t.trim()
                    } else {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                }
                Err(_) => return StatusCode::UNAUTHORIZED.into_response(),
            }
        }
        None => return StatusCode::UNAUTHORIZED.into_response(),
    };

    let config = AuthConfig::from_env();
    if config.validate(Scope::Copier, token) || config.validate(Scope::TradeJournal, token) {
        next.run(req).await
    } else {
        let valid_any = config.validate(Scope::ResearchJournal, token);
        if valid_any {
            (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "FORBIDDEN_SCOPE", "message": "Token does not have required scope." })),
            )
                .into_response()
        } else {
            StatusCode::UNAUTHORIZED.into_response()
        }
    }
}
