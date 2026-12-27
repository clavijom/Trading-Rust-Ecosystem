use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, Row};

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct ExecutionRequest {
    pub idempotency_id: String,
    pub trade_id: String,
    pub account_id: String,
    pub symbol: String,
    pub terminal_id: String,
    pub side: String,
    pub action: i32,
    pub fill_volume_scaled: i64,
    pub fill_price_scaled: i64,
    pub commission_scaled: i64,
    pub is_manual_close: bool,
    pub executed_at: String,
}

#[derive(Deserialize, Serialize)]
pub struct SnapshotRequest {
    pub terminal_id: String,
    pub positions: serde_json::Value,
}

#[derive(Deserialize)]
pub struct TradeQuery {
    pub account_id: Option<String>,
    pub state: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Serialize)]
pub struct TradeRow {
    pub trade_id: String,
    pub account_id: String,
    pub symbol: String,
    pub direction: String,
    pub state: String,
    pub net_volume_scaled: i64,
    pub total_commission_scaled: i64,
    pub net_pnl_scaled: i64,
    pub opened_at: String,
    pub closed_at: Option<String>,
}

#[derive(Serialize)]
pub struct ExecutionRow {
    pub idempotency_id: String,
    pub terminal_id: String,
    pub side: String,
    pub action: i32,
    pub fill_volume_scaled: i64,
    pub fill_price_scaled: i64,
    pub commission_scaled: i64,
    pub is_manual_close: bool,
    pub executed_at: String,
}

pub async fn health() -> &'static str {
    "ok"
}

pub async fn post_execution(
    State(state): State<AppState>,
    Json(payload): Json<ExecutionRequest>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    let mut tx = state.db.begin().await.map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
    })?;

    let existing = sqlx::query(
        "SELECT idempotency_id FROM processed_ids WHERE idempotency_id = ?"
    )
    .bind(&payload.idempotency_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
    })?;

    if existing.is_some() {
        return Ok(StatusCode::OK);
    }

    sqlx::query(
        "INSERT INTO processed_ids (idempotency_id) VALUES (?)"
    )
    .bind(&payload.idempotency_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
    })?;

    sqlx::query(
        r#"
        INSERT INTO executions (idempotency_id, trade_id, terminal_id, side, action, fill_volume_scaled, fill_price_scaled, commission_scaled, is_manual_close, executed_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#
    )
    .bind(&payload.idempotency_id)
    .bind(&payload.trade_id)
    .bind(&payload.terminal_id)
    .bind(&payload.side)
    .bind(payload.action)
    .bind(payload.fill_volume_scaled)
    .bind(payload.fill_price_scaled)
    .bind(payload.commission_scaled)
    .bind(payload.is_manual_close)
    .bind(&payload.executed_at)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
    })?;

    let existing_trade = sqlx::query(
        "SELECT direction, state, net_volume_scaled, total_commission_scaled FROM trades WHERE trade_id = ?"
    )
    .bind(&payload.trade_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
    })?;

    let delta_vol = if payload.side == "BUY" { payload.fill_volume_scaled } else { -payload.fill_volume_scaled };

    match existing_trade {
        Some(row) => {
            let direction: String = row.get("direction");
            let net_volume_scaled: i64 = row.get("net_volume_scaled");
            let total_commission_scaled: i64 = row.get("total_commission_scaled");

            let new_vol = net_volume_scaled + delta_vol;
            let new_comm = total_commission_scaled + payload.commission_scaled;
            
            let (new_state, new_dir) = if new_vol == 0 {
                ("CLOSED".to_string(), direction)
            } else if (direction == "BUY" && new_vol < 0) || (direction == "SELL" && new_vol > 0) {
                ("REVERSADO".to_string(), "AMBAS".to_string())
            } else if new_vol.abs() < net_volume_scaled.abs() {
                ("PARTIAL".to_string(), direction)
            } else {
                ("OPEN".to_string(), direction)
            };

            let closed_at = if new_state == "CLOSED" { Some(payload.executed_at.clone()) } else { None };

            sqlx::query(
                r#"
                UPDATE trades 
                SET state = ?, net_volume_scaled = ?, total_commission_scaled = ?, direction = ?, closed_at = COALESCE(?, closed_at)
                WHERE trade_id = ?
                "#
            )
            .bind(new_state)
            .bind(new_vol)
            .bind(new_comm)
            .bind(new_dir)
            .bind(closed_at)
            .bind(&payload.trade_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
            })?;
        },
        None => {
            let initial_vol = delta_vol;
            let initial_state = if initial_vol == 0 { "CLOSED" } else { "OPEN" };
            let closed_at = if initial_state == "CLOSED" { Some(payload.executed_at.clone()) } else { None };

            sqlx::query(
                r#"
                INSERT INTO trades (trade_id, account_id, symbol, direction, state, net_volume_scaled, total_commission_scaled, net_pnl_scaled, opened_at, closed_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?)
                "#
            )
            .bind(&payload.trade_id)
            .bind(&payload.account_id)
            .bind(&payload.symbol)
            .bind(&payload.side)
            .bind(initial_state)
            .bind(initial_vol)
            .bind(payload.commission_scaled)
            .bind(&payload.executed_at)
            .bind(closed_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
            })?;
        }
    }

    tx.commit().await.map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() })))
    })?;

    Ok(StatusCode::OK)
}

pub async fn post_snapshot(
    State(_state): State<AppState>,
    Json(_payload): Json<SnapshotRequest>,
) -> StatusCode {
    StatusCode::OK
}

pub async fn get_alerts(
    State(_state): State<AppState>,
) -> Json<Vec<serde_json::Value>> {
    Json(vec![])
}

pub async fn list_trades(
    State(state): State<AppState>,
    Query(query): Query<TradeQuery>,
) -> Result<Json<Vec<TradeRow>>, StatusCode> {
    let limit = query.limit.unwrap_or(50);
    let offset = query.offset.unwrap_or(0);

    let mut sql = String::from("SELECT trade_id, account_id, symbol, direction, state, net_volume_scaled, total_commission_scaled, net_pnl_scaled, opened_at, closed_at FROM trades WHERE 1=1");
    
    if query.account_id.is_some() {
        sql.push_str(" AND account_id = ?");
    }
    if query.state.is_some() {
        sql.push_str(" AND state = ?");
    }
    if query.from.is_some() {
        sql.push_str(" AND opened_at >= ?");
    }
    if query.to.is_some() {
        sql.push_str(" AND opened_at <= ?");
    }
    sql.push_str(" LIMIT ? OFFSET ?");

    let mut q = sqlx::query(&sql);
    if let Some(ref acc) = query.account_id {
        q = q.bind(acc);
    }
    if let Some(ref st) = query.state {
        q = q.bind(st);
    }
    if let Some(ref from) = query.from {
        q = q.bind(from);
    }
    if let Some(ref to) = query.to {
        q = q.bind(to);
    }
    q = q.bind(limit).bind(offset);

    let rows = q.fetch_all(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let trades = rows.into_iter().map(|row| TradeRow {
        trade_id: row.get("trade_id"),
        account_id: row.get("account_id"),
        symbol: row.get("symbol"),
        direction: row.get("direction"),
        state: row.get("state"),
        net_volume_scaled: row.get("net_volume_scaled"),
        total_commission_scaled: row.get("total_commission_scaled"),
        net_pnl_scaled: row.get("net_pnl_scaled"),
        opened_at: row.get("opened_at"),
        closed_at: row.get("closed_at"),
    }).collect();

    Ok(Json(trades))
}

pub async fn get_trade_detail(
    State(state): State<AppState>,
    Path(trade_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let row = sqlx::query(
        "SELECT trade_id, account_id, symbol, direction, state, net_volume_scaled, total_commission_scaled, net_pnl_scaled, opened_at, closed_at FROM trades WHERE trade_id = ?"
    )
    .bind(&trade_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let row = match row {
        Some(r) => r,
        None => return Err(StatusCode::NOT_FOUND),
    };

    let trade = TradeRow {
        trade_id: row.get("trade_id"),
        account_id: row.get("account_id"),
        symbol: row.get("symbol"),
        direction: row.get("direction"),
        state: row.get("state"),
        net_volume_scaled: row.get("net_volume_scaled"),
        total_commission_scaled: row.get("total_commission_scaled"),
        net_pnl_scaled: row.get("net_pnl_scaled"),
        opened_at: row.get("opened_at"),
        closed_at: row.get("closed_at"),
    };

    let exec_rows = sqlx::query(
        "SELECT idempotency_id, terminal_id, side, action, fill_volume_scaled, fill_price_scaled, commission_scaled, is_manual_close, executed_at FROM executions WHERE trade_id = ?"
    )
    .bind(&trade_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let executions: Vec<ExecutionRow> = exec_rows.into_iter().map(|er| ExecutionRow {
        idempotency_id: er.get("idempotency_id"),
        terminal_id: er.get("terminal_id"),
        side: er.get("side"),
        action: er.get("action"),
        fill_volume_scaled: er.get("fill_volume_scaled"),
        fill_price_scaled: er.get("fill_price_scaled"),
        commission_scaled: er.get("commission_scaled"),
        is_manual_close: er.get("is_manual_close"),
        executed_at: er.get("executed_at"),
    }).collect();

    Ok(Json(serde_json::json!({
        "trade": trade,
        "executions": executions
    })))
}

pub async fn export_research(
    State(state): State<AppState>,
    Path(account_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let consent = headers.get("X-Manual-Consent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("false");

    if consent != "true" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "MANUAL_CONSENT_REQUIRED",
                "message": "Missing or invalid X-Manual-Consent header."
            }))
        ));
    }

    let rows = sqlx::query(
        "SELECT trade_id, account_id, symbol, direction, state, net_volume_scaled, total_commission_scaled, net_pnl_scaled, opened_at, closed_at FROM trades WHERE account_id = ?"
    )
    .bind(&account_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() }))))?;

    let trades: Vec<TradeRow> = rows.into_iter().map(|row| TradeRow {
        trade_id: row.get("trade_id"),
        account_id: row.get("account_id"),
        symbol: row.get("symbol"),
        direction: row.get("direction"),
        state: row.get("state"),
        net_volume_scaled: row.get("net_volume_scaled"),
        total_commission_scaled: row.get("total_commission_scaled"),
        net_pnl_scaled: row.get("net_pnl_scaled"),
        opened_at: row.get("opened_at"),
        closed_at: row.get("closed_at"),
    }).collect();

    Ok(Json(serde_json::json!({
        "account_id": account_id,
        "trades": trades
    })))
}
