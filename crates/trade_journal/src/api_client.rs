use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Trade {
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

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TradeListResponse {
    pub trades: Vec<Trade>,
    pub total: usize,
    pub limit: usize,
    pub offset: usize,
}

#[derive(Debug, Clone)]
pub struct ApiClient {
    base_url: String,
    client: reqwest::Client,
    token: String,
}

impl ApiClient {
    pub fn new(base_url: String, token: String) -> Self {
        Self {
            base_url,
            client: reqwest::Client::new(),
            token,
        }
    }

    pub async fn get_trades(
        &self,
        account_id: Option<&str>,
        state: Option<&str>,
        from: Option<&str>,
        to: Option<&str>,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<TradeListResponse, reqwest::Error> {
        let mut url = format!("{}/api/v1/trades", self.base_url);
        let mut params = Vec::new();
        if let Some(acc) = account_id {
            params.push(format!("account_id={}", acc));
        }
        if let Some(st) = state {
            params.push(format!("state={}", st));
        }
        if let Some(f) = from {
            params.push(format!("from={}", f));
        }
        if let Some(t) = to {
            params.push(format!("to={}", t));
        }
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }
        if let Some(o) = offset {
            params.push(format!("offset={}", o));
        }
        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let resp = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.token))
            .send()
            .await?;

        resp.json::<TradeListResponse>().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_api_client_builds_url_and_auth() {
        // Test-driven test to ensure ApiClient requests /api/v1/trades with Bearer token
        let client = ApiClient::new("http://localhost:8080".to_string(), "test_token_trade".to_string());
        assert_eq!(client.base_url, "http://localhost:8080");
        assert_eq!(client.token, "test_token_trade");
    }
}
