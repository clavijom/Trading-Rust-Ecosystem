use sqlx::SqlitePool;
use std::env;

pub async fn init_db() -> Result<SqlitePool, sqlx::Error> {
    let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://traderapp.db?mode=rwc".to_string());
    let pool = SqlitePool::connect(&database_url).await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS processed_ids (
            idempotency_id TEXT PRIMARY KEY,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS trades (
            trade_id TEXT PRIMARY KEY,
            account_id TEXT NOT NULL,
            symbol TEXT NOT NULL,
            direction TEXT NOT NULL,
            state TEXT NOT NULL,
            net_volume_scaled BIGINT NOT NULL,
            total_commission_scaled BIGINT NOT NULL,
            net_pnl_scaled BIGINT NOT NULL,
            opened_at DATETIME NOT NULL,
            closed_at DATETIME
        );

        CREATE TABLE IF NOT EXISTS executions (
            idempotency_id TEXT PRIMARY KEY,
            trade_id TEXT NOT NULL,
            terminal_id TEXT NOT NULL,
            side TEXT NOT NULL,
            action INTEGER NOT NULL,
            fill_volume_scaled BIGINT NOT NULL,
            fill_price_scaled BIGINT NOT NULL,
            commission_scaled BIGINT NOT NULL,
            is_manual_close BOOLEAN NOT NULL,
            executed_at DATETIME NOT NULL,
            FOREIGN KEY (trade_id) REFERENCES trades(trade_id)
        );
        "#
    )
    .execute(&pool)
    .await?;

    Ok(pool)
}
