//! `POST /social-follows/huggingface`: the settings of a repository or an
//! author already followed. Following a new one goes to the bot, which asks
//! Hugging Face whether it exists, with its own token.
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf};
use sea_orm::{
    Condition,
    sea_query::{Asterisk, Func},
};

use super::{Service, enter, record_write, shown_hugging_face};
use crate::formulaires::HuggingFaceFollow;
use base_bot::relay::forward_to_bot;
use base_database::db::create_or_change;
use base_web::{request::json_and_request, response::Failure};
use entities_channels::hugging_face_follow::{ActiveModel, Column, Entity, Model};
use guild_core::access::{InGuild, Own};

const MOST_FOLLOWS: i64 = 25;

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
        Some(follow) => Ok(Json(shown_hugging_face(&follow)).into_response()),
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
    let follow = change_followed(engine, member, sent).await?;
    Ok(follow.map(|follow| json!(shown_hugging_face(&follow))))
}

async fn change_followed(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Option<Model>, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let (kind, target) = HuggingFaceFollow::target_in(sent)?;

    let this_one = Condition::all()
        .add(Column::Kind.eq(kind))
        .add(Column::Target.eq(target.as_str()));
    let count = || Func::count(Expr::col(Asterisk));
    let counted: Option<(i64, i64)> = Entity::find()
        .select_only()
        .expr_as(count(), "follows")
        .expr_as(count().filter(this_one), "followed")
        .filter(Column::GuildId.eq(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    let (follows, followed) = counted.unwrap_or_default();
    if followed == 0 {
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
    Ok(Some(follow))
}
