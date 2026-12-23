//! `GET /recruitment/forms/{form_id}/responses`: what candidates answered.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Doing, FormInPath, enter, form_of};
use crate::{
    common::{format::iso_date, request::non_empty, response::Failure},
    entities::recruitment_candidature as candidature,
    guild::access::InGuild,
};

const USUAL_PAGE: f64 = 100.0;
const LONGEST_PAGE: f64 = 250.0;

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    limit: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    offset: Option<String>,
}

/// The latest first, a page at a time.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FormInPath { form_id }): Path<FormInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let form = form_of(db, &data_id, &form_id).await?;
    let limit = number_in(asked.limit.as_deref())
        .unwrap_or(USUAL_PAGE)
        .clamp(1.0, LONGEST_PAGE) as u64;
    let offset = number_in(asked.offset.as_deref()).unwrap_or(0.0).max(0.0) as u64;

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

/// The whole number written in `text`; `None` for 0 and for what isn't one,
/// which the usual value then replaces.
fn number_in(text: Option<&str>) -> Option<f64> {
    let number = text?.trim().parse::<f64>().ok()?.trunc();
    (number.is_finite() && number != 0.0).then_some(number)
}
