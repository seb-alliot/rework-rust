//! Who wrote in the trap, and what: kept as long as nothing is decided.
use redis::{AsyncCommands, ExistenceCheck, RedisResult, SetExpiry, SetOptions};
use runique::prelude::{AEngine, Deserialize, Serialize, tracing};
use twilight_model::{channel::Attachment, gateway::payload::incoming::MessageCreate};

use base_redis::connection::shared_redis;
use discord_shared::{checks::failures::Failed, sending::calls::tag_of};

/// As the TypeScript bot reads them.
const MOST_IMAGES: usize = 5;
/// Longer than a sanction takes, for a bot stopped halfway to leave nothing behind.
const LONGEST_SANCTION: u64 = 120;
/// What a member sends just after is removed, without another sanction.
const JUST_SANCTIONED: i64 = 30;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub url: String,
    pub name: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Caught {
    pub guild_id: String,
    pub user_id: String,
    pub tag: String,
    pub channel_id: String,
    pub content: String,
    pub images: Vec<Image>,
    /// The address of what was said in the channel.
    pub transcript: Option<String>,
}

impl Caught {
    pub fn by(guild_id: &str, message: &MessageCreate, transcript: Option<String>) -> Self {
        let images = message.attachments.iter().filter(|file| is_image(file));
        let images = images.take(MOST_IMAGES).map(|file| Image {
            url: file.url.clone(),
            name: file.filename.clone(),
        });
        Self {
            guild_id: guild_id.to_string(),
            user_id: message.author.id.to_string(),
            tag: tag_of(&message.author),
            channel_id: message.channel_id.to_string(),
            content: message.content.clone(),
            images: images.collect(),
            transcript,
        }
    }

    pub fn key(&self) -> String {
        key_of(&self.guild_id, &self.user_id)
    }
}

/// The name of a member of a server, in all that is remembered of them.
pub fn key_of(guild_id: &str, user_id: &str) -> String {
    format!("{guild_id}:{user_id}")
}

fn is_image(file: &Attachment) -> bool {
    let kind = file.content_type.as_deref();
    kind.is_some_and(|kind| kind.starts_with("image/"))
}

fn claim_on(key: &str) -> String {
    format!("honeypot-caught:{key}")
}

/// Keeps the member for this sanction; `false` when another of their messages has them
/// already. Redis silent, nobody is sanctioned: it could be the second time.
pub async fn claim(engine: &AEngine, key: &str) -> Result<bool, Failed> {
    let Some(mut redis) = shared_redis(engine) else {
        return Err(Failed::Undelivered("Redis n'est pas réglé"));
    };
    let only_first = SetOptions::default()
        .conditional_set(ExistenceCheck::NX)
        .with_expiration(SetExpiry::EX(LONGEST_SANCTION));
    let set: RedisResult<Option<String>> = redis.set_options(claim_on(key), "1", only_first).await;
    match set {
        Ok(set) => Ok(set.is_some()),
        Err(error) => {
            tracing::error!(%error, key, "membre piégé impossible à réserver");
            Err(Failed::Undelivered("Redis ne répond pas"))
        }
    }
}

/// Lets the member go: at once when the sanction failed, for their next message to be
/// sanctioned.
pub async fn end_claim(engine: &AEngine, key: &str, is_sanctioned: bool) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let ended: RedisResult<i64> = if is_sanctioned {
        redis.expire(claim_on(key), JUST_SANCTIONED).await
    } else {
        redis.del(claim_on(key)).await
    };
    if let Err(error) = ended {
        tracing::warn!(%error, key, "membre piégé encore réservé");
    }
}
