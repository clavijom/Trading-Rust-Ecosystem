use mongodb::{Client, Database, IndexModel};
use mongodb::options::ClientOptions;
use bson::doc;

pub async fn init_db() -> Result<(Client, Database), mongodb::error::Error> {
    let mongo_uri = std::env::var("MONGODB_URI")
        .unwrap_or_else(|_| "mongodb://127.0.0.1:27017/?replicaSet=rs0".to_string());
    let mongo_db = std::env::var("MONGODB_DB")
        .unwrap_or_else(|_| "traderapp".to_string());

    let client_options = ClientOptions::parse(&mongo_uri).await?;
    let client = Client::with_options(client_options)?;
    let db = client.database(&mongo_db);

    // Best-effort index creation
    let trades_coll = db.collection::<bson::Document>("trades");
    let _ = trades_coll.create_index(
        IndexModel::builder().keys(doc! { "account_id": 1 }).build(),
        None,
    ).await;
    let _ = trades_coll.create_index(
        IndexModel::builder().keys(doc! { "state": 1 }).build(),
        None,
    ).await;
    let _ = trades_coll.create_index(
        IndexModel::builder().keys(doc! { "opened_at": -1 }).build(),
        None,
    ).await;

    let executions_coll = db.collection::<bson::Document>("executions");
    let _ = executions_coll.create_index(
        IndexModel::builder().keys(doc! { "trade_id": 1 }).build(),
        None,
    ).await;

    Ok((client, db))
}
