//! The configurations as the bot applies them to each message: which one takes it, and how
//! its thread is named (`packages/shared/src/autoThread`).
mod conditions;
mod naming;
mod spaces;

use runique::{
    prelude::{serde_json, *},
    translation::Lang,
};

use self::{conditions::Trigger, naming::Naming};
pub use super::sent_configuration::Configuration;
use super::{
    configurations::ShownConfig,
    sent_configuration::{LONGEST_PATTERN, checked},
};
use base_memory::short_memory::{Recalled, ShortMemory};
use base_redis::shared_with_bot::{keep, kept_as};
use base_writing::staff_patterns::Pattern;
use entities_channels::auto_thread_config::{Entity, Model};

/// How much of a message a pattern is tried on.
const LONGEST_TEXT: usize = 4000;
/// How long it is believed without asking Redis again, as in the TypeScript bot.
const FRESH_FOR: Duration = Duration::from_secs(5);
/// How long Redis keeps them, in seconds, when nobody says they changed.
const KEPT_FOR: u64 = 300;

/// What a configuration looks at in a message.
pub struct Facts {
    /// Its text, the members, the roles and the channels under their names.
    pub content: String,
    pub author_id: String,
    pub author_name: String,
    pub author_username: String,
    pub role_ids: Vec<String>,
    pub is_bot: bool,
    pub is_webhook: bool,
    pub is_reply: bool,
    pub attachments: usize,
    /// Pictures, videos and GIFs, attached or shown under a link.
    pub media: usize,
    /// The title of the first embed, else what it says.
    pub embed_title: String,
    pub channel_name: String,
    pub created_at: NaiveDateTime,
}

/// As the TypeScript bot keeps one in Redis.
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    id: String,
    channel_id: String,
    position: i32,
    #[serde(flatten)]
    chosen: Configuration,
}

/// A configuration that is on, its patterns ready to be tried.
pub struct AutoThread {
    kept: Kept,
    trigger: Trigger,
    naming: Naming,
}

impl AutoThread {
    fn new(kept: Kept) -> Self {
        Self {
            trigger: Trigger::of(&kept.chosen),
            naming: Naming::of(&kept.chosen),
            kept,
        }
    }

    pub fn id(&self) -> &str {
        &self.kept.id
    }

    pub fn channel_id(&self) -> &str {
        &self.kept.channel_id
    }

    pub fn chosen(&self) -> &Configuration {
        &self.kept.chosen
    }

    /// Whether the message `facts` describes opens a thread.
    pub fn accepts(&self, facts: &Facts) -> bool {
        self.trigger.accepts(facts)
    }

    /// The name of the thread, the `number`th of the configuration.
    pub fn thread_name(&self, facts: &Facts, lang: Lang, number: i32) -> String {
        self.naming.name_of(facts, lang, number)
    }
}

/// A pattern of a configuration; `None` for one that can't be tried, which finds nothing.
fn pattern(written: &str) -> Option<Pattern> {
    Pattern::read(written, LONGEST_PATTERN)
}

static KNOWN: LazyLock<ShortMemory<[AutoThread]>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// Those of the server that are on, by channel then in the order they are tried, up to
/// five seconds late. Each server of a network keeps its own.
pub async fn on_server(engine: &AEngine, guild_id: &str) -> Result<Arc<[AutoThread]>, DbErr> {
    let before = match KNOWN.recall_or_due(guild_id) {
        Recalled::Fresh(known) => return Ok(known),
        Recalled::Due(before) => before,
    };
    let read = read(engine, guild_id).await?;
    let is_same =
        |known: &Arc<[AutoThread]>| Iterator::eq(known.iter().map(|one| &one.kept), &read);
    let known: Arc<[AutoThread]> = match before {
        // Their patterns are ready already.
        Some(known) if is_same(&known) => known,
        _ => read.into_iter().map(AutoThread::new).collect(),
    };
    Ok(KNOWN.keep(guild_id, known))
}

/// As Redis keeps them, else as the database says.
async fn read(engine: &AEngine, guild_id: &str) -> Result<Vec<Kept>, DbErr> {
    let key = format!("guild:{guild_id}:autothread");
    if let Some(kept) = kept_as(engine, &key).await {
        return Ok(kept);
    }
    let saved = search!(
        Entity =>
        GuildId eq guild_id,
        Enabled eq true,
        asc ChannelId,
        asc Position,
        asc CreatedAt
    )
    .all(&engine.db)
    .await?;
    let read: Vec<Kept> = saved.into_iter().filter_map(still_right).collect();
    keep(engine, &key, &read, KEPT_FOR).await;
    Ok(read)
}

/// A row saved before a rule changed may not pass it any more: it is left out rather than
/// opening threads at random.
fn still_right(saved: Model) -> Option<Kept> {
    let (id, channel_id) = (saved.id.clone(), saved.channel_id.clone());
    let position = saved.position;
    let saved = serde_json::to_value(ShownConfig::from(saved)).ok()?;
    Some(Kept {
        id,
        channel_id,
        position,
        chosen: checked(&saved).ok()?,
    })
}
