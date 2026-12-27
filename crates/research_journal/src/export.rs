use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResearchExportResponse {
    pub account_id: String,
    pub initial_capital_scaled: i64,
    pub final_capital_scaled: i64,
    pub trades: Vec<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct ResearchApiClient {
    base_url: String,
    client: reqwest::Client,
    token: String,
}

impl ResearchApiClient {
    pub fn new(base_url: String, token: String) -> Self {
        Self {
            base_url,
            client: reqwest::Client::new(),
            token,
        }
    }

    /// Exporta datos de investigación de una cuenta.
    /// Exige obligatoriamente el header `X-Manual-Consent: true`.
    /// Si `manual_consent` es false, rechaza la petición localmente o envía sin consentimiento provocando `403 MANUAL_CONSENT_REQUIRED`.
    pub async fn export_account_research(
        &self,
        account_id: &str,
        manual_consent: bool,
    ) -> Result<ResearchExportResponse, String> {
        if !manual_consent {
            return Err("MANUAL_CONSENT_REQUIRED".to_string());
        }

        let url = format!("{}/api/v1/research/accounts/{}/export", self.base_url, account_id);

        let resp = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("X-Manual-Consent", "true")
            .send()
            .await
            .map_err(|e| format!("HTTP request error: {}", e))?;

        if resp.status() == reqwest::StatusCode::FORBIDDEN {
            return Err("MANUAL_CONSENT_REQUIRED".to_string());
        }

        if !resp.status().is_success() {
            return Err(format!("API error status: {}", resp.status()));
        }

        let data = resp
            .json::<ResearchExportResponse>()
            .await
            .map_err(|e| format!("JSON decode error: {}", e))?;

        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_export_requires_manual_consent() {
        let client = ResearchApiClient::new("http://localhost:8080".to_string(), "token_research".to_string());
        
        // Without consent, should fail immediately with MANUAL_CONSENT_REQUIRED without making HTTP call
        let result = client.export_account_research("acc_123", false).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "MANUAL_CONSENT_REQUIRED");
    }
}
