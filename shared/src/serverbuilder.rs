use crate::ptero_utils::{Environment, ServerLimits};
use super::ptero::PteroClient;
use serde_json::{json};
use super::ptero_utils::{ServerInfo, ServerFeatureLimits, ServerAllocations};

pub const GARRY_MOD_STARTUP: &str = r#"
    ./srcds_run -game garrysmod -console \
    -port {{SERVER_PORT}} \
    +ip 0.0.0.0 \
    +host_workshop_collection {{WORKSHOP_ID}} \
    +map {{SRCDS_MAP}} \
    +gamemode {{GAMEMODE}} \
    -strictportbind -norestart \
    +sv_setsteamaccount {{STEAM_ACC}} \
    +maxplayers {{MAX_PLAYERS}} \
    -tickrate {{TICKRATE}} \
    $( [ "$LUA_REFRESH" == "1" ] || printf %s '-disableluarefresh' )
"#;

pub const MINECRAFT_STARTUP: &str = r#"
java -Xms128M -XX:MaxRAMPercentage=95.0 -Dterminal.jline=false -Dterminal.ansi=true $( [[  ! -f unix_args.txt ]] && printf %s "-jar {{SERVER_JARFILE}}" || printf %s "@unix_args.txt" )
"#;

pub struct GameTemplates {
    pub egg: u64,
    pub docker_image: String,
    pub startup: String,
    pub environment: Environment,
}

#[repr(u8)]
#[derive(Debug, Clone)]
pub enum MinecraftVersion {
    Paper = 1,
    Sponge = 2,
    Bungeecord = 3,
    Forge = 4,
    Vanilla = 5,
}

impl GameTemplates {
    pub fn garrysmod() -> Self {
        Self {
            docker_image: "ghcr.io/pterodactyl/games:source".to_string(), 
            egg: 9,
            startup: GARRY_MOD_STARTUP.to_string(),
            environment: Environment::from([
                ("WORKSHOP_ID".to_string(),    json!("0")),
                ("GAMEMODE".to_string(),       json!("sandbox")),
                ("SRCDS_MAP".to_string(),      json!("gm_flatgrass")),
                ("MAX_PLAYERS".to_string(),    json!("20")),
                ("TICKRATE".to_string(),       json!("66")),
                ("LUA_REFRESH".to_string(),    json!("0")),
                ("STEAM_ACC".to_string(),      json!("75AAF23D0A474F7E6AEF5A44D28C1500")),
                ("SRCDS_APPID".to_string(),    json!("4020")),
            ]),
        }
    }
    pub fn minecraft(version: MinecraftVersion) -> Self {
        let dockerimage = match version {
            MinecraftVersion::Paper => "ghcr.io/pterodactyl/yolks:java_21".to_string(),
            MinecraftVersion::Bungeecord => "ghcr.io/pterodactyl/yolks:java_21".to_string(),
            MinecraftVersion::Forge => "ghcr.io/pterodactyl/yolks:java_21".to_string(),
            MinecraftVersion::Sponge => "ghcr.io/pterodactyl/yolks:java_21".to_string(),
            MinecraftVersion::Vanilla => "ghcr.io/pterodactyl/yolks:java_21".to_string(),
        };
        Self {
            docker_image: dockerimage, 
            egg: u64::from(version as u8),
            startup: MINECRAFT_STARTUP.to_string(),
            environment: Environment::from([
                ("SERVER_JARFILE".to_string(), json!("server.jar")),
                ("MC_VERSION".to_string(), json!("latest")),
                ("BUILD_TYPE".to_string(), json!("recommended")),
            ]),
        }
    }
}

pub struct ServerRequestBuilder {
    pub template: GameTemplates,
    pub limits: ServerLimits,
    pub features: ServerFeatureLimits,
    pub allocation: ServerAllocations,
}

impl ServerRequestBuilder {
    pub fn from_template(template: GameTemplates) -> Self {
        Self {
            template,
            limits: ServerLimits {
                memory: 1200,
                swap: 0,
                disk: 1200,
                io: 10,
                cpu: 100,
                threads: None,
                oom_disabled: None,
            },
            features: ServerFeatureLimits {
                databases: 1,
                allocations: 1,
                backups: 100,
            },
            allocation: ServerAllocations {
                default: 3,
                additional: None,
            },
        }
    }
    pub fn into_info(self, name: impl Into<String>, user_id: u64) -> ServerInfo {
        ServerInfo {
            name: name.into(),
            user: user_id,
            egg: self.template.egg,
            docker_image: self.template.docker_image,
            startup: self.template.startup,
            environment: self.template.environment,
            limits: self.limits,
            feature_limits: self.features,
            allocation: self.allocation,
        }
    }
    pub fn with_env(mut self, env: Environment) -> Self {
        self.template.environment = env;
        self
    }
    pub fn with_limits(mut self, limits: ServerLimits) -> Self {
        self.limits = limits;
        self
    }
    pub fn with_allocation(mut self, allocation: ServerAllocations) -> Self {
        self.allocation = allocation;
        self
    }
    pub fn with_feature_limits(mut self, features: ServerFeatureLimits) -> Self {
        self.features = features;
        self
    }
}

#[derive(Debug, Clone)]
pub enum GameServer {
    GarrysMod,
    Minecraft(MinecraftVersion)
}
impl GameServer {
    pub fn port_range(&self) -> std::ops::Range<u32> {
        match self {
            GameServer::GarrysMod => 27000..28000,
            GameServer::Minecraft(_version) => 25500..26000,
        }
    }
}
impl PteroClient {
    pub async fn create_game_server(&self, game: GameServer, id: u64, name: impl Into<String>) -> anyhow::Result<serde_json::Value> {
        let free_alloc = self.get_free_allocation_game(game.clone()).await?;
        let templ = match game {
            GameServer::GarrysMod => GameTemplates::garrysmod(),
            GameServer::Minecraft(version) => GameTemplates::minecraft(version),
        };
        let request = ServerRequestBuilder::from_template(templ).with_allocation(ServerAllocations { 
            default: free_alloc.0, 
            additional: None, 
        });
        let info = request.into_info(name, id);
        let resp = self.create_server(info).await?;
        Ok(resp)
    }
}