use serde::{Serialize, Deserialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubscriptionStatus {
    PendingPayment,
    Active,
    Suspended,
    Grace,
    Expired,
    Deleted,
}

impl TryFrom<&str> for SubscriptionStatus {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "pending_payment" => Ok(SubscriptionStatus::PendingPayment),
            "active" => Ok(SubscriptionStatus::Active),
            "suspended" => Ok(SubscriptionStatus::Suspended),
            "grace" => Ok(SubscriptionStatus::Grace),
            "expired" => Ok(SubscriptionStatus::Expired),
            "deleted" => Ok(SubscriptionStatus::Deleted),
            _ => Err(format!("Invalid SubscriptionStatus: {}", value)),
        }
    }
}
impl SubscriptionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            SubscriptionStatus::PendingPayment => "pending_payment",
            SubscriptionStatus::Active => "active",
            SubscriptionStatus::Suspended => "suspended",
            SubscriptionStatus::Grace => "grace",
            SubscriptionStatus::Expired => "expired",
            SubscriptionStatus::Deleted => "deleted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentStatus {
    Pending,
    Paid,
    Failed,
    Cancelled,
}

impl TryFrom<&str> for PaymentStatus {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "pending" => Ok(PaymentStatus::Pending),
            "paid" => Ok(PaymentStatus::Paid),
            "failed" => Ok(PaymentStatus::Failed),
            "cancelled" => Ok(PaymentStatus::Cancelled),
            _ => Err(format!("Invalid PaymentStatus: {}", value)),
        }
    }
}
impl PaymentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PaymentStatus::Pending => "pending",
            PaymentStatus::Paid => "paid",
            PaymentStatus::Failed => "failed",
            PaymentStatus::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerStatus {
    Draft,
    PendingPayment,
    Active,
    Suspended,
    Deleted
}

impl TryFrom<&str> for ServerStatus {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "draft" => Ok(ServerStatus::Draft),
            "pending_payment" => Ok(ServerStatus::PendingPayment),
            "active" => Ok(ServerStatus::Active),
            "suspended" => Ok(ServerStatus::Suspended),
            "deleted" => Ok(ServerStatus::Deleted),
            _ => Err(format!("Invalid ServerStatus: {}", value)),
        }
    }
}
impl ServerStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ServerStatus::Draft => "draft",
            ServerStatus::PendingPayment => "pending_payment",
            ServerStatus::Active => "active",
            ServerStatus::Suspended => "suspended",
            ServerStatus::Deleted => "deleted",
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub discord_user_id: i64,
    pub ptero_user_id: Option<i64>,
    pub email: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}