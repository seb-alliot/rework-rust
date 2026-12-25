//! `/staff-profile`: what a staff member writes about themselves for the
//! team page of the site, and whether they stay off it.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::OnConflict;

use super::SiteMember;
use base::{
    cache::shared_with_bot,
    common::{
        database::db::now,
        web::{request::JsonBody, response::Failure},
    },
};
use entities_websites::site_staff_profile::{ActiveModel, Column, Entity, Model};
use guild_core::{network::data_server, user::access::staffed};

const LONGEST_BIO: usize = 400;

/// Whether the member is in the staff of the server, or of the main server
/// of its network.
async fn is_staff(db: &ADb, member: &SiteMember) -> Result<bool, DbErr> {
    let guild_ids = [member.guild_id.as_str()];
    Ok(!staffed(db, &member.user_id, &guild_ids).await?.is_empty())
}

/// The member's card; a network's servers share it.
async fn saved_profile(db: &ADb, data_id: &str, user_id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .one(db)
        .await
}

/// `GET /staff-profile`: the member's own card, empty until they write it.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let (card, is_staff) = tokio::try_join!(
        saved_profile(db, &data_id, &member.user_id),
        is_staff(db, &member)
    )?;
    let (bio, hidden) = card.map_or((None, false), |card| (card.bio, card.hidden));
    let profile = json!({
        "isStaff": is_staff,
        "bio": bio.unwrap_or_default(),
        "hidden": hidden,
    });
    Ok(Json(json!({ "profile": profile })).into_response())
}

/// `PUT /staff-profile`: changes what was sent of `bio` and `hidden`. An
/// agent holding the site doesn't keep a member from their own card.
pub async fn save_profile(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    // An empty text removes the bio; anything but a text leaves it.
    let bio: Option<Option<String>> = sent.get("bio").and_then(Value::as_str).map(|bio| {
        let bio: String = bio.trim().chars().take(LONGEST_BIO).collect();
        (!bio.is_empty()).then_some(bio)
    });
    let hidden = sent.get("hidden").and_then(Value::as_bool);

    if !is_staff(db, &member).await? {
        let why = json!({ "error": "not_staff", "detail": null });
        return Err(Failure::Refused(StatusCode::FORBIDDEN, why));
    }

    let mut changed = vec![Column::UpdatedAt];
    if bio.is_some() {
        changed.push(Column::Bio);
    }
    if hidden.is_some() {
        changed.push(Column::Hidden);
    }
    Entity::insert(ActiveModel {
        guild_id: Set(data_id.clone()),
        user_id: Set(member.user_id.clone()),
        bio: Set(bio.flatten()),
        hidden: Set(hidden.unwrap_or(false)),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([Column::GuildId, Column::UserId])
            .update_columns(changed)
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    let card = saved_profile(db, &data_id, &member.user_id).await?;
    // The bot keeps the team page of each server.
    shared_with_bot::forget_server_at_once(&engine, &member.guild_id).await;

    let (bio, hidden) = card.map_or((None, false), |card| (card.bio, card.hidden));
    let profile = json!({ "bio": bio.unwrap_or_default(), "hidden": hidden });
    Ok(Json(json!({ "profile": profile })).into_response())
}
