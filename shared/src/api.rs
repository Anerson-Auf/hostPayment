use chrono::Utc;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use redis::aio::MultiplexedConnection;
use redis::AsyncCommands;
use sqlx::PgPool;
use uuid::Uuid;

use crate::billings::{Payment, Subscription};
use crate::discord_utils::ServerCreationState;
use crate::db::{create_server_record, find_or_create_user};
use crate::types::{SubscriptionStatus, PaymentStatus};

#[derive(Clone)]
pub struct AppState {
    pub redis_con: MultiplexedConnection,
    pub api_key: String,
    pub pool: PgPool
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Order {
    pub user_id: u64,
    pub status: String,
    pub server_id: Option<u64>,
}

#[derive(Deserialize, Serialize)]
pub struct BovaPayWebhook {
    pub order_id: String,
    pub status: String,
    pub amount: u64,
    pub signature: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BovaPayCallback {
    pub id: String,
    pub merchant_id: String,
    pub status: String,
    pub message: Option<String>,
    pub currency: String,
    pub payment_method: String,
    pub rate: f64,
    pub amount: f64,
    pub fiat_amount: f64,
    pub old_fiat_amount: f64,
    pub service_commission: f64,
    pub total_amount: f64,
    pub payeer_card_number: Option<String>,
    pub recipient_card_number: String,
    pub recipient_card_number_type: String,
}

pub fn verify_signature(payload: &BovaPayWebhook, api_key: &str) -> bool {
    use sha1::{Digest, Sha1};
    let json = serde_json::to_string(payload).unwrap();
    let mut hasher = Sha1::new();
    hasher.update(format!("{}{}", api_key, json).as_bytes());
    let result = format!("{:x}", hasher.finalize());
    fn ct_eq(a: &str, b: &str) -> bool {
        if a.len() != b.len() { return false; }
        let mut diff: u8 = 0;
        for (x, y) in a.as_bytes().iter().zip(b.as_bytes().iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }
    ct_eq(&result, &payload.signature)
}

pub fn verify_signature_from_header(body: &str, api_key: &str, headers: &HeaderMap) -> bool {
    use sha1::{Digest, Sha1};
    let sig = match headers.get("Signature") {
        Some(v) => v.to_str().unwrap_or(""),
        None => return false,
    };
    let mut hasher = Sha1::new();
    hasher.update(format!("{}{}", api_key, body).as_bytes());
    let result = format!("{:x}", hasher.finalize());
    fn ct_eq(a: &str, b: &str) -> bool {
        if a.len() != b.len() { return false; }
        let mut diff: u8 = 0;
        for (x, y) in a.as_bytes().iter().zip(b.as_bytes().iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }
    ct_eq(&result, sig)
}

pub async fn bova_pay_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<BovaPayCallback>,
) -> anyhow::Result<String, StatusCode> {
    let body_json = serde_json::to_string(&payload).unwrap();

    if !verify_signature_from_header(&body_json, &state.api_key, &headers) {
        return Err(StatusCode::FORBIDDEN);
    }

    let mut con = state.redis_con.clone(); 
    let _: () = con
        .set(&payload.id, &body_json)
        .await
        .map_err(|e| {
            eprintln!("Redis set error: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    let redis_key = format!("payment:{}", payload.merchant_id.clone());
    let state_json: Option<String> = con
        .get(&redis_key)
        .await
        .map_err(|e| {
            eprintln!("Redis get error: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    let server_state: ServerCreationState = match state_json {
        Some(json) => serde_json::from_str(&json)
            .map_err(|e| {
                eprintln!("Failed to parse ServerCreationState: {:?}", e);
                StatusCode::INTERNAL_SERVER_ERROR
            })?,
        None => {
            eprintln!("ServerCreationState not found for merchant_id: {}", payload.merchant_id.clone());
            return Err(StatusCode::BAD_REQUEST);
        }
    };

    let _: () = con.del(&redis_key).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let discord_user_id: i64 = payload.merchant_id.clone()
        .strip_prefix("order-")
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| {
            eprintln!("Invalid merchant_id format: {}", payload.merchant_id.clone());
            StatusCode::BAD_REQUEST
        })?;

    let user = find_or_create_user(&state.pool, discord_user_id, server_state.email.clone().unwrap_or_default()).await.map_err(|e| {
        eprintln!("Failed to find or create user: {:?}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let server_id = create_server_record(
        &state.pool, 
        user.id, 
        server_state.game.clone().unwrap_or_default(), 
        "1".to_string(), 
        server_state.server_name.clone().unwrap_or_default(), 
        "pending_payment"
    ).await.map_err(|e| {
        eprintln!("Failed to create server: {:?}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let subscription = Subscription::new(&state.pool, user.id, server_id, 1, Utc::now(), SubscriptionStatus::PendingPayment, false).await.map_err(|e| {
        eprintln!("Failed to create subscription: {:?}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let payment = Payment::new(&state.pool, user.id, server_id, subscription.id, "bovapay", payload.id.clone(), payload.amount.clone(), "rub", serde_json::to_value(&payload).unwrap()).await.map_err(|e| {
        eprintln!("Failed to create payment: {:?}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let payment_status = match payload.status.as_str() {
        "paid" => PaymentStatus::Paid,
        "failed" => PaymentStatus::Failed,
        "cancelled" => PaymentStatus::Cancelled,
        _ => PaymentStatus::Pending,
    };
    Payment::update_status(
        &state.pool,
        &payload.id,
        payment_status,
        Some(serde_json::to_value(&payload).map_err(|e| {
            eprintln!("Failed to serialize payload: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?),
    ).await.map_err(|e| {
        eprintln!("Failed to update payment status: {:?}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    if payload.status == "paid" {
        let create_server_event = CreateServerEvent {
            user_id: user.id,
            server_id,
            subscription_id: subscription.id,
            payment_id: payment.id,
            payment_status: payment_status,
            server_state,
            discord_user_id,
        };
        
        save_to_outbox(
            &state.pool,
            "server.create",
            serde_json::to_value(&create_server_event).map_err(|e| {
                eprintln!("Failed to serialize event: {:?}", e);
                StatusCode::INTERNAL_SERVER_ERROR
            })?,
        ).await.map_err(|e| {
            eprintln!("Failed to save event to outbox: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    }
    Ok("ok".to_string())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateServerEvent {
    pub user_id: Uuid,
    pub server_id: Uuid,
    pub subscription_id: Uuid,
    pub payment_id: Uuid,
    pub payment_status: PaymentStatus,
    pub server_state: ServerCreationState,
    pub discord_user_id: i64,
}

pub async fn save_to_outbox(pool: &PgPool, event_type: &str, payload: serde_json::Value) -> anyhow::Result<Uuid> {
    let event_id = sqlx::query_scalar!(
        r#"
        INSERT INTO outbox (event_type, payload_json, status, available_at)
        VALUES ($1, $2, 'pending', NOW())
        RETURNING id
        "#,
        event_type,
        payload
    )
    .fetch_one(pool)
    .await?;
    
    Ok(event_id)
}

pub async fn health_check() -> &'static str {
    "ok"
}
