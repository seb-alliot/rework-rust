//! What the anti-spam of a server follows, asked at every message.
use runique::prelude::*;

use base_database::data_server::data_server;
use discord_automod::message_filters::short_memory::ShortMemory;
use entities_protection::spam_detection_config::{Entity, Model};
use guild_raid_protection::spam::spam_settings;

/// A change made on the dashboard, or what it learnt from the samples judged, is followed
/// after this long.
const FRESH_FOR: Duration = Duration::from_secs(5);

type Weights = HashMap<String, f64>;

static SETTINGS: LazyLock<ShortMemory<Option<Model>>> =
    LazyLock::new(|| ShortMemory::new(FRESH_FOR));
static WEIGHTS: LazyLock<ShortMemory<Weights>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));

/// Its own, even inside a network. `None` for a server that never set anything.
pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Arc<Option<Model>>, DbErr> {
    if let Some(settings) = SETTINGS.recall(guild_id) {
        return Ok(settings);
    }
    let settings = search!(Entity => GuildId eq guild_id).first(db).await?;
    Ok(SETTINGS.keep(guild_id, settings))
}

/// What each signal weighs, as the network of the server taught it.
pub async fn weights_of(db: &ADb, guild_id: &str) -> Arc<Weights> {
    if let Some(weights) = WEIGHTS.recall(guild_id) {
        return weights;
    }
    let data_id = data_server(db, guild_id).await;
    WEIGHTS.keep(guild_id, spam_settings::weights(db, &data_id).await)
}
