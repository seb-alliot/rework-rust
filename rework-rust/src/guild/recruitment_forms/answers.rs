//! `GET /recruitment/forms/{form_id}/responses`: what candidates answered.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Doing, FormInPath, enter, form_of};
use crate::{
    common::{format::iso_date, request::AskedPage, response::Failure},
    entities::recruitment_candidature as candidature,
    guild::access::InGuild,
};

/// The latest first, a page at a time.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FormInPath { form_id }): Path<FormInPath>,
    Query(asked): Query<AskedPage>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let form = form_of(db, &data_id, &form_id).await?;
    let (limit, offset) = asked.limit_and_offset();

    let of_form = || {
        candidature::Entity::find()
            .filter(candidature::Column::FormId.eq(form.id.as_str()))
            .filter(candidature::Column::GuildId.eq(data_id.as_str()))
    };
    let answers = of_form()
        .order_by_desc(candidature::Column::CreatedAt)
        .limit(limit)
        .offset(offset)
        .all(db);
    let total = of_form().count(db);
    let (answers, total) = tokio::try_join!(answers, total)?;
    let answers: Vec<Value> = answers
        .iter()
        .map(|answer| {
            json!({
                "id": answer.id,
                "discordId": answer.discord_id,
                "username": answer.username,
                "email": answer.email,
                "status": answer.status.db_value(),
                "data": answer.data,
                "notes": answer.notes,
                "createdAt": iso_date(&answer.created_at),
                "updatedAt": iso_date(&answer.updated_at),
            })
        })
        .collect();
    let answer = json!({ "responses": answers, "total": total, "limit": limit, "offset": offset });
    Ok(Json(answer).into_response())
}
