//! `GET /recruitment/forms/{form_id}/responses`: what candidates answered.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{Doing, FormInPath, enter, form_of, not_found};
use base_web::{request::AskedPage, response::Failure};
use base_writing::format::IsoDate;
use entities_questionnaires::recruitment_candidature as candidature;
use guild_core::access::InGuild;

#[derive(Serialize)]
pub struct ShownAnswers<'a> {
    pub responses: Vec<ListedAnswer<'a>>,
    pub total: u64,
    pub limit: u64,
    pub offset: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedAnswer<'a> {
    pub id: &'a str,
    pub discord_id: Option<&'a str>,
    pub username: Option<&'a str>,
    pub email: Option<&'a str>,
    pub status: &'a str,
    pub data: &'a Value,
    pub notes: Option<&'a str>,
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
}

/// The latest first, a page at a time.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FormInPath { form_id }): Path<FormInPath>,
    Query(asked): Query<AskedPage>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    if form_of(&data_id, &form_id).count(db).await? == 0 {
        return Err(not_found());
    }
    let (limit, offset) = asked.limit_and_offset();

    let of_form = || {
        candidature::Entity::find()
            .filter(candidature::Column::FormId.eq(form_id.as_str()))
            .filter(candidature::Column::GuildId.eq(data_id.as_str()))
    };
    let answers = of_form()
        .order_by_desc(candidature::Column::CreatedAt)
        .limit(limit)
        .offset(offset)
        .all(db);
    let total = of_form().count(db);
    let (answers, total) = tokio::try_join!(answers, total)?;
    let answers: Vec<_> = answers
        .iter()
        .map(|answer| ListedAnswer {
            id: &answer.id,
            discord_id: answer.discord_id.as_deref(),
            username: answer.username.as_deref(),
            email: answer.email.as_deref(),
            status: answer.status.db_value(),
            data: &answer.data,
            notes: answer.notes.as_deref(),
            created_at: IsoDate(answer.created_at),
            updated_at: IsoDate(answer.updated_at),
        })
        .collect();
    let answer = ShownAnswers {
        responses: answers,
        total,
        limit,
        offset,
    };
    Ok(Json(answer).into_response())
}
