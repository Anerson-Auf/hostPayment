use serde::{Serialize, Deserialize};
use std::collections::BTreeMap;
use serde_json::Value;

pub enum ApplicationURL {
    ListUsers,
    UserDetails(u64),
    CreateUser,
    UpdateUser(u64),
    DeleteUser(u64),

    ListServers,
    ServerDetails(u64),
    CreateServer,
    UpdateServer(u64),
    UpdateServerBuildConfiguration(u64),
    UpdateServerStartup(u64),
    SuspendServer(u64),
    UnsuspendServer(u64),
    ReinstallServer(u64),
    DeleteServer(u64),

}

impl ApplicationURL {
    pub fn as_str(&self) -> String {
        match self {
            ApplicationURL::ListUsers => "/api/application/users".to_string(),
            ApplicationURL::UserDetails(id) => format!("/api/application/users/{}", id),
            ApplicationURL::CreateUser => "/api/application/users".to_string(),
            ApplicationURL::UpdateUser(id) => format!("/api/application/users/{}", id),
            ApplicationURL::DeleteUser(id) => format!("/api/application/users/{}", id),

            ApplicationURL::ListServers => "/api/application/servers".to_string(),
            ApplicationURL::ServerDetails(id) => format!("/api/application/servers/{}", id),
            ApplicationURL::CreateServer => "/api/application/servers".to_string(),
            ApplicationURL::UpdateServer(id) => format!("/api/application/servers/{}/details", id),
            ApplicationURL::UpdateServerBuildConfiguration(id) => format!("/api/application/servers/{}/build", id),
            ApplicationURL::UpdateServerStartup(id) => format!("/api/application/servers/{}/startup", id),
            ApplicationURL::SuspendServer(id) => format!("/api/application/servers/{}/suspend", id),
            ApplicationURL::UnsuspendServer(id) => format!("/api/application/servers/{}/unsuspend", id),
            ApplicationURL::ReinstallServer(id) => format!("/api/application/servers/{}/reinstall", id),
            ApplicationURL::DeleteServer(id) => format!("/api/application/servers/{}", id)

        }
    }
}

#[derive(Serialize)]
pub struct UserInfo {
    pub email: String,
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_admin: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
}

pub enum UserAction {
    UserCreate(UserInfo),
    UserUpdate(u64, UserInfo),
    UserRemove(u64)
}


/// Example:
/// ```rust
/// let mut env = BTreeMap::new();
/// env.insert("MIECRAFT_VERSION".to_string(), "latest")
/// ```
pub type Environment = BTreeMap<String, Value>;

#[derive(Serialize)]
pub struct ServerDetails {
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Server name
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Owner user ID
    pub user: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// External ID
    pub external_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Server description
    pub description: Option<String>,
}

#[derive(Serialize)]
pub struct ServerLimits {
    /// Memory limit in MB
    pub memory: u64,
    /// Swap limit in MB (0 to disable)
    pub swap: u64,
    /// Disk space limit in MB
    pub disk: u64,
    /// Block IO weight (10-1000)
    pub io: u64,
    /// CPU limit percentage
    pub cpu: u64,
    /// CPU thread pinning
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threads: Option<String>,
    /// Disable OOM killer
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oom_disabled: Option<bool>,
}

#[derive(Serialize)]
pub struct ServerFeatureLimits {
    /// Maximum databases allowed
    pub databases: u64,
    /// Maximum allocations allowed
    pub allocations: u64,
    /// Maximum backups allowed
    pub backups: u64,
}

#[derive(Serialize)]
pub struct ServerAllocations {
    ///	Primary allocation ID
    pub default: u64, 
    /// Additional allocation IDs
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional: Option<Vec<u64>>
}

#[derive(Serialize)]
pub struct ServerStartup {
    /// Server startup command
    pub startup: String,
    /// Environment variables, [`Environment`] for details and exmaples.
    pub environment: Environment,
    /// Egg ID
    pub egg: u64,
    /// Docker image override
    pub image: String,
    /// Skip install scripts
    pub skip_scripts: bool
}

#[derive(Serialize)]
pub struct ServerBuildConfigration {
    /// Primary allocation ID
    pub allocation: u64,
    /// Memory limit in MB
    pub memory: u64,
    /// Swap limit in MB
    pub swap: u64,
    /// Disk space limit in MB
    pub disk: u64,
    /// Block IO weight (10-1000)
    pub io: u64,
    /// CPU limit percentage
    pub cpu: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// CPU thread pinning
    pub threads: Option<String>,
    /// Feature limits object
    pub feature_limits: ServerFeatureLimits,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Additional allocation IDs to add
    pub add_allocations: Option<Vec<u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Allocation IDs to remove
    pub remove_allocations: Option<Vec<u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Disable OOM killer
    pub oom_disabled: Option<bool>
}

#[derive(Serialize)]
pub struct ServerInfo {
    /// Server name
    pub name: String,
    /// User ID who owns the server
    pub user: u64,
    /// Egg ID to use for the server
    pub egg: u64,
    /// Override default Docker image
    pub docker_image: String,
    /// Override default startup command
    pub startup: String,
    /// Environment variables, [`Environment`] for details and examples.
    pub environment: Environment,
    /// Resource limits
    pub limits: ServerLimits,
    /// Feature limits
    pub feature_limits: ServerFeatureLimits,
    /// Primary allocation configuration
    pub allocation: ServerAllocations,
}
pub enum ServerAction {
    CreateServer(ServerInfo),
    UpdateServer(u64, ServerDetails),
    UpdateServerBuildConfiguration(u64, ServerBuildConfigration),
    UpdateServerStartup(u64, ServerStartup),
    SuspendServer(u64),
    UnsuspendServer(u64),
    ReinstallServer(u64),
    DeleteServer(u64),
}

#[derive(Deserialize)]
pub struct AllocationAttributes {
    pub id: u64,
    pub ip: String,
    pub ip_alias: Option<String>,
    pub port: u32,
    pub notes: Option<String>,
    pub assigned: bool,
}

#[derive(Deserialize)]
pub struct Allocation {
    pub object: String,
    pub attributes: AllocationAttributes,
}

#[derive(Deserialize)]
pub struct AllocationsList {
    pub object: String,
    pub data: Vec<Allocation>,
}

#[derive(Deserialize)]
pub struct LocationAttributes {
    pub id: u64,
    pub short: Option<String>,
    pub long: Option<String>,
}

#[derive(Deserialize)]
pub struct Location {
    pub object: String,
    pub attributes: LocationAttributes,
}

// Теперь NodeRelationships хранит только location
#[derive(Deserialize)]
pub struct NodeRelationships {
    pub location: Location,
}

#[derive(Deserialize)]
pub struct NodeAttributes {
    pub id: u64,
    pub uuid: Option<String>,
    pub public: bool,
    pub name: String,
    pub description: Option<String>,
    pub location_id: u64,
    pub fqdn: String,
    pub scheme: Option<String>,
    pub behind_proxy: Option<bool>,
    pub maintenance_mode: Option<bool>,
    pub memory: u32,
    pub memory_overallocate: i32,
    pub disk: u32,
    pub disk_overallocate: i32,
    pub upload_size: u32,
    pub daemon_listen: u16,
    pub daemon_sftp: u16,
    pub daemon_base: String,
    pub created_at: String,
    pub updated_at: String,
    pub allocated_resources: AllocatedResources,
}

#[derive(Deserialize)]
pub struct AllocatedResources {
    pub memory: u64,
    pub disk: u64,
}

#[derive(Deserialize)]
pub struct Node {
    pub object: String,
    pub attributes: NodeAttributes,
    #[serde(default)]
    pub relationships: Option<NodeRelationships>,
}

#[derive(Deserialize)]
pub struct NodeList {
    pub object: String,
    pub data: Vec<Node>,
    pub meta: Meta,
}

#[derive(Deserialize)]
pub struct Meta {
    pub pagination: Pagination,
}

#[derive(Deserialize)]
pub struct Pagination {
    pub total: u64,
    pub count: u64,
    pub per_page: u64,
    pub current_page: u64,
    pub total_pages: u64,
    pub links: BTreeMap<String, Value>,
}