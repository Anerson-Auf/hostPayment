use shared::{ptero::PteroClient, serverbuilder::GameServer, serverbuilder::MinecraftVersion};
use shared::ptero_utils::{UserAction, UserInfo};
use serde_json::json;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let bot = shared::discord_utils::DiscordBot::new().await?;
    bot.run_bot().await?;
    Ok(())
}
