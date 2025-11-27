use serenity::{
    async_trait, builder::*, model::{prelude::*, application::*}, prelude::*
};
use dashmap::DashMap;
use std::sync::Arc;
use serde::{Serialize, Deserialize};

use super::redis::Redis;
use super::payments::{BovaPayClient, CreateP2PRequest};
use crate::billings::{Subscription,Payment};
use crate::db::{create_server_record, find_or_create_user};
use crate::types::{SubscriptionStatus, PaymentStatus};
use crate::api::{CreateServerEvent, save_to_outbox};

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct ServerCreationState {
    pub game: Option<String>,
    pub ram: Option<String>,
    pub disk: Option<String>,
    pub threads: Option<String>,
    pub server_name: Option<String>,
    pub email: Option<String>,
}

impl ServerCreationState {
    pub async fn save_to_redis(&self, redis: &Redis, user_id: u64, ttl_seconds: usize) -> anyhow::Result<()> {
        let key = format!("server_create:{}", user_id);
        redis.set_json(&key, self, ttl_seconds).await
    }

    pub async fn load_from_redis(redis: &Redis, user_id: u64) -> anyhow::Result<Option<Self>> {
        let key = format!("server_create:{}", user_id);
        redis.get_json(&key).await
    }

    pub async fn delete_from_redis(redis: &Redis, user_id: u64) -> anyhow::Result<()> {
        let key = format!("server_create:{}", user_id);
        redis.del(&key).await
    }
}

type CreationCache = Arc<DashMap<UserId, ServerCreationState>>;

fn game_select_menu() -> CreateSelectMenu {
    CreateSelectMenu::new(
        "create_server:game",
        CreateSelectMenuKind::String {
            options: vec![
                CreateSelectMenuOption::new("Garry's Mod", "gmod")
                    .description("Sandbox, TTT, DarkRP и др."),
                CreateSelectMenuOption::new("Minecraft Java", "minecraft_java")
                    .description("Paper, Purpur, Fabric, Forge"),
                CreateSelectMenuOption::new("Minecraft Bedrock", "minecraft_bedrock"),
            ],
        },
    )
    .placeholder("Выберите тип сервера")
}

fn ram_select_menu() -> CreateSelectMenu {
    CreateSelectMenu::new(
        "create_server:ram",
        CreateSelectMenuKind::String {
            options: vec![
                CreateSelectMenuOption::new("2GB RAM", "2gb_ram").description("Подходит для маленьких серверов"),
                CreateSelectMenuOption::new("4GB RAM", "4gb_ram"),
                CreateSelectMenuOption::new("8GB RAM", "8gb_ram"),
                CreateSelectMenuOption::new("16GB RAM", "16gb_ram"),
                CreateSelectMenuOption::new("32GB RAM", "32gb_ram"),
            ],
        },
    )
    .placeholder("Выберите объём RAM")
}

fn disk_select_menu() -> CreateSelectMenu {
    CreateSelectMenu::new(
        "create_server:disk",
        CreateSelectMenuKind::String {
            options: vec![
                CreateSelectMenuOption::new("10GB", "10gb_disk"),
                CreateSelectMenuOption::new("20GB", "20gb_disk"),
                CreateSelectMenuOption::new("40GB", "40gb_disk"),
                CreateSelectMenuOption::new("80GB", "80gb_disk"),
            ],
        },
    )
    .placeholder("Выберите диск")
}

fn threads_select_menu(game: &str) -> CreateSelectMenu {
    let options = match game {
        "gmod" => vec![
            CreateSelectMenuOption::new("1 ядро", "1_threads")
                .description("Оптимально для всех режимов GMOD")
                .default_selection(true),
        ],
        "minecraft_java" => vec![
            CreateSelectMenuOption::new("2 ядра", "2_threads").description("Минимум для стабильности"),
            CreateSelectMenuOption::new("4 ядра", "4_threads").description("Рекомендуется"),
            CreateSelectMenuOption::new("8 ядер", "8_threads").description("Для модпаков/плагинов"),
            CreateSelectMenuOption::new("12 ядер", "12_threads").description("Экстремальные сервера"),
        ],
        "minecraft_bedrock" => vec![
            CreateSelectMenuOption::new("1 ядро", "1_threads"),
            CreateSelectMenuOption::new("2 ядра", "2_threads"),
            CreateSelectMenuOption::new("4 ядра", "4_threads"),
        ],
        _ => vec![
            CreateSelectMenuOption::new("1 ядро", "1_threads"),
            CreateSelectMenuOption::new("2 ядра", "2_threads"),
            CreateSelectMenuOption::new("4 ядра", "4_threads"),
            CreateSelectMenuOption::new("8 ядер", "8_threads"),
        ],
    };

    CreateSelectMenu::new(
        "create_server:threads",
        CreateSelectMenuKind::String { options },
    )
    .placeholder("Выберите количество ядер")
}

async fn send_ram_step(ctx: &Context, component: &ComponentInteraction, state: &ServerCreationState) -> anyhow::Result<()> {
    let menu = ram_select_menu();
    component
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new()
                .content(format!("Шаг 2/4: Игра — **{}**\nВыберите RAM", state.game.as_deref().unwrap_or("?")))
                .select_menu(menu),
        )
        .await?;
    Ok(())
}
async fn send_disk_step(ctx: &Context, component: &ComponentInteraction, state: &ServerCreationState) -> anyhow::Result<()> {
    let menu = disk_select_menu();
    component
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new()
                .content(format!(
                    "Шаг 3/4: Игра — **{}**, RAM — **{}**\nВыберите диск",
                    state.game.as_deref().unwrap(),
                    state.ram.as_deref().unwrap()
                ))
                .select_menu(menu),
        )
        .await?;
    Ok(())
}

async fn send_threads_step(ctx: &Context, component: &ComponentInteraction, state: &ServerCreationState) -> anyhow::Result<()> {
    let game_key = state.game.as_deref().unwrap_or("");
    let menu = threads_select_menu(game_key);

    let next_button = CreateButton::new("create_server:open_modal")
        .label("Далее →")
        .style(ButtonStyle::Primary);

    component
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new()
                .content(format!(
                    "Шаг 4/4: Игра — **{}**, RAM — **{}**, Диск — **{}**\nВыберите ядра и нажмите «Далее»",
                    state.game.as_deref().unwrap(),
                    state.ram.as_deref().unwrap(),
                    state.disk.as_deref().unwrap()
                ))
                .select_menu(menu)
                .button(next_button),
        )
        .await?;
    Ok(())
}

fn create_server_modal() -> CreateModal {
    CreateModal::new(
        "create_server_modal",
        "Финальные данные сервера",
    )
    .components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "Название сервера", "server_name")
                .placeholder("My Awesome GMod Server")
                .required(true)
                .min_length(3)
                .max_length(50),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "Email для уведомлений", "server_email")
                .placeholder("user@example.com")
                .required(true)
                .max_length(100),
        ),
    ])
}
async fn confirm_and_create_server(
    ctx: &Context,
    component: &ComponentInteraction,
    state: ServerCreationState,
    redis: &Redis
) -> anyhow::Result<()> {

    let channel_id = component.channel_id;
    let user_id = component.user.id;

    println!("[DEBUG] Starting server creation for user {}", user_id);

    let bova = BovaPayClient::init().await?;
    println!("[DEBUG] BovaPay client initialized");

    let api_url = std::env::var("API_URL").unwrap_or_else(|_| "http://localhost:8000".to_string());
    let callback_url = format!("{}/bovapay/webhook", api_url.trim_end_matches('/'));
    let redirect_url = std::env::var("PAYMENT_REDIRECT_URL").ok();
    let merchant_id = format!("order-{}-{}", user_id, chrono::Utc::now().timestamp());
    redis.set_json(&format!("payment:{}", merchant_id), &state.clone(), 60*60*24).await?;
    
    let mode = std::env::var("MODE").unwrap_or_default();
    let is_debug = mode.to_lowercase() == "debug";
    
    let amount = if is_debug {
        1000
    } else {
        500
    };
    
    if is_debug {
        println!("[DEBUG] Using test amount: {} (1000 = success, 1100 = success +10, 1200 = success -10, other = failed)", amount);
    }
    
    let payment = CreateP2PRequest {
        user_uuid: bova.uid.clone(),
        merchant_id: merchant_id.clone(),
        amount,
        callback_url: callback_url,
        redirect_url,
        email: state.clone().email,
        customer_name: Some(component.user.name.clone()),
        currency: "rub".into(),
        payeer_identifier: component.user.id.to_string(),
        payeer_ip: "127.0.0.1".into(),
        payeer_type: "ftd".into(),
        payment_method: "card".into(),
    };

    println!("[DEBUG] Creating payment transaction...");
    
    let form_url = if is_debug {
        println!("[DEBUG] Using mock BovaPay response (sandbox skipped)");
        let fake_payment_id = format!("fake-{}", chrono::Utc::now().timestamp());
        format!("https://sandbox.bovatech.cc/payment/{}", fake_payment_id)
    } else {
        let resp = bova.create_transaction(&payment).await?;
        println!("[DEBUG] Payment transaction created: {:?}", resp);
        resp["form_url"].as_str()
            .ok_or_else(|| anyhow::anyhow!("form_url not found in response"))?
            .to_string()
    };
    
    println!("[DEBUG] Form URL: {}", form_url);

    let message = if is_debug {
        format!(
            "🧾 Платёж создан! (ТЕСТОВЫЙ РЕЖИМ - МОК)\n\
            Сумма: {} руб\n\
            Merchant ID: {}\n\n\
            ⚠️ В тестовом режиме платеж будет автоматически обработан через 5 секунд\n\
            (BovaPay sandbox пропущен, используется мок)",
            amount,
            payment.merchant_id
        )
    } else {
        format!("🧾 Платёж создан!\nПерейдите к оплате:\n{}", form_url)
    };

    println!("[DEBUG] Sending response to Discord...");
    component
    .edit_response(
        &ctx.http,
        EditInteractionResponse::new()
            .content(message)
            .components(vec![]),
    )
    .await?;
    println!("[DEBUG] Response sent successfully");

    if is_debug {
        println!("[DEBUG] Simulating payment success in 5 seconds...");
        let merchant_id_clone = merchant_id.clone();
        let state_clone = state.clone();
        let user_id_clone = user_id;
        
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            println!("[DEBUG] Simulating webhook call for merchant_id: {}", merchant_id_clone);
            
            let database_url = std::env::var("DATABASE_URL").unwrap_or_default();
            if database_url.is_empty() {
                eprintln!("[ERROR] DATABASE_URL not set, cannot simulate webhook");
                return;
            }
            
            let pool = match sqlx::PgPool::connect(&database_url).await {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("[ERROR] Failed to connect to database: {:?}", e);
                    return;
                }
            };
            
            let discord_user_id = user_id_clone.get();
            let email = state_clone.email.clone().unwrap_or_default();
            
            match find_or_create_user(&pool, discord_user_id as i64, email).await {
                Ok(user) => {
                    let server_id = match create_server_record(
                        &pool,
                        user.id,
                        state_clone.game.clone().unwrap_or_default(),
                        "1".to_string(),
                        state_clone.server_name.clone().unwrap_or_default(),
                        "pending_payment"
                    ).await {
                        Ok(id) => id,
                        Err(e) => {
                            eprintln!("[ERROR] Failed to create server: {:?}", e);
                            return;
                        }
                    };
                    
                    let subscription = match Subscription::new(
                        &pool,
                        user.id,
                        server_id,
                        1,
                        chrono::Utc::now(),
                        SubscriptionStatus::PendingPayment,
                        false
                    ).await {
                        Ok(sub) => sub,
                        Err(e) => {
                            eprintln!("[ERROR] Failed to create subscription: {:?}", e);
                            return;
                        }
                    };
                    
                    let fake_payment_id = format!("fake-{}", chrono::Utc::now().timestamp());
                    let payment = match Payment::new(
                        &pool,
                        user.id,
                        server_id,
                        subscription.id,
                        "bovapay",
                        fake_payment_id.clone(),
                        1000.0,
                        "rub",
                        serde_json::json!({"mock": true}),
                    ).await {
                        Ok(p) => p,
                        Err(e) => {
                            eprintln!("[ERROR] Failed to create payment: {:?}", e);
                            return;
                        }
                    };
                    
                    let _ = Payment::update_status(
                        &pool,
                        &fake_payment_id,
                        PaymentStatus::Paid,
                        Some(serde_json::json!({"mock": true, "status": "paid"})),
                    ).await;
                    
                    let create_server_event = CreateServerEvent {
                        user_id: user.id,
                        server_id,
                        subscription_id: subscription.id,
                        payment_id: payment.id,
                        payment_status: PaymentStatus::Paid,
                        server_state: state_clone,
                        discord_user_id: discord_user_id as i64,
                    };
                    
                    match save_to_outbox(
                        &pool,
                        "server.create",
                        serde_json::to_value(&create_server_event).unwrap(),
                    ).await {
                        Ok(_) => println!("[DEBUG] Successfully created event in outbox"),
                        Err(e) => eprintln!("[ERROR] Failed to save to outbox: {:?}", e),
                    }
                }
                Err(e) => {
                    eprintln!("[ERROR] Failed to find/create user: {:?}", e);
                }
            }
        });
    }

    Ok(())
}
struct Handler{
    cache: CreationCache,
    redis: Redis,
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("{} готов!", ready.user.name);
        let guild_id = std::env::var("GUILD_ID").unwrap_or("1228840463449063424".to_string());
        let cmd = CreateCommand::new("server")
            .description("Создать игровой сервер")
            .dm_permission(false);
            
        GuildId::new(guild_id.parse().expect("Error")).create_command(&ctx.http, cmd).await.unwrap();
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        
        if let Interaction::Command(command) = interaction.clone() {
            if command.data.name == "server" {
                let menu = game_select_menu();
                let _ = command
                    .create_response(
                        &ctx.http,
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .content("Шаг 1/4: Выберите игру")
                                .select_menu(menu)
                                .ephemeral(true),
                        ),
                    )
                    .await;
                return;
            }
        }
    
        
        if let Interaction::Component(component) = interaction.clone() {
            if !component.data.custom_id.starts_with("create_server:") {
                return;
            }
    
            let user_id = component.user.id;
            let mut state = self.cache.get(&user_id).map(|v| v.clone()).unwrap_or_default();
    
            
            match component.data.custom_id.as_str() {
                "create_server:threads" => {
                    if let ComponentInteractionDataKind::StringSelect { values } = component.data.kind.clone() {
                        state.threads = Some(values[0].clone());
                        self.cache.insert(user_id, state);
                    }
    
                    let _ = component
                        .create_response(&ctx.http, CreateInteractionResponse::Modal(create_server_modal()))
                        .await;
                    return;
                }
    
                "create_server:open_modal" => {
                    let _ = component
                        .create_response(&ctx.http, CreateInteractionResponse::Modal(create_server_modal()))
                        .await;
                    return;
                }
    
                _ => {}
            }
    
            
            let _ = component.defer(&ctx.http).await;
    
            match component.data.custom_id.as_str() {
                "create_server:game" => {
                    if let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind {
                        state.game = Some(values[0].clone());
                        self.cache.insert(user_id, state.clone());
                        let _ = send_ram_step(&ctx, &component, &state).await;
                    }
                }
                "create_server:ram" => {
                    if let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind {
                        state.ram = Some(values[0].clone());
                        self.cache.insert(user_id, state.clone());
                        let _ = send_disk_step(&ctx, &component, &state).await;
                    }
                }
                "create_server:disk" => {
                    if let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind {
                        state.disk = Some(values[0].clone());
                        self.cache.insert(user_id, state.clone());
                        let _ = send_threads_step(&ctx, &component, &state).await;
                    }
                }
                "create_server:do_confirm" => {
                    println!("[DEBUG] create_server:do_confirm button clicked by user {}", user_id);
                    let _ = component.defer(&ctx.http).await;
                    match self.cache.remove(&user_id) {
                        Some((_, state)) => {
                            println!("[DEBUG] Found state in cache for user {}", user_id);
                            if let Err(e) = confirm_and_create_server(&ctx, &component, state, &self.redis).await {
                                eprintln!("[ERROR] Failed to create server: {:?}", e);
                                let _ = component
                                    .edit_response(
                                        &ctx.http,
                                        EditInteractionResponse::new()
                                            .content(format!("❌ Ошибка при создании платежа: {}", e))
                                            .components(vec![]),
                                    )
                                    .await;
                            }
                        }
                        None => {
                            eprintln!("[ERROR] State not found in cache for user {}", user_id);
                            let _ = component
                                .edit_response(
                                    &ctx.http,
                                    EditInteractionResponse::new()
                                        .content("❌ Ошибка: данные создания сервера не найдены. Попробуйте создать сервер заново.")
                                        .components(vec![]),
                                )
                                .await;
                        }
                    }
                }
                "create_server:cancel" => {
                    self.cache.remove(&user_id);
                    let _ = component
                        .edit_response(
                            &ctx.http,
                            EditInteractionResponse::new()
                                .content("❌ Создание сервера отменено.")
                                .components(vec![]),
                        )
                        .await;
                }
                _ => {}
            }
            return;
        }
    
        if let Interaction::Modal(modal) = interaction {
            if modal.data.custom_id != "create_server_modal" {
                return;
            }
    
            let _ = modal.defer(&ctx.http).await;
    
            let user_id = modal.user.id;
            let mut state = self.cache.get(&user_id).map(|v| v.clone()).unwrap_or_default();
    
            for row in &modal.data.components {
                if let ActionRowComponent::InputText(input) = &row.components[0] {
                    match input.custom_id.as_str() {
                        "server_name" => state.server_name = input.value.to_owned(),
                        "server_email" => state.email = input.value.to_owned(),
                        _ => {}
                    }
                }
            }
    
            self.cache.insert(user_id, state.clone());
    
            
            let embed = CreateEmbed::new()
                .title("Подтверждение создания сервера")
                .colour(0x00ff00)
                .fields(vec![
                    ("Игра", state.game.as_deref().unwrap_or("—"), true),
                    ("RAM", state.ram.as_deref().unwrap_or("—"), true),
                    ("Диск", state.disk.as_deref().unwrap_or("—"), true),
                    ("Ядра", state.threads.as_deref().unwrap_or("—"), true),
                    ("Название сервера", state.server_name.as_deref().unwrap_or("—"), false),
                    ("Email", state.email.as_deref().unwrap_or("—"), false),
                ])
                .footer(CreateEmbedFooter::new("Подтвердите создание сервера"));
    
            let buttons = vec![CreateActionRow::Buttons(vec![
                CreateButton::new("create_server:do_confirm")
                    .label("Создать сервер")
                    .style(ButtonStyle::Success),
                CreateButton::new("create_server:cancel")
                    .label("Отмена")
                    .style(ButtonStyle::Danger),
            ])];
    
            let _ = modal
                .edit_response(
                    &ctx.http,
                    EditInteractionResponse::new()
                        .embed(embed)
                        .components(buttons),
                )
                .await;
        }
    }
}

pub struct DiscordBot {
    pub client: Client, 
    pub guild_id: GuildId,
    pub redis: Redis,
}


impl DiscordBot {
    pub async fn new() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        let token = std::env::var("DISCORD_TOKEN")?;
        let application_id = std::env::var("DISCORD_APPLICATION_ID")?;
        let guild_id = std::env::var("GUILD_ID")?;
        let guild = GuildId::new(guild_id.parse()?);
        println!("{}", guild_id);
        let application = ApplicationId::new(application_id.parse()?);
        let intents = GatewayIntents::non_privileged()
            | GatewayIntents::MESSAGE_CONTENT
            | GatewayIntents::GUILD_MEMBERS;
        let cache = Arc::new(DashMap::new());
        let redis_url = std::env::var("REDIS_URL")?;
        let redis = Redis::new(&redis_url).await?;
        let client = Client::builder(&token, intents)
            .event_handler(Handler{ cache: cache.clone(), redis: redis.clone() })
            .application_id(application)
            .await?;
        let commands = vec![
            CreateCommand::new("server")
                .description("Создать игровой сервер")
                .dm_permission(false),
        ];
        client.http.create_guild_commands(guild, &commands).await?;


        Ok(Self {
            client: client,
            guild_id: guild,
            redis: redis,
        })
    }
    pub async fn run_bot(mut self) -> anyhow::Result<()> {
        let shard_manager = self.client.shard_manager.clone();
        tokio::spawn(async move {
            tokio::signal::ctrl_c().await.unwrap();
            shard_manager.shutdown_all().await;
        });
        self.client.start_autosharded().await?;
        Ok(())
    }
}
