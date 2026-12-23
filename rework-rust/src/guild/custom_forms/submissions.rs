//! `GET /custom-forms/{form_id}/submissions`: what members answered to a form.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Doing, FormInPath, enter};
use crate::{
    common::{format::iso_date, request::AskedPage, response::Failure},
    discord::identities,
    entities::custom_form_submission::{Column, Entity},
    guild::access::InGuild,
};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The latest first, a page at a time. An answer keeps the name its author had
/// then: the present one is shown when it is known.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FormInPath { form_id }): Path<FormInPath>,
    Query(asked): Query<AskedPage>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let (limit, offset) = asked.limit_and_offset();

    let of_form = || {
        Entity::find()
            .filter(Column::FormId.eq(form_id.as_str()))
            .filter(Column::GuildId.eq(data_id.as_str()))
    };
    // Those of the same moment keep their order from one page to the next.
    let submissions = of_form()
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(limit)
        .offset(offset)
        .all(db);
    let total = of_form().count(db);
    let (submissions, total) = tokio::try_join!(submissions, total)?;

    let authors = submissions.iter().filter_map(|one| one.user_id.as_deref());
    let authors = identities::once_each(authors.filter(|user_id| !user_id.is_empty()));
    let known = identities::of_members(db, &member.guild_id, &authors, PICTURE).await?;
    let submissions: Vec<Value> = submissions
        .iter()
        .map(|one| {
            let author = one.user_id.as_deref().unwrap_or_default();
            let (name, picture) = identities::shown_of(&known, author);
            json!({
                "id": one.id,
                "formId": one.form_id,
                "guildId": one.guild_id,
                "userId": one.user_id,
                "username": name.or(one.username.as_deref()),
                "userTag": one.user_tag,
                "data": one.data,
                "createdAt": iso_date(&one.created_at),
                "avatarUrl": picture,
            })
        })
        .collect();
    Ok(Json(json!({
        "submissions": submissions,
        "total": total,
        "limit": limit,
        "offset": offset,
    }))
    .into_response())
}
