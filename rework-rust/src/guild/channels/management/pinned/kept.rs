//! The pinned messages of a server as the bot reads them at each message, and posting one
//! again when it is time.
use runique::prelude::{serde_json::Value, *};

use super::{
    posting::{Posting, Standing, post_again},
    settings::channel_name,
};
use base_database::whole_row::whole_row;
use base_discord::server_content::server;
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::{forget_key, keep, kept_as};
use base_web::response::Failure;
use entities_channels::sticky_message::{Entity, Model};

/// How long it is believed without asking Redis again, as in the TypeScript bot.
const FRESH_FOR: Duration = Duration::from_secs(5);
/// How long Redis keeps them, in seconds, when nobody says they changed.
const KEPT_FOR: u64 = 300;

/// What decides when it is posted again, under the names the TypeScript bot keeps it by.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptSticky {
    pub channel_id: String,
    enabled: bool,
    content: String,
    json_enabled: bool,
    json_payload: Option<String>,
    webhook_id: Option<String>,
    message_threshold: i32,
    cooldown_seconds: i32,
    pub idle_repost_minutes: i32,
    expires_at: Option<DateTime<Utc>>,
    pub last_message_id: Option<String>,
    last_posted_at: Option<DateTime<Utc>>,
}

impl From<&Model> for KeptSticky {
    fn from(sticky: &Model) -> Self {
        Self {
            channel_id: sticky.channel_id.clone(),
            enabled: sticky.enabled,
            content: sticky.content.clone(),
            json_enabled: sticky.json_enabled,
            json_payload: sticky.json_payload.clone(),
            webhook_id: sticky.webhook_id.clone(),
            message_threshold: sticky.message_threshold,
            cooldown_seconds: sticky.cooldown_seconds,
            idle_repost_minutes: sticky.idle_repost_minutes,
            expires_at: sticky.expires_at.map(|date| date.and_utc()),
            last_message_id: sticky.last_message_id.clone(),
            last_posted_at: sticky.last_posted_at.map(|date| date.and_utc()),
        }
    }
}

impl KeptSticky {
    /// Whether it is to be kept at the bottom: on, not over, with something to say.
    pub fn is_pinned(&self) -> bool {
        let is_over = self.expires_at.is_some_and(|end| end <= Utc::now());
        let said = if self.json_enabled {
            self.json_payload.as_deref().unwrap_or_default()
        } else {
            &self.content
        };
        self.enabled && !is_over && !said.trim().is_empty()
    }

    /// Whether the webhook that posts it wrote the message.
    pub fn is_written_by(&self, webhook_id: Option<&str>) -> bool {
        webhook_id.is_some() && self.webhook_id.as_deref() == webhook_id
    }

    /// How many messages below it bring it back down.
    pub fn threshold(&self) -> usize {
        usize::try_from(self.message_threshold)
            .unwrap_or_default()
            .max(1)
    }

    /// Whether it was posted too lately to be posted again.
    pub fn is_resting(&self) -> bool {
        let rest = i64::from(self.cooldown_seconds) * 1000;
        self.last_posted_at.is_some_and(|posted_at| {
            let elapsed = Utc::now().signed_duration_since(posted_at);
            elapsed.num_milliseconds() < rest
        })
    }
}

static KNOWN: LazyLock<ShortMemory<[KeptSticky]>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// Those of the server, up to five seconds late. Each server of a network keeps its own.
pub async fn on_server(engine: &AEngine, guild_id: &str) -> Result<Arc<[KeptSticky]>, DbErr> {
    KNOWN.recent(guild_id, read(engine, guild_id)).await
}

/// As Redis keeps them, else as the database says.
async fn read(engine: &AEngine, guild_id: &str) -> Result<Vec<KeptSticky>, DbErr> {
    let key = key_of(guild_id);
    if let Some(kept) = kept_as(engine, &key).await {
        return Ok(kept);
    }
    let stickies = search!(Entity => GuildId eq guild_id)
        .all(&engine.db)
        .await?;
    // Whole: the TypeScript bot posts from what is kept there.
    let rows: Vec<Value> = stickies.iter().map(whole_row).collect();
    keep(engine, &key, &rows, KEPT_FOR).await;
    Ok(stickies.iter().map(KeptSticky::from).collect())
}

fn key_of(guild_id: &str) -> String {
    format!("guild:{guild_id}:sticky")
}

pub(super) async fn forget(engine: &AEngine, guild_id: &str) {
    KNOWN.forget(guild_id);
    forget_key(engine, &key_of(guild_id)).await;
}

/// Posts `sticky`, just read, below the messages written since. `false` when it stays
/// where it is: the logs say why Discord refused it, if it did.
pub async fn bring_down(engine: &AEngine, mut sticky: Model) -> Result<bool, Failure> {
    let server = server::server(&sticky.guild_id).await?;
    let known = (*server).as_ref();
    let known = known.filter(|server| channel_name(server, &sticky.channel_id).is_some());
    let Some(server) = known else {
        return Ok(false);
    };
    let posting = post_again(engine, server, &mut sticky, Standing::GivesWay).await;
    forget(engine, &sticky.guild_id).await;
    Ok(matches!(posting?, Posting::Posted))
}
