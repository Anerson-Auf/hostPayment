use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use std::sync::Arc;

#[derive(Clone)]
pub struct Redis {
    pub conn: Arc<ConnectionManager>,
}

impl Redis {
    pub async fn new(redis_url: &str) -> anyhow::Result<Self> {
        let client = redis::Client::open(redis_url)?;
        let conn = ConnectionManager::new(client).await?;
        Ok(Self { conn: Arc::new(conn) })
    }

    pub async fn set_json<T: serde::Serialize>(&self, key: &str, value: &T, ttl_seconds: usize) -> anyhow::Result<()> {
        let mut conn = self.conn.as_ref().clone();
        let json = serde_json::to_string(value)?;
        conn.set_ex(key, json, ttl_seconds as u64).await?;
        Ok(())
    }

    pub async fn get_json<T: serde::de::DeserializeOwned>(&self, key: &str) -> anyhow::Result<Option<T>> {
        let mut conn = self.conn.as_ref().clone();
        let raw: Option<String> = conn.get(key).await?;
        if let Some(raw) = raw {
            let value = serde_json::from_str(&raw)?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }

    pub async fn del(&self, key: &str) -> anyhow::Result<()> {
        let mut conn = self.conn.as_ref().clone();
        conn.del(key).await?;
        Ok(())
    }
}
