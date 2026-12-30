//! The sessions of the bot, kept in Redis while it restarts: Discord then sends what
//! happened meanwhile, and doesn't count a new connection.
use runique::prelude::*;
use twilight_gateway::{ConfigBuilder, Session, ShardId};

use base_redis::shared_with_bot::{forget_key, keep, kept_as};
use base_settings::SETTINGS;

/// Discord closes a session left for longer.
const KEPT_SECONDS: u64 = 120;

#[derive(Deserialize, Serialize)]
struct Kept {
    session: Session,
    address: String,
}

fn key(shard: ShardId) -> String {
    let (application, number, total) = (&SETTINGS.discord_client_id, shard.number(), shard.total());
    format!("discord-session:{application}:{number}:{total}")
}

/// `config` taking up the session the bot left, once.
pub async fn resumed<Q>(
    engine: &AEngine,
    shard: ShardId,
    config: ConfigBuilder<Q>,
) -> ConfigBuilder<Q> {
    let key = key(shard);
    let Some(Kept { session, address }) = kept_as(engine, &key).await else {
        return config;
    };
    forget_key(engine, &key).await;
    config.session(session).resume_url(address)
}

pub async fn leave(engine: &AEngine, shard: ShardId, session: &Session, address: &str) {
    let kept = Kept {
        session: session.clone(),
        address: address.to_string(),
    };
    keep(engine, &key(shard), &kept, KEPT_SECONDS).await;
}
