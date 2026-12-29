//! A channel nobody writes in any more, put away.
use runique::sea_orm::ActiveValue::Unchanged;
use runique::{
    prelude::{serde_json::to_value, *},
    translation::Lang,
    utils::aliases::ADb,
};

use super::{changed, failed, settings, settings_of, text_channel};
use base_database::db::{create_or_change, now};
use base_discord::{
    DiscordError,
    requests::{
        changes::Target,
        messages::{self, Message},
    },
    rights::permissions::SEND_MESSAGES,
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_places,
        channel_rules::{self, NewRule, RuleChange},
        server::{self, Channel, Server, kind},
    },
};
use base_web::response::Failure;
use entities_channels::channel_health_archive as archive;
use guild_core::{language, network::data_server};

/// What makes a category the one of the archives.
const ARCHIVES: &str = "archives";

/// Puts the channel under the archives, read by all and written in by nobody. What it was
/// is kept first: a channel moved can always be taken back.
pub async fn put_away(engine: &AEngine, guild_id: &str, channel_id: &str) -> Result<(), Failure> {
    let refused = || failed("api.channel_health_not_archived");
    let db = &engine.db;
    let server = server::read_again(guild_id).await?;
    let server = (*server).as_ref().ok_or_else(refused)?;
    let channel = text_channel(server, channel_id).ok_or_else(refused)?;
    let settings = settings_of(db, guild_id).await?.ok_or_else(refused)?;
    let lang = language::spoken_on(db, guild_id).await;
    let on_failure = |error: DiscordError| {
        tracing::error!(%error, guild_id, channel_id, "salon non archivé");
        refused()
    };

    let category_id = category_of_archives(db, server, &settings, &lang)
        .await?
        .map_err(on_failure)?;
    // Already there: noting what it is now would lose what it was.
    if channel.parent_id() == Some(category_id.as_str()) {
        return Ok(());
    }
    let rules = channel_changes::settings_of(channel_id).await;
    let rules = rules.map_err(on_failure)?.rules.unwrap_or_default();
    let data_id = data_server(db, guild_id).await;
    keep(db, &data_id, server, channel, &rules).await?;

    let reason = lang.get("bot.x3_chealth_archive_reason");
    if let Err(error) = channel_changes::move_and_match(channel_id, &category_id, &reason).await {
        // Still in its place: it isn't one of the archived.
        archive::Entity::delete_by_id((data_id, channel_id.to_string()))
            .exec(db)
            .await?;
        return Err(on_failure(error));
    }
    let closed = async {
        // The channel now has the rules of the category.
        let now = server.channel(&category_id);
        let now = now.map_or((0, 0), |category| category.rule_of(guild_id));
        let silent = RuleChange {
            deny: SEND_MESSAGES,
            ..RuleChange::default()
        };
        let everyone = Target::Role(guild_id);
        channel_rules::change(channel_id, everyone, now, silent, &reason).await?;
        let notice = Message::text(lang.get("bot.x3_chealth_archive_notice"));
        messages::post(channel_id, &notice).await
    };
    let closed = closed.await;
    changed(engine, guild_id).await;
    closed.map(|_| ()).map_err(on_failure)
}

/// The category the server chose for its archives, one already named so, or a new one.
async fn category_of_archives(
    db: &ADb,
    server: &Server,
    settings: &settings::Model,
    lang: &Lang,
) -> Result<Result<String, DiscordError>, DbErr> {
    let chosen = settings.archive_category_id.as_deref();
    if let Some(chosen) = chosen.and_then(|id| server.channel(id)) {
        return Ok(Ok(chosen.id.clone()));
    }
    let is_archives = |channel: &&Channel| {
        channel.kind == kind::CATEGORY && channel.name.to_lowercase().contains(ARCHIVES)
    };
    if let Some(found) = server.channels.iter().find(is_archives) {
        return Ok(Ok(found.id.clone()));
    }
    let category = ChannelSettings {
        name: Some(lang.get("bot.x3_chealth_archive_category_name").to_string()),
        kind: Some(kind::CATEGORY),
        ..ChannelSettings::default()
    };
    let reason = lang.get("bot.x3_chealth_archive_category_reason");
    let created = match channel_changes::create(server.id(), &category, &reason).await {
        Ok(created) => created.id,
        Err(error) => return Ok(Err(error)),
    };
    let changes = settings::ActiveModel {
        guild_id: Unchanged(server.id().to_string()),
        archive_category_id: Set(Some(created.clone())),
        ..Default::default()
    };
    changes.update(db).await?;
    Ok(Ok(created))
}

/// Notes where the channel was and what it allowed.
async fn keep(
    db: &ADb,
    data_id: &str,
    server: &Server,
    channel: &Channel,
    rules: &[NewRule],
) -> Result<(), DbErr> {
    let rules = to_value(rules).map_err(|error| DbErr::Json(error.to_string()))?;
    let rank = channel_places::rank_of(server, channel);
    let row = archive::ActiveModel {
        guild_id: Set(data_id.to_string()),
        channel_id: Set(channel.id.clone()),
        channel_name: Set(channel.name.clone()),
        previous_parent_id: Set(channel.parent_id().map(str::to_string)),
        previous_position: Set(i32::try_from(rank).unwrap_or(i32::MAX)),
        permission_overwrites: Set(rules),
        archived_at: Set(now()),
        restored_at: Set(None),
        restored_by: Set(None),
    };
    let key = [archive::Column::GuildId, archive::Column::ChannelId];
    create_or_change(db, row, &key).await?;
    Ok(())
}
