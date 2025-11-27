use axum::Router;
use axum::routing::{get, post};
use sqlx::PgPool;
use std::net::SocketAddr;
use shared::api::{AppState, health_check, bova_pay_webhook};
use redis::Client;
use dotenvy::dotenv;
use tower_http::trace::TraceLayer;
use tower_http::timeout::TimeoutLayer;
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();
    tracing_subscriber::fmt::init();

    let redis_url = std::env::var("REDIS_URL").unwrap_or("redis://127.0.0.1/".to_string());
    let api_key = std::env::var("BOVAPAY_API_KEY")?;
    let database_url = std::env::var("DATABASE_URL")?;
    let pool = PgPool::connect(&database_url).await?;

    let client = Client::open(redis_url)?;
    let con = client.get_multiplexed_async_connection().await?;
    let state = AppState {
        redis_con: con,
        api_key,
        pool: pool
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/bovapay/webhook", post(bova_pay_webhook))
        .with_state(state.clone())
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::new(Duration::from_secs(10)));

    let addr = SocketAddr::from(([0, 0, 0, 0], 8000));
    println!("API running at {}", addr);

    axum_server::bind(addr)
        .serve(app.into_make_service())
        .await?;

    Ok(())
}
