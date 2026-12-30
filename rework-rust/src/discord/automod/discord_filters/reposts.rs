//! A message posted again without what is refused, under the name and the picture of its
//! author.
// Bot: censorService.ts.
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use runique::{
    aliases::ADb,
    prelude::{AEngine, Duration, HashMap, Regex, tokio, tracing},
};

use super::masks::{Span, masked};
use crate::message_filters::short_memory::ShortMemory;
use base_discord::{
    DiscordError, Refusal,
    requests::{
        api::HTTP,
        attached_files::AttachedFile,
        messages::{Mentions, Message},
        webhooks::{self, Appearance, WebhookKey},
    },
    rights::permissions::MANAGE_WEBHOOKS,
    server_content::server::{self, Member, Server, bot_id, kind},
};
use base_discord_people::identities::any_avatar_of;
use base_writing::sent_values::cut_text;
use guild_core::language;
use guild_moderation::bot_texts::said;

const WEBHOOK: &str = "Kotbo · censure";
/// A message that breaks two rules makes two events: what each hides is brought together
/// before it is posted once.
const GATHERING: Duration = Duration::from_millis(800);
const WEBHOOK_KEPT: Duration = Duration::from_secs(3600);
const UNKNOWN_WEBHOOK: u32 = 10015;
const LONGEST_NAME: usize = 80;
/// The most a server takes, whatever its boosts.
const HEAVIEST_FILES: u64 = 100 * 1024 * 1024;
const PICTURE_SIZE: u16 = 128;

/// Discord refuses a webhook that has them in its name.
static REFUSED_NAMES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)discord|clyde").expect("the pattern is valid"));

/// By the channel they are on.
static WEBHOOKS: LazyLock<ShortMemory<WebhookKey>> =
    LazyLock::new(|| ShortMemory::new(WEBHOOK_KEPT));

static GATHERED: LazyLock<Mutex<HashMap<String, Repost>>> = LazyLock::new(Mutex::default);

pub struct Attached {
    pub name: String,
    pub url: String,
    pub size: u64,
}

pub struct Repost {
    pub guild_id: String,
    pub channel_id: String,
    pub user_id: String,
    pub content: String,
    /// What to hide.
    pub spans: Vec<Span>,
    /// Its files, while the message is still there.
    pub files: Vec<Attached>,
}

impl Repost {
    /// The same for the events of one message.
    fn name(&self) -> String {
        let Self {
            guild_id,
            channel_id,
            user_id,
            content,
            ..
        } = self;
        format!("{guild_id}:{channel_id}:{user_id}:{content}")
    }
}

fn gathered() -> MutexGuard<'static, HashMap<String, Repost>> {
    GATHERED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Posts it in a moment, with what the other rules hide in the same message.
pub fn post_soon(engine: &AEngine, repost: Repost) {
    let name = repost.name();
    {
        let mut gathered = gathered();
        if let Some(known) = gathered.get_mut(&name) {
            known.spans.extend(repost.spans);
            return;
        }
        gathered.insert(name.clone(), repost);
    }
    let engine = engine.clone();
    tokio::spawn(async move {
        tokio::time::sleep(GATHERING).await;
        let repost = gathered().remove(&name);
        if let Some(repost) = repost {
            post(&engine, &repost).await;
        }
    });
}

/// Posts it now. One that can't be is only logged: what is refused stays hidden.
pub async fn post(engine: &AEngine, repost: &Repost) {
    if let Err(refusal) = try_to_post(&engine.db, repost).await {
        let channel_id = repost.channel_id.as_str();
        let why = refusal.in_full();
        tracing::warn!(why, channel_id, "message censuré non republié");
    }
}

/// Where the webhook is, and the thread to write in.
struct Place<'a> {
    host_id: &'a str,
    thread_id: Option<&'a str>,
}

impl<'a> Place<'a> {
    fn of(server: &'a Server, channel_id: &'a str) -> Option<Self> {
        let channel = server.channel(channel_id)?;
        let host_id = server.channel_around(channel_id);
        let host = server.channel(host_id)?;
        let takes_webhooks = matches!(
            host.kind,
            kind::TEXT | kind::ANNOUNCEMENT | kind::FORUM | kind::MEDIA | kind::VOICE | kind::STAGE
        );
        takes_webhooks.then_some(Self {
            host_id,
            thread_id: channel.is_thread().then_some(channel_id),
        })
    }
}

async fn try_to_post(db: &ADb, repost: &Repost) -> Result<(), Refusal> {
    let (guild_id, channel_id) = (repost.guild_id.as_str(), repost.channel_id.as_str());
    let mut server = server::server(guild_id).await?;
    let is_known = |server: &Server| server.channel(channel_id).is_some();
    if !(*server).as_ref().is_some_and(is_known) {
        server = server::read_again(guild_id).await?;
    }
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let Some(place) = Place::of(server, channel_id) else {
        return Ok(());
    };
    let bot = server::member(guild_id, &bot_id().await?).await?;
    let may = |bot: &Member| server.allows(place.host_id, bot, MANAGE_WEBHOOKS);
    if !(*bot).as_ref().is_some_and(may) {
        let host_id = place.host_id;
        tracing::warn!(
            guild_id,
            host_id,
            "webhooks interdits au bot, censure non republiée"
        );
        return Ok(());
    }

    let author = server::member(guild_id, &repost.user_id).await;
    let author = author.ok();
    let author = author.as_deref().and_then(Option::as_ref);
    let name = author.map_or_else(|| name_from(""), |author| name_from(author.shown_name()));
    let picture = author.map(|author| any_avatar_of(guild_id, author, PICTURE_SIZE));
    let shown = Appearance {
        name: Some(&name),
        avatar_url: picture.as_deref(),
        thread_id: place.thread_id,
        ..Appearance::default()
    };
    let lang = language::spoken_on(db, guild_id).await;
    let reason = said(lang, "x7_censor_webhook_reason", &[]);
    let content = masked(&repost.content, &repost.spans, lang);
    // The members stay notified, as by the message itself; the roles and everyone never are.
    let mut message = Message::text(content).notifying(Mentions::Members);
    message.files = downloaded(&repost.files).await;
    let sent = send(place.host_id, &reason, &message, shown).await;
    if sent.is_err() && !message.files.is_empty() {
        // A file too heavy doesn't take the text with it.
        message.files.clear();
        return send(place.host_id, &reason, &message, shown).await;
    }
    sent
}

/// Sends it, once more when somebody removed the webhook since.
async fn send(
    host_id: &str,
    reason: &str,
    message: &Message,
    shown: Appearance<'_>,
) -> Result<(), Refusal> {
    let webhook = webhook_of(host_id, reason).await?;
    match webhooks::send(&webhook, message, shown).await {
        Err(refusal) if refusal.code == Some(UNKNOWN_WEBHOOK) => {
            WEBHOOKS.forget(host_id);
            let webhook = webhook_of(host_id, reason).await?;
            webhooks::send(&webhook, message, shown).await.map(|_| ())
        }
        sent => sent.map(|_| ()),
    }
}

async fn webhook_of(host_id: &str, reason: &str) -> Result<WebhookKey, DiscordError> {
    if let Some(webhook) = WEBHOOKS.recall(host_id) {
        return Ok((*webhook).clone());
    }
    let webhook = webhooks::own(host_id, WEBHOOK, reason).await?;
    let webhook = webhook
        .key()
        .ok_or_else(|| DiscordError::Unavailable("webhook de censure sans clé".to_string()))?;
    WEBHOOKS.keep(host_id, webhook.clone());
    Ok(webhook)
}

/// All the files, or none: without one of them, the text goes alone.
async fn downloaded(files: &[Attached]) -> Vec<AttachedFile> {
    let size: u64 = files.iter().map(|file| file.size).sum();
    if size > HEAVIEST_FILES {
        return Vec::new();
    }
    let mut downloaded = Vec::with_capacity(files.len());
    for file in files {
        let content = async {
            let answer = HTTP.get(&file.url).send().await?.error_for_status()?;
            answer.bytes().await
        };
        match content.await {
            Ok(content) => downloaded.push(AttachedFile {
                name: file.name.clone(),
                content: content.to_vec(),
            }),
            Err(error) => {
                let error = error.without_url();
                tracing::warn!(%error, "pièce jointe d'un message censuré non recopiée");
                return Vec::new();
            }
        }
    }
    downloaded
}

fn name_from(shown: &str) -> String {
    let name = REFUSED_NAMES.replace_all(shown, "").replace("```", "");
    match cut_text(name.trim(), LONGEST_NAME) {
        "" => "Membre".to_string(),
        name => name.to_string(),
    }
}
