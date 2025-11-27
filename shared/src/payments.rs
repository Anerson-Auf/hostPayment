use reqwest::*;
use serde::{Serialize, Deserialize};
use sha1::{Sha1, Digest};
use hmac::{Hmac, Mac};

pub struct BovaPayClient {
    pub uid: String,
    pub api_key: String,
    pub url:  String,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Currency {
    Rub,
    Uzs,
    Krw,
    Kgs,
    Azn,
    Ars,
    Inr,
    Jpy,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PayeerType {
    Ftd,
    Trust,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    Card,
    Sberpay,
    Sbp,
    AccountNumber,
    Crysis,
    International,
    QrNspk,
    Tinkoffclick,
    Alfaclick,
    UpiId,
    UpiIntent,
}

#[derive(Serialize, Debug)]
pub struct CreateP2PRequest {
    pub user_uuid: String,
    pub merchant_id: String,
    pub amount: i64,
    pub callback_url: String,
    pub redirect_url: Option<String>,
    pub email: Option<String>,
    pub customer_name: Option<String>,
    pub currency: String,
    pub payeer_identifier: String,
    pub payeer_ip: String,
    pub payeer_type: String,
    pub payment_method: String,
}

#[derive(Serialize)]
pub struct P2PTransactionRequest {
    pub user_uuid: String,
    pub merchant_id: String,
    pub payeer_identifier: String,
    pub payeer_ip: String,
    pub payeer_type: PayeerType,
    pub currency: Currency,
    pub payment_method: PaymentMethod,
    pub amount: u32,
    pub callback_url: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirect_url: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_name: Option<String>,
}

#[derive(Deserialize)]
pub struct P2PTransactionResponse {
    pub id: String,
    pub merchant_id: String,
    pub form_url: Option<String>,
    pub state: String,
    pub created_at: String,
    pub updated_at: String,
    pub close_at: Option<String>,
    pub currency: String,
    pub payment_method: String,
    pub callback_url: String,
    pub redirect_url: Option<String>,
    pub email: Option<String>,
    pub customer_name: Option<String>,
    pub amount: f64,
    pub fiat_amount: f64,
    pub old_fiat_amount: f64,
    pub rate: f64,
    pub service_commission: f64,
    pub total_amount: f64,
}

impl BovaPayClient {
    pub async fn init() -> anyhow::Result<Self> {
        let uid = std::env::var("BOVAPAY_UID")?;
        let api_key = std::env::var("BOVAPAY_API_KEY")?;
        let mode = std::env::var("MODE").unwrap_or_default();
        let url = match mode.to_lowercase().as_str() {
            "debug" => "https://sandbox.bovatech.cc",
            _ => "https://bovatech.cc",
        }
        .to_string();
        Ok(Self { uid, api_key, url })
    }
    fn sign(&self, body: &impl Serialize) -> anyhow::Result<String> {
        let json = serde_json::to_string(body)?;

        let to_hash = format!("{}{}", self.api_key, json);

        let mut hasher = Sha1::new();
        hasher.update(to_hash.as_bytes());
        let result = hasher.finalize();

        Ok(format!("{:x}", result))
    }
    pub async fn create_transaction(
        &self,
        req: &CreateP2PRequest
    ) -> anyhow::Result<serde_json::Value> {
        let signature = self.sign(req)?;

        let is_sandbox = self.url.contains("sandbox");
        let endpoint = if is_sandbox {
            "/p2p_transactions"
        } else {
            "/v1/p2p_transactions"
        };
        
        let url = format!("{}{}", self.url, endpoint);
        println!("[DEBUG] BovaPay URL: {}", url);
        println!("[DEBUG] BovaPay request: {}", serde_json::to_string_pretty(req)?);

        let res = reqwest::Client::new()
            .post(&url)
            .header("Content-Type", "application/json")
            .header("Signature", signature)
            .header("User-UUID", &self.uid)
            .json(req)
            .send()
            .await?;

        let status = res.status();
        let body = res.text().await?;
        
        println!("[DEBUG] BovaPay response status: {}", status);
        println!("[DEBUG] BovaPay response body: {}", body);

        if !status.is_success() {
            anyhow::bail!("BovaPay error {}: {}", status, body);
        }

        Ok(serde_json::from_str(&body)?)
    }
    pub async fn get_transaction(
        &self,
        id: &str
    ) -> anyhow::Result<P2PTransactionResponse> {

        let url = format!("{}/v1/p2p_transactions/{}", self.url, id);

        let res = reqwest::Client::new()
            .get(url)
            .send()
            .await?;

        if !res.status().is_success() {
            anyhow::bail!("BovaPay GET failed: {}", res.status());
        }

        let json = res.json::<P2PTransactionResponse>().await?;
        Ok(json)
    }
}
