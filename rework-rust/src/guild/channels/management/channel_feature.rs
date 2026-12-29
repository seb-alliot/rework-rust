//! `PATCH /channels-management/by-channel/{channel_id}`: what the bot does in a
//! channel, turned on or off.
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::TransactionTrait;

use crate::threads::auto_threads::{self, Doing, enter};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_discord::server_content::channels;
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild::{ActiveModel, Column, Entity};
use forms_channels_management::one_channel::channel_feature::{
    AUTO_THREAD, OF_ONE_CHANNEL, UNLOGGED,
};
use guild_core::{
    access::{InGuild, Own},
    journal,
};

#[derive(Deserialize)]
pub struct ChannelInPath {
    channel_id: String,
}

/// Takes `{ feature, enabled }`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ChannelInPath { channel_id }): Path<ChannelInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let feature = body["feature"].as_str().unwrap_or_default();
    let is_on = body["enabled"].as_bool() == Some(true);
    switch_feature(&engine, &member, &channel_id, feature, is_on).await?;
    Ok(Json(json!({ "success": true })).into_response())
}

/// Turns the feature on or off in the channel.
pub async fn switch_feature(
    engine: &AEngine,
    member: &InGuild,
    channel_id: &str,
    feature: &str,
    is_on: bool,
) -> Result<(), Failure> {
    let guild_id = member.guild_id.as_str();
    // One that is gone can still be taken off.
    if is_on && !channels::is_of_server(channel_id, guild_id).await? {
        let status = StatusCode::NOT_FOUND;
        return Err(Failure::named(status, "tv_channel_not_found", &[]));
    }
    let Some(name) = write(engine, guild_id, channel_id, feature, is_on).await? else {
        let status = StatusCode::BAD_REQUEST;
        return Err(Failure::named(status, "tv_feature_unknown", &[]));
    };
    let (action, state) = if is_on {
        ("Activation", "activé")
    } else {
        ("Désactivation", "désactivé")
    };
    let entry = journal::Entry {
        module: "Salons",
        action: &format!("{action} : {name}"),
        details: &format!("Salon {channel_id} · {name} {state}"),
        kind: "Settings",
        channel_id: Some(channel_id),
    };
    journal::note(&engine.db, member, entry).await;
    Ok(())
}

/// Gives the name of the feature, `None` for an unknown one. Turning on one that a
/// single channel has takes it from the other.
async fn write(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    feature: &str,
    is_on: bool,
) -> Result<Option<&'static str>, DbErr> {
    let db = &engine.db;
    // The server only keeps a copy of those: their rules say it.
    if feature == AUTO_THREAD.0 {
        auto_threads::turn_in_channel(engine, guild_id, channel_id, is_on).await?;
        return Ok(Some(AUTO_THREAD.1));
    }
    let single = OF_ONE_CHANNEL.into_iter().find(|(key, ..)| *key == feature);
    let name = if let Some((_, name, column)) = single {
        let channel = is_on.then(|| channel_id.to_string());
        Entity::update_many()
            .col_expr(column, Expr::value(channel))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::Id.eq(guild_id))
            .exec(db)
            .await?;
        name
    } else if feature == UNLOGGED.0 {
        // The whole list is written again: nobody changes it meanwhile.
        let transaction = db.begin().await?;
        let saved: Option<Option<Vec<String>>> = Entity::find_by_id(guild_id)
            .select_only()
            .column(Column::LogIgnoredChannelIds)
            .lock(sea_query::LockType::NoKeyUpdate)
            .into_tuple()
            .one(&transaction)
            .await?;
        let mut channels = saved.flatten().unwrap_or_default();
        if !is_on {
            channels.retain(|id| id != channel_id);
        } else if !channels.iter().any(|id| id == channel_id) {
            channels.push(channel_id.to_string());
        }
        let changes = ActiveModel {
            log_ignored_channel_ids: Set(Some(channels)),
            ..Default::default()
        };
        guild_core::save(&transaction, guild_id, changes).await?;
        transaction.commit().await?;
        UNLOGGED.1
    } else {
        return Ok(None);
    };
    forget_server_at_once(engine, guild_id).await;
    Ok(Some(name))
}
