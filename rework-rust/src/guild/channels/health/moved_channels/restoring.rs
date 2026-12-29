//! An archived channel, back where it was.
use runique::{
    prelude::{
        serde_json::{Value, from_value},
        *,
    },
    translation::t,
};

use super::{changed, failed};
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::{self, Message},
    server_content::{
        channel_changes, channel_places,
        channel_rules::NewRule,
        server::{self, Server, kind},
    },
};
use base_web::response::Failure;
use entities_channels::channel_health_archive as archive;
use guild_core::{access::InGuild, network::data_server};

const REASON: &str = "Channel Health Monitor: restauration du salon archivé";
const BACK: &str = "Ce salon a été sorti des archives par le staff.";

/// Puts an archived channel back under its category, at its place and with what it
/// allowed; out of any category when its own is gone.
pub async fn restore(engine: &AEngine, member: &InGuild, channel_id: &str) -> Result<(), Failure> {
    let not_found = |why: &str| Failure::refused(StatusCode::NOT_FOUND, &t(why));
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let kept = search!(
        archive::Entity => GuildId eq data_id.as_str(), ChannelId eq channel_id, RestoredAt isnull
    )
    .first(db)
    .await?
    .ok_or_else(|| not_found("api.channel_health_not_in_archives"))?;
    let server = server::read_again(guild_id).await?;
    let refused = || failed("api.channel_health_not_restored");
    let server = (*server).as_ref().ok_or_else(refused)?;
    if server.channel(channel_id).is_none() {
        archive::Entity::delete_by_id((data_id, channel_id.to_string()))
            .exec(db)
            .await?;
        return Err(not_found("api.channel_health_channel_gone"));
    }

    let category = kept.previous_parent_id.as_deref();
    let category = category.and_then(|id| server.channel(id));
    let category = category.filter(|category| category.kind == kind::CATEGORY);
    let category_id = category.map(|category| category.id.as_str());
    let rules = kept_rules(&kept.permission_overwrites, server);
    let moved = channel_changes::move_with_rules(channel_id, category_id, &rules, REASON);
    if let Err(error) = moved.await {
        tracing::error!(%error, guild_id, channel_id, "salon non sorti des archives");
        return Err(refused());
    }
    // It is back: a place that isn't quite the same doesn't undo that.
    let rank = usize::try_from(kept.previous_position).unwrap_or(0);
    if let Err(error) = place(guild_id, channel_id, rank).await {
        tracing::warn!(%error, guild_id, channel_id, "place du salon non rétablie");
    }

    archive::Entity::update_many()
        .set(archive::ActiveModel {
            restored_at: Set(Some(now())),
            restored_by: Set(Some(member.session.user_id.clone())),
            ..Default::default()
        })
        .filter(archive::Column::GuildId.eq(data_id))
        .filter(archive::Column::ChannelId.eq(channel_id))
        .exec(db)
        .await?;
    changed(engine, guild_id).await;
    if let Err(error) = messages::post(channel_id, &Message::text(BACK)).await {
        tracing::warn!(%error, guild_id, channel_id, "retour du salon non annoncé");
    }
    Ok(())
}

/// The rules kept, without a damaged one or that of a role deleted since: Discord would
/// refuse them all.
fn kept_rules(kept: &Value, server: &Server) -> Vec<NewRule> {
    let exists = |rule: &NewRule| {
        !rule.is_about_role() || server.roles.iter().any(|role| role.id == rule.target_id())
    };
    let rules = kept.as_array().into_iter().flatten();
    rules
        .filter_map(|rule| from_value::<NewRule>(rule.clone()).ok())
        .filter(|rule| rule.makes_sense() && exists(rule))
        .collect()
}

async fn place(guild_id: &str, channel_id: &str, rank: usize) -> Result<(), DiscordError> {
    // Read again: it is counted among the channels of its category.
    let server = server::read_again(guild_id).await?;
    let Some(server) = &*server else {
        return Ok(());
    };
    match server.channel(channel_id) {
        Some(channel) => channel_places::move_to_rank(server, channel, rank, REASON).await,
        None => Ok(()),
    }
}
