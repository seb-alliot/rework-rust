//! `POST /social-follows/huggingface`: follows a repository or an author, or changes the
//! settings of one already followed.
use runique::sea_orm::{
    Condition,
    sea_query::{Asterisk, Func},
};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Service, enter, hugging_face_hub, record_write, shown_hugging_face};
use crate::formulaires::HuggingFaceFollow;
use base_database::db::create_or_change;
use base_web::{request::JsonBody, response::Failure};
use entities_channels::hugging_face_follow::{ActiveModel, Column, Entity};
use guild_core::access::Own;

const MOST_FOLLOWS: i64 = 25;

pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, |rights| rights.can_configure).await?;
    let guild_id = member.guild_id.as_str();
    let (kind, target) = HuggingFaceFollow::target_in(&sent)?;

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
        if !hugging_face_hub::is_public(kind, &target).await {
            let why = t("api.hugging_face_target_not_found");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
    }

    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        kind: Set(kind.to_string()),
        target: Set(target),
        ..HuggingFaceFollow::alerts_in(&sent)?
    };
    let key = [Column::GuildId, Column::Kind, Column::Target];
    let follow = create_or_change(db, row, &key).await?;

    let details = format!(
        "Suivi Hugging Face {} \"{}\" ajouté/mis à jour.",
        follow.kind, follow.target
    );
    record_write(&engine, &member, Service::HuggingFace, "Follow", &details).await;
    Ok(Json(shown_hugging_face(&follow)).into_response())
}
