use sqlx::PgPool;
use uuid::Uuid;
use std::env;
use super::types::User;

pub async fn init() -> anyhow::Result<PgPool> {
    dotenvy::dotenv().ok();
    let database_url = env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env");

    let pool = PgPool::connect(&database_url).await?;
    Ok(pool)
}


pub async fn find_or_create_user(pool: &PgPool, discord_user_id: i64, email: String) -> anyhow::Result<User> {
    let user = sqlx::query_as::<_, User>(
        r#"
        INSERT INTO users (discord_user_id, email) 
        VALUES ($1, $2)
        ON CONFLICT (discord_user_id) 
        DO UPDATE SET email = EXCLUDED.email
        RETURNING id, discord_user_id, ptero_user_id, email, created_at
        "#,
    )
    .bind(discord_user_id)
    .bind(email)
    .fetch_one(pool)
    .await?;
    Ok(user)
}
pub async fn create_server_record(pool: &PgPool, user_id: Uuid, game: String, plan_id: String, name: String, status: &str) -> anyhow::Result<Uuid> {
    let server_id = sqlx::query_scalar!(
        r#"
        INSERT INTO servers (owner_user_id, game, plan_id, name, status) 
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
        user_id,
        game,
        plan_id,
        name,
        status
    )
    .fetch_one(pool)
    .await?;
    Ok(server_id)
}

pub async fn update_server_ptero_id(
    pool: &PgPool,
    server_id: Uuid, 
    ptero_server_id: i64
) -> anyhow::Result<()> {
    sqlx::query!(
        r#"
        UPDATE servers SET ptero_server_id = $1 WHERE id = $2
        "#,
        ptero_server_id,
        server_id
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_user_by_id(pool: &PgPool, user_id: Uuid) -> anyhow::Result<User> {
    let user = sqlx::query_as::<_, User>(
        r#"
        SELECT id, discord_user_id, ptero_user_id, email, created_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(user)
}

pub async fn update_user_ptero_id(
    pool: &PgPool,
    user_id: Uuid,
    ptero_user_id: i64,
) -> anyhow::Result<()> {
    sqlx::query!(
        r#"
        UPDATE users SET ptero_user_id = $1 WHERE id = $2
        "#,
        ptero_user_id,
        user_id
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_server_status(
    pool: &PgPool,
    server_id: Uuid,
    status: &str,
) -> anyhow::Result<()> {
    sqlx::query!(
        r#"
        UPDATE servers SET status = $1 WHERE id = $2
        "#,
        status,
        server_id
    )
    .execute(pool)
    .await?;
    Ok(())
}