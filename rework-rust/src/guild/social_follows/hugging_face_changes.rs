//! `POST /social-follows/huggingface`: the settings of a repository or an
//! author already followed. Following a new one goes to the bot, which asks
//! Hugging Face whether it exists, with its own token.
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::tf};

use super::{Service, enter, record_write, shown_hugging_face};
use crate::formulaires::HuggingFaceFollow;
use base::{
    bot::relay::forward_to_bot,
    common::{
        database::db::create_or_change,
        web::{request::json_and_request, response::Failure},
    },
};
use entities_channels::hugging_face_follow::{ActiveModel, Column, Entity};
use guild_core::access::{InGuild, Own};

const MOST_FOLLOWS: u64 = 25;

pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, |rights| rights.can_configure).await?;
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    match change_followed(&engine, &member, &sent).await? {
        Some(follow) => Ok(Json(follow).into_response()),
        None => Ok(forward_to_bot(request).await),
    }
}

/// The same for a page: `None` for one that isn't followed yet, which is the bot's.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Option<Value>, Failure> {
    enter(&engine.db, member, |rights| rights.can_configure).await?;
    change_followed(engine, member, sent).await
}

async fn change_followed(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Option<Value>, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let (kind, target) = HuggingFaceFollow::target_in(sent)?;

    let followed = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Kind.eq(kind))
        .filter(Column::Target.eq(target.as_str()))
        .count(db)
        .await?;
    if followed == 0 {
        let follows = Entity::find()
            .filter(Column::GuildId.eq(guild_id))
            .count(db)
            .await?;
        if follows >= MOST_FOLLOWS {
            let most = MOST_FOLLOWS.to_string();
            let why = tf("api.hugging_face_too_many_follows", &[&most]);
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        return Ok(None);
    }

    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        kind: Set(kind.to_string()),
        target: Set(target),
        ..HuggingFaceFollow::alerts_in(sent)?
    };
    let key = [Column::GuildId, Column::Kind, Column::Target];
    let follow = create_or_change(db, row, &key).await?;

    let details = format!(
        "Suivi Hugging Face {} \"{}\" ajouté/mis à jour.",
        follow.kind, follow.target
    );
    record_write(engine, member, Service::HuggingFace, "Follow", &details).await;
    Ok(Some(shown_hugging_face(&follow)))
}
