use sqlx::PgPool;
use serde::{Serialize, Deserialize};
use uuid::Uuid;
use sqlx::FromRow;

use shared::api::CreateServerEvent;


#[derive(Debug, Serialize, Deserialize, FromRow, Clone)]
pub struct OutboxEvent {
    pub id: Uuid,
    pub event_type: String,
    pub payload_json: serde_json::Value,
    pub status: String,
    pub available_at: chrono::DateTime<chrono::Utc>,
    pub retry_count: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub async fn get_outbox_events_by_status(pool: &PgPool, status: &str) -> anyhow::Result<Vec<OutboxEvent>> {
    let events = sqlx::query_as::<_, OutboxEvent>(
        r#"
        SELECT id, event_type, payload_json, status, available_at, retry_count, created_at
        FROM outbox 
        WHERE status = $1 AND available_at <= NOW()
        ORDER BY created_at ASC
        LIMIT 10
        "#,
    )
    .bind(status)
    .fetch_all(pool)
    .await?;
    Ok(events)
}

pub async fn mark_event_processing(pool: &PgPool, event_id: Uuid) -> anyhow::Result<()> {
    sqlx::query!(
        r#"
        UPDATE outbox SET status = 'processing' WHERE id = $1
        "#,
        event_id
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_event_completed(pool: &PgPool, event_id: Uuid) -> anyhow::Result<()> {
    sqlx::query!(
        r#"
        UPDATE outbox SET status = 'completed' WHERE id = $1
        "#,
        event_id
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_event_failed(pool: &PgPool, event_id: Uuid, retry_count: i32) -> anyhow::Result<()> {
    let new_status = if retry_count >= 3 { "failed" } else { "pending" };
    sqlx::query!(
        r#"
        UPDATE outbox 
        SET status = $1, retry_count = $2, available_at = NOW() + INTERVAL '5 minutes'
        WHERE id = $3
        "#,
        new_status,
        retry_count + 1,
        event_id
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn process_outbox_event(pool: &PgPool, event: OutboxEvent) -> anyhow::Result<()> {
    match event.event_type.as_str() {
        "server.create" => {
            let payload: CreateServerEvent = serde_json::from_value(event.payload_json)?;

            let user = shared::db::get_user_by_id(pool, payload.user_id).await?;

            let ptero = shared::ptero::PteroClient::new()?;

            let ptero_user_id = if let Some(id) = user.ptero_user_id {
                id
            } else {

                let email = payload.server_state.email.as_ref()
                    .ok_or_else(|| anyhow::anyhow!("Email is required"))?;
                
                let ptero_user = shared::ptero_utils::UserInfo {
                    email: email.clone(),
                    username: format!("user_{}", payload.discord_user_id),
                    first_name: "User".to_string(),
                    last_name: payload.discord_user_id.to_string(),
                    password: None,
                    language: Some("en".to_string()),
                    root_admin: Some(false),
                    external_id: Some(payload.discord_user_id.to_string()),
                };
                
                let response = ptero.create_user(&ptero_user).await?;
                let id = response["attributes"]["id"]
                    .as_u64()
                    .ok_or_else(|| anyhow::anyhow!("Failed to get ptero user id"))?;
                
                // Обновить ptero_user_id в БД
                shared::db::update_user_ptero_id(pool, user.id, id as i64).await?;
                
                id as i64
            };

            let game = match payload.server_state.game.as_deref() {
                Some("gmod") => shared::serverbuilder::GameServer::GarrysMod,
                Some("minecraft_java") => shared::serverbuilder::GameServer::Minecraft(
                    shared::serverbuilder::MinecraftVersion::Paper
                ),
                Some("minecraft_bedrock") => shared::serverbuilder::GameServer::Minecraft(
                    shared::serverbuilder::MinecraftVersion::Vanilla
                ),
                _ => anyhow::bail!("Unknown game type"),
            };

            let server_name = payload.server_state.server_name
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Server name is required"))?;
            
            let response = ptero.create_game_server(
                game,
                ptero_user_id as u64,
                server_name.clone(),
            ).await?;
            
            let ptero_server_id = response["attributes"]["id"]
                .as_u64()
                .ok_or_else(|| anyhow::anyhow!("Failed to get ptero server id"))?;

            shared::db::update_server_ptero_id(pool, payload.server_id, ptero_server_id as i64).await?;

            shared::db::update_server_status(pool, payload.server_id, "active").await?;

            shared::billings::Subscription::update_status(
                pool,
                payload.subscription_id,
                shared::types::SubscriptionStatus::Active,
                None,
                None,
                None,
            ).await?;
        }
        _ => {
            eprintln!("Unknown event type: {}", event.event_type);
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let database_url = std::env::var("DATABASE_URL")?;
    let pool = sqlx::PgPool::connect(&database_url).await?;

    loop {
        match get_outbox_events_by_status(&pool, "pending").await {
            Ok(events) => {
                for event in events {
                    mark_event_processing(&pool, event.id).await?;
                    
                    match process_outbox_event(&pool, event.clone()).await {
                        Ok(_) => {
                            mark_event_completed(&pool, event.id).await?;
                        }
                        Err(e) => {
                            eprintln!("Failed to process event {}: {:?}", event.id, e);
                            mark_event_failed(&pool, event.id, event.retry_count).await?;
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("Failed to get events: {:?}", e);
            }
        }
        
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
}