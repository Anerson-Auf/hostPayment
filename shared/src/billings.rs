use uuid::Uuid;
use sqlx::{PgPool, types::BigDecimal};
use chrono::{DateTime, Months, Utc};
use super::types::{PaymentStatus, SubscriptionStatus};
use std::str::FromStr;

pub struct Subscription {
    pub id: Uuid,
    pub server_id: Uuid,
    pub user_id: Uuid,
    pub expires_at: DateTime<Utc>,
    pub status: SubscriptionStatus,
    pub grace_end_at: Option<DateTime<Utc>>,
    pub delete_at: Option<DateTime<Utc>>,
    pub auto_renew: bool,
}

impl Subscription {
    pub async fn new(
        pool: &PgPool,
        user_id: Uuid,
        server_id: Uuid,
        period_months: u32,
        start_at: DateTime<Utc>,
        status: SubscriptionStatus,
        auto_renew: bool,
    ) -> anyhow::Result<Self> {
        let expires_at = start_at
            .checked_add_months(Months::new(period_months))
            .ok_or_else(|| anyhow::anyhow!("failed to calculate expires_at"))?;

        let row = sqlx::query!(
            r#"
            INSERT INTO subscriptions (
                server_id,
                user_id,
                expires_at,
                status,
                grace_end_at,
                delete_at,
                auto_renew
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#,
            server_id,
            user_id,
            expires_at,
            status.as_str(),
            Option::<DateTime<Utc>>::None,
            Option::<DateTime<Utc>>::None,
            auto_renew,
        )
        .fetch_one(pool)
        .await?;

        Ok(Self {
            id: row.id,
            server_id,
            user_id,
            expires_at,
            status,
            grace_end_at: None,
            delete_at: None,
            auto_renew,
        })
    }

    pub async fn update_status(
        pool: &PgPool,
        subscription_id: Uuid,
        new_status: SubscriptionStatus,
        new_expires_at: Option<DateTime<Utc>>,
        new_grace_end_at: Option<DateTime<Utc>>,
        new_delete_at: Option<DateTime<Utc>>,
    ) -> anyhow::Result<()> {
        let result = sqlx::query!(
            r#"
            UPDATE subscriptions
            SET status = $2,
                expires_at = COALESCE($3, expires_at),
                grace_end_at = COALESCE($4, grace_end_at),
                delete_at = COALESCE($5, delete_at)
            WHERE id = $1
            "#,
            subscription_id,
            new_status.as_str(),
            new_expires_at,
            new_grace_end_at,
            new_delete_at,
        )
        .execute(pool)
        .await?;

        if result.rows_affected() == 0 {
            anyhow::bail!("subscription not found");
        }

        Ok(())
    }
}

pub struct Payment {
    pub id: Uuid,
    pub external_id: String,
    pub provider: String,
    pub status: PaymentStatus,
    pub amount: f64,
    pub user_id: Uuid,
    pub server_id: Uuid,
    pub subscription_id: Uuid,
    pub currency: String,
    pub raw_payload_json: serde_json::Value,
}

impl Payment {
    pub async fn new(
        pool: &PgPool,
        user_id: Uuid,
        server_id: Uuid,
        subscription_id: Uuid,
        provider: impl Into<String>,
        external_id: impl Into<String>,
        amount: f64,
        currency: impl Into<String>,
        raw_payload_json: serde_json::Value,
    ) -> anyhow::Result<Self> {
        let provider = provider.into();
        let external_id = external_id.into();
        let currency = currency.into();

        let row = sqlx::query!(
            r#"
            INSERT INTO payments (
                external_id,
                provider,
                status,
                amount,
                user_id,
                server_id,
                subscription_id,
                currency,
                raw_payload_json
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id
            "#,
            external_id,
            provider,
            PaymentStatus::Pending.as_str(),
            BigDecimal::from_str(&amount.to_string())?,
            user_id,
            server_id,
            subscription_id,
            currency,
            raw_payload_json,
        )
        .fetch_one(pool)
        .await?;

        Ok(Self {
            id: row.id,
            external_id,
            provider,
            status: PaymentStatus::Pending,
            amount,
            user_id,
            server_id,
            subscription_id,
            currency,
            raw_payload_json,
        })
    }

    pub async fn update_status(
        pool: &PgPool,
        external_id: &str,
        new_status: PaymentStatus,
        raw_payload_json: Option<serde_json::Value>,
    ) -> anyhow::Result<()> {
        let result = sqlx::query!(
            r#"
            UPDATE payments
            SET status = $2,
                raw_payload_json = COALESCE($3, raw_payload_json)
            WHERE external_id = $1
            "#,
            external_id,
            new_status.as_str(),
            raw_payload_json,
        )
        .execute(pool)
        .await?;

        if result.rows_affected() == 0 {
            anyhow::bail!("payment not found");
        }

        Ok(())
    }
}