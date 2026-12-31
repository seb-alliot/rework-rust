//! The sessions of the bot, kept in Redis while it restarts: Discord then sends what
//! happened meanwhile, and doesn't count a new connection.
use runique::prelude::*;
use twilight_gateway::{ConfigBuilder, Intents, Session, ShardId};

use base_redis::shared_with_bot::{forget_key, keep, kept_as};
use base_settings::SETTINGS;
use discord_shared::voices::voice;

/// Discord closes a session left for longer.
const KEPT_SECONDS: u64 = 120;

#[derive(Deserialize, Serialize)]
struct Kept {
    session: Session,
    address: String,
    /// What was asked of Discord: a session taken up would keep to it.
    intents: u64,
    /// Who was in voice: Discord doesn't say it again to a session taken up.
    #[serde(default)]
    voice: Option<voice::Places>,
}

fn key(shard: ShardId) -> String {
    let (application, number, total) = (&SETTINGS.discord_client_id, shard.number(), shard.total());
    format!("discord-session:{application}:{number}:{total}")
}

/// `config` taking up the session the bot left, once, if it asked for the same `intents`.
pub async fn resumed<Q>(
    engine: &AEngine,
    shard: ShardId,
    intents: Intents,
    config: ConfigBuilder<Q>,
) -> ConfigBuilder<Q> {
    let key = key(shard);
    let Some(kept) = kept_as::<Kept>(engine, &key).await else {
        return config;
    };
    forget_key(engine, &key).await;
    if kept.intents != intents.bits() {
        return config;
    }
    let Some(places) = kept.voice else {
        return config;
    };
    voice::restore(places);
    config.session(kept.session).resume_url(kept.address)
}

/// Whether a server is told of on this connection, as Discord shares them out.
pub fn is_of(shard: ShardId) -> impl Fn(&str) -> bool {
    move |guild_id| {
        let id: u64 = guild_id.parse().unwrap_or(0);
        (id >> 22) % u64::from(shard.total()) == u64::from(shard.number())
    }
}

pub async fn leave(
    engine: &AEngine,
    shard: ShardId,
    intents: Intents,
    session: &Session,
    address: &str,
) {
    let kept = Kept {
        session: session.clone(),
        address: address.to_string(),
        intents: intents.bits(),
        voice: Some(voice::kept(is_of(shard))),
    };
    keep(engine, &key(shard), &kept, KEPT_SECONDS).await;
}
