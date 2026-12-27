use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use mongodb::{Client, Database};
use serde::{Deserialize, Serialize};
use serde_json::json;
use futures_util::StreamExt;
use bson::doc;

#[derive(Clone)]
pub struct AppState {
    pub client: Client,
    pub db: Database,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionRequest {
    pub idempotency_id: String,
    pub trade_id: String,
    pub account_id: String,
    pub terminal_id: String,
    pub symbol: String,
    pub side: String, // "BUY" or "SELL"
    pub action: i32,  // 1 = OPEN, 2 = CLOSE
    pub fill_volume_scaled: i64,
    pub fill_price_scaled: i64,
    pub commission_scaled: i64, // negative = cost
    pub is_manual_close: bool,
    pub executed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotRequest {
    pub account_id: String,
    pub terminal_id: String,
    pub positions: Vec<serde_json::Value>,
    pub timestamp: String,
}

#[derive(Debug, Deserialize)]
pub struct TradeQueryFilter {
    pub account_id: Option<String>,
    pub state: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Trade {
    pub trade_id: String,
    pub account_id: String,
    pub symbol: String,
    pub direction: String, // "BUY", "SELL", "AMBAS"
    pub state: String,     // "OPEN", "PARTIAL", "CLOSED", "REVERSADO"
    pub net_volume_scaled: i64,
    pub total_commission_scaled: i64,
    pub net_pnl_scaled: i64,
    pub opened_at: String,
    pub closed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExecutionRecord {
    pub idempotency_id: String,
    pub trade_id: String,
    pub terminal_id: String,
    pub side: String,
    pub action: i32,
    pub fill_volume_scaled: i64,
    pub fill_price_scaled: i64,
    pub commission_scaled: i64,
    pub is_manual_close: bool,
    pub executed_at: String,
}

/// Pure function to compute trade transition given current trade (if any) and execution request.
/// Returns (updated_trade, execution_record) or an error string.
pub fn compute_trade_transition(
    existing_trade: Option<Trade>,
    req: &ExecutionRequest,
) -> Result<(Trade, ExecutionRecord), String> {
    if req.action != 1 && req.action != 2 {
        return Err("Action must be 1 (OPEN) or 2 (CLOSE).".to_string());
    }
    if req.side != "BUY" && req.side != "SELL" {
        return Err("Side must be BUY or SELL.".to_string());
    }
    if req.commission_scaled > 0 {
        return Err("Commission scaled must be negative or zero (costs).".to_string());
    }

    let exec_rec = ExecutionRecord {
        idempotency_id: req.idempotency_id.clone(),
        trade_id: req.trade_id.clone(),
        terminal_id: req.terminal_id.clone(),
        side: req.side.clone(),
        action: req.action,
        fill_volume_scaled: req.fill_volume_scaled,
        fill_price_scaled: req.fill_price_scaled,
        commission_scaled: req.commission_scaled,
        is_manual_close: req.is_manual_close,
        executed_at: req.executed_at.clone(),
    };

    match existing_trade {
        None => {
            let direction = req.side.clone();
            let net_volume = req.fill_volume_scaled;
            let state = if net_volume <= 0 {
                "CLOSED".to_string()
            } else {
                "OPEN".to_string()
            };

            let trade = Trade {
                trade_id: req.trade_id.clone(),
                account_id: req.account_id.clone(),
                symbol: req.symbol.clone(),
                direction,
                state,
                net_volume_scaled: net_volume,
                total_commission_scaled: req.commission_scaled,
                net_pnl_scaled: 0,
                opened_at: req.executed_at.clone(),
                closed_at: if net_volume == 0 { Some(req.executed_at.clone()) } else { None },
            };
            Ok((trade, exec_rec))
        }
        Some(mut trade) => {
            trade.total_commission_scaled += req.commission_scaled;

            let volume_delta = if trade.direction == req.side {
                req.fill_volume_scaled
            } else {
                -req.fill_volume_scaled
            };

            let new_net_volume = trade.net_volume_scaled + volume_delta;

            let flipped = (trade.net_volume_scaled > 0 && new_net_volume < 0)
                || (trade.net_volume_scaled < 0 && new_net_volume > 0);

            if flipped || (trade.net_volume_scaled != 0 && new_net_volume == 0) {
                if flipped {
                    trade.direction = "AMBAS".to_string();
                    trade.state = "REVERSADO".to_string();
                } else {
                    trade.state = "CLOSED".to_string();
                    trade.closed_at = Some(req.executed_at.clone());
                }
                trade.net_volume_scaled = new_net_volume;
            } else if new_net_volume == 0 {
                trade.state = "CLOSED".to_string();
                trade.net_volume_scaled = 0;
                trade.closed_at = Some(req.executed_at.clone());
            } else {
                trade.net_volume_scaled = new_net_volume;
                if trade.net_volume_scaled.abs() < 1_000_000 {
                    trade.state = "PARTIAL".to_string();
                } else {
                    trade.state = "OPEN".to_string();
                }
            }

            Ok((trade, exec_rec))
        }
    }
}

pub async fn health() -> impl IntoResponse {
    "ok"
}

pub async fn post_execution(
    State(state): State<AppState>,
    Json(req): Json<ExecutionRequest>,
) -> impl IntoResponse {
    let mut session = match state.client.start_session(None).await {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "DB_SESSION_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    let processed_coll = state.db.collection::<bson::Document>("processed_ids");
    let trades_coll = state.db.collection::<bson::Document>("trades");
    let executions_coll = state.db.collection::<bson::Document>("executions");

    let idoc_filter = doc! { "_id": &req.idempotency_id };
    match processed_coll.find_one(idoc_filter.clone(), None).await {
        Ok(Some(_)) => {
            return (StatusCode::OK, Json(json!({ "status": "already_processed" }))).into_response();
        }
        Ok(None) => {}
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
            )
                .into_response();
        }
    }

    let txn_result = session.start_transaction(None).await;
    if let Err(e) = txn_result {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "TXN_START_ERROR", "message": e.to_string() })),
        )
            .into_response();
    }

    let trade_filter = doc! { "_id": &req.trade_id };
    let existing_doc = trades_coll.find_one_with_session(trade_filter.clone(), None, &mut session).await;

    let existing_trade = match existing_doc {
        Ok(Some(doc)) => match bson::from_document::<Trade>(doc) {
            Ok(t) => Some(t),
            Err(_) => None,
        },
        _ => None,
    };

    let (updated_trade, execution_record) = match compute_trade_transition(existing_trade, &req) {
        Ok(res) => res,
        Err(err_msg) => {
            let _ = session.abort_transaction().await;
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "INVALID_TRANSITION", "message": err_msg })),
            )
                .into_response();
        }
    };

    let processed_doc = doc! { "_id": &req.idempotency_id, "created_at": chrono::Utc::now().to_rfc3339() };
    if let Err(e) = processed_coll.insert_one_with_session(processed_doc, None, &mut session).await {
        let _ = session.abort_transaction().await;
        if e.to_string().contains("11000") || e.to_string().contains("duplicate") {
            return (StatusCode::OK, Json(json!({ "status": "already_processed" }))).into_response();
        }
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
        )
            .into_response();
    }

    let trade_bson = match bson::to_document(&updated_trade) {
        Ok(d) => d,
        Err(e) => {
            let _ = session.abort_transaction().await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "BSON_ERROR", "message": e.to_string() })),
            )
                .into_response();
        }
    };

    let update_doc = doc! { "$set": trade_bson };
    if let Err(e) = trades_coll.update_one_with_session(trade_filter, update_doc, mongodb::options::UpdateOptions::builder().upsert(true).build(), &mut session).await {
        let _ = session.abort_transaction().await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
        )
            .into_response();
    }

    let exec_bson = match bson::to_document(&execution_record) {
        Ok(d) => d,
        Err(e) => {
            let _ = session.abort_transaction().await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "BSON_ERROR", "message": e.to_string() })),
            )
                .into_response();
        }
    };

    if let Err(e) = executions_coll.insert_one_with_session(exec_bson, None, &mut session).await {
        let _ = session.abort_transaction().await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
        )
            .into_response();
    }

    if let Err(e) = session.commit_transaction().await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "TXN_COMMIT_ERROR", "message": e.to_string() })),
        )
            .into_response();
    }

    (StatusCode::OK, Json(json!({ "status": "success", "trade_id": req.trade_id }))).into_response()
}

pub async fn post_snapshot(
    State(state): State<AppState>,
    Json(req): Json<SnapshotRequest>,
) -> impl IntoResponse {
    let snapshots_coll = state.db.collection::<bson::Document>("reconciliation_snapshots");
    let doc = match bson::to_document(&req) {
        Ok(d) => d,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "BSON_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    if let Err(e) = snapshots_coll.insert_one(doc, None).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
        )
            .into_response();
    }

    (StatusCode::OK, Json(json!({ "status": "snapshot_recorded" }))).into_response()
}

pub async fn get_alerts(
    State(state): State<AppState>,
) -> impl IntoResponse {
    let alerts_coll = state.db.collection::<bson::Document>("reconciliation_alerts");
    let mut cursor = match alerts_coll.find(None, None).await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    let mut alerts = Vec::new();
    while let Some(result) = cursor.next().await {
        if let Ok(doc) = result {
            alerts.push(doc);
        }
    }

    (StatusCode::OK, Json(alerts)).into_response()
}

pub async fn list_trades(
    State(state): State<AppState>,
    Query(filter): Query<TradeQueryFilter>,
) -> impl IntoResponse {
    let trades_coll = state.db.collection::<bson::Document>("trades");
    
    let mut query_doc = doc! {};
    if let Some(acc) = filter.account_id {
        query_doc.insert("account_id", acc);
    }
    if let Some(st) = filter.state {
        query_doc.insert("state", st);
    }

    let limit = filter.limit.unwrap_or(50).clamp(1, 500);
    let skip = filter.offset.unwrap_or(0);

    let options = mongodb::options::FindOptions::builder()
        .limit(limit)
        .skip(skip as u64)
        .sort(doc! { "opened_at": -1 })
        .build();

    let mut cursor = match trades_coll.find(query_doc, options).await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    let mut trades = Vec::new();
    while let Some(result) = cursor.next().await {
        if let Ok(doc) = result {
            if let Ok(trade) = bson::from_document::<Trade>(doc) {
                trades.push(trade);
            }
        }
    }

    (StatusCode::OK, Json(trades)).into_response()
}

pub async fn get_trade_detail(
    State(state): State<AppState>,
    Path(trade_id): Path<String>,
) -> impl IntoResponse {
    let trades_coll = state.db.collection::<bson::Document>("trades");
    let executions_coll = state.db.collection::<bson::Document>("executions");

    let trade_doc = match trades_coll.find_one(doc! { "_id": &trade_id }, None).await {
        Ok(Some(d)) => d,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "NOT_FOUND", "message": "Trade not found." })),
            )
                .into_response()
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    let trade: Trade = match bson::from_document(trade_doc) {
        Ok(t) => t,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "BSON_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    let mut exec_cursor = match executions_coll.find(doc! { "trade_id": &trade_id }, None).await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    let mut executions = Vec::new();
    while let Some(result) = exec_cursor.next().await {
        if let Ok(doc) = result {
            if let Ok(exec) = bson::from_document::<ExecutionRecord>(doc) {
                executions.push(exec);
            }
        }
    }

    (
        StatusCode::OK,
        Json(json!({
            "trade": trade,
            "executions": executions
        })),
    )
        .into_response()
}

pub async fn export_research(
    State(state): State<AppState>,
    Path(account_id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let consent = headers.get("X-Manual-Consent");
    let is_valid_consent = match consent {
        Some(val) => val.to_str().unwrap_or("").eq_ignore_ascii_case("true"),
        None => false,
    };

    if !is_valid_consent {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "MANUAL_CONSENT_REQUIRED",
                "message": "Missing or invalid X-Manual-Consent header."
            })),
        )
            .into_response();
    }

    let trades_coll = state.db.collection::<bson::Document>("trades");
    let mut cursor = match trades_coll.find(doc! { "account_id": &account_id }, None).await {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "DB_ERROR", "message": e.to_string() })),
            )
                .into_response()
        }
    };

    let mut trades = Vec::new();
    while let Some(result) = cursor.next().await {
        if let Ok(doc) = result {
            if let Ok(trade) = bson::from_document::<Trade>(doc) {
                trades.push(trade);
            }
        }
    }

    (
        StatusCode::OK,
        Json(json!({
            "account_id": account_id,
            "trades": trades
        })),
    )
        .into_response()
}
