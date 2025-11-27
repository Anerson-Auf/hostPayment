use reqwest::{Client, ClientBuilder, Method};
use crate::ptero_utils::{ServerBuildConfigration, ServerDetails, ServerStartup};
use crate::serverbuilder::GameServer;

use super::ptero_utils::{NodeList, UserInfo, ServerAction, ServerInfo, AllocationsList, UserAction};
use std::collections::BTreeMap;
use std::time::Duration;
use anyhow::Context;
use serde::Serialize;


#[derive(Clone)]
pub struct PteroClient {
    client: Client,
    base_url: String,
    auth_header: String,
}
impl PteroClient {
    pub fn new() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();

        let dev_mode = std::env::var("MODE").unwrap_or_default() == "Debug";

        let mut builder = ClientBuilder::new()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(20)
            .user_agent("MyHostingPanel/1.0");

        if dev_mode {
            builder = builder.danger_accept_invalid_certs(true);
        }

        let client = builder.build()?;

        Ok(Self {
            client,
            base_url: std::env::var("PTERODACTYL_URL")?.trim_end_matches('/').to_string(),
            auth_header: format!("Bearer {}", std::env::var("PTERODACTYL_API_KEY")?),
        })
    }

    async fn request<B>(
        &self,
        method: Method,
        path: &str,
        body: Option<B>,
    ) -> anyhow::Result<reqwest::Response>
    where
        B: Serialize,
    {
        let url = format!("{}/api/application{}", self.base_url, path);

        let mut req = self.client.request(method, &url)
            .header("Authorization", &self.auth_header)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json");

        if let Some(b) = body {
            req = req.json(&b);
        }

        let resp = req.send().await.context("Failed to send request to Pterodactyl")?;

        if resp.status().is_success() {
            Ok(resp)
        } else {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("Pterodactyl API error {}: {}", status, text.trim());
        }
    }

    pub async fn create_user(&self, data: &UserInfo) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::POST, "/users", Some(data)).await?;
        Ok(resp.json().await?)
    }

    pub async fn update_user(&self, id: u64, data: &UserInfo) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::PATCH, &format!("/users/{}", id), Some(data)).await?;
        Ok(resp.json().await?)
    }

    pub async fn delete_user(&self, id: u64) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::DELETE, &format!("/users/{}", id), None::<()>).await?;
        Ok(resp.json().await?)
    }

    pub async fn action_user(&self, user_action: UserAction) -> anyhow::Result<serde_json::Value> {
        match user_action {
            UserAction::UserCreate(data) => {
                self.create_user(&data).await
            }
            UserAction::UserUpdate(id, data) => {
                self.update_user(id, &data).await
            }
            UserAction::UserRemove(id) => { 
                self.delete_user(id).await
            }
        }
    }

    pub async fn create_server(&self, data: ServerInfo) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::POST, "/servers", Some(data)).await?;
        Ok(resp.json().await?)
    }
    
    pub async fn update_server(&self, id: u64, data: &ServerDetails) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::PATCH, &format!("/servers/{}/details", id), Some(data)).await?;
        Ok(resp.json().await?)
    }

    pub async fn update_server_build_configuration(&self, id: u64, data: &ServerBuildConfigration) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::PATCH, &format!("/servers/{}/build", id), Some(data)).await?;
        Ok(resp.json().await?)
    }

    pub async fn update_server_startup(&self, id: u64, data: &ServerStartup) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::PATCH, &format!("/servers/{}/startup", id), Some(data)).await?;
        Ok(resp.json().await?)
    }

    pub async fn suspend_server(&self, id: u64) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::POST, &format!("/servers/{}/suspend", id), None::<()>).await?;
        Ok(resp.json().await?)
    }

    pub async fn unsuspend_server(&self, id: u64) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::POST, &format!("/servers/{}/unsuspend", id), None::<()>).await?;
        Ok(resp.json().await?)
    }

    pub async fn reinstall_server(&self, id: u64) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::POST, &format!("/servers/{}/reinstall", id), None::<()>).await?;
        Ok(resp.json().await?)
    }

    pub async fn delete_server(&self, id: u64) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::DELETE, &format!("/servers/{}", id), None::<()>).await?;
        Ok(resp.json().await?)
    }

    pub async fn action_server(&self, action: ServerAction) -> anyhow::Result<serde_json::Value>
    {
        match action {
            ServerAction::CreateServer(data) => self.create_server(data).await,
            ServerAction::UpdateServer(id, data) => self.update_server(id, &data).await,
            ServerAction::UpdateServerBuildConfiguration(id, data) => self.update_server_build_configuration(id, &data).await,
            ServerAction::UpdateServerStartup(id, data) => self.update_server_startup(id, &data).await,
            ServerAction::SuspendServer(id) => self.suspend_server(id).await,
            ServerAction::UnsuspendServer(id) => self.unsuspend_server(id).await,
            ServerAction::ReinstallServer(id) => self.reinstall_server(id).await,
            ServerAction::DeleteServer(id) => self.delete_server(id).await
        }
    }

    pub async fn get_allocations(&self, id: u64) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::GET, &format!("/nodes/{}/allocations", id), None::<()>).await?;
        Ok(resp.json().await?)
    }
    pub async fn get_nodes(&self) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::GET, "/nodes", None::<()>).await?;
        Ok(resp.json().await?)
    }
    pub async fn get_servers(&self) -> anyhow::Result<serde_json::Value> {
        let resp = self.request(Method::GET, "/servers", None::<()>).await?;
        Ok(resp.json().await?)
    }
    
    pub async fn get_free_allocations(&self) -> anyhow::Result<Vec<BTreeMap<u64, u32>>> {
        let node_list_json = self.get_nodes().await?;
        let node_list: NodeList = serde_json::from_value(node_list_json)?;

        let mut result: Vec<BTreeMap<u64, u32>> = Vec::new();

        for node in node_list.data {
            let node_id = node.attributes.id;
            let allocations_json = self.get_allocations(node_id).await?;
            let allocations_list: AllocationsList = serde_json::from_value(allocations_json)?;

            let mut map = BTreeMap::new();
            for alloc in allocations_list.data {
                if !alloc.attributes.assigned {
                    map.insert(alloc.attributes.id, alloc.attributes.port);
                }
            }

            if !map.is_empty() {
                result.push(map);
            }
        }

        Ok(result)
    }
    pub async fn get_free_allocation_game(&self, game: GameServer) -> anyhow::Result<(u64, u32)> {
        let allocations = self.get_free_allocations().await?;
        let range = game.port_range();
        for node_alloc in allocations {
            for (alloc_id, port) in node_alloc {
                if range.contains(&port) {
                    return Ok((alloc_id, port))
                }
            }
        }
        anyhow::bail!("No free allocations available for {:?}", game);
    }

}