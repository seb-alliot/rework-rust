//! `DELETE /social-follows/{service}/{follow_id}`: the server stops following.
//! One already gone is answered as removed. The bot reads the follows again at
//! each of its rounds: it has nothing to be told.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{Service, enter, record_write};
use base::common::web::response::Failure;
use entities_channels::{
    github_repo_follow as github, hugging_face_follow as hugging_face,
    twitch_channel_follow as twitch, youtube_channel_follow as youtube,
};
use guild_core::access::{InGuild, Own};

#[derive(Deserialize)]
pub struct FollowInPath {
    follow_id: String,
}

/// Removes the follow the identifiers `ours` name, the row's and its server's,
/// and writes in the journal what `told` says of it.
async fn unfollow<E: EntityTrait>(
    engine: &AEngine,
    member: &InGuild,
    ours: [(E::Column, &str); 2],
    service: Service,
    told: fn(&E::Model) -> String,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, member, |rights| rights.can_delete).await?;
    let [(id, follow_id), (server, guild_id)] = ours;
    let details = E::find()
        .filter(id.eq(follow_id))
        .filter(server.eq(guild_id))
        .one(db)
        .await?
        .map(|follow| told(&follow));
    if let Some(details) = details {
        let removed = E::delete_many()
            .filter(id.eq(follow_id))
            .filter(server.eq(guild_id))
            .exec(db)
            .await?;
        // Nothing when someone else removed it in between.
        if removed.rows_affected > 0 {
            record_write(engine, member, service, "Unfollow", &details).await;
        }
    }
    Ok(Json(json!({ "success": true })).into_response())
}

pub async fn youtube(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FollowInPath { follow_id }): Path<FollowInPath>,
) -> Result<Response, Failure> {
    let ours = [
        (youtube::Column::Id, follow_id.as_str()),
        (youtube::Column::GuildId, member.guild_id.as_str()),
    ];
    unfollow::<youtube::Entity>(&engine, &member, ours, Service::YouTube, |follow| {
        format!("Chaîne YouTube \"{}\" unfollow.", follow.channel_name)
    })
    .await
}

pub async fn twitch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FollowInPath { follow_id }): Path<FollowInPath>,
) -> Result<Response, Failure> {
    let ours = [
        (twitch::Column::Id, follow_id.as_str()),
        (twitch::Column::GuildId, member.guild_id.as_str()),
    ];
    unfollow::<twitch::Entity>(&engine, &member, ours, Service::Twitch, |follow| {
        format!("Streamer Twitch \"{}\" unfollow.", follow.streamer_name)
    })
    .await
}

pub async fn github(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FollowInPath { follow_id }): Path<FollowInPath>,
) -> Result<Response, Failure> {
    let ours = [
        (github::Column::Id, follow_id.as_str()),
        (github::Column::GuildId, member.guild_id.as_str()),
    ];
    unfollow::<github::Entity>(&engine, &member, ours, Service::GitHub, |follow| {
        format!("Dépôt GitHub \"{}\" unfollow.", follow.repo)
    })
    .await
}

pub async fn hugging_face(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FollowInPath { follow_id }): Path<FollowInPath>,
) -> Result<Response, Failure> {
    let ours = [
        (hugging_face::Column::Id, follow_id.as_str()),
        (hugging_face::Column::GuildId, member.guild_id.as_str()),
    ];
    unfollow::<hugging_face::Entity>(&engine, &member, ours, Service::HuggingFace, |follow| {
        format!(
            "Suivi Hugging Face {} \"{}\" retiré.",
            follow.kind, follow.target
        )
    })
    .await
}
