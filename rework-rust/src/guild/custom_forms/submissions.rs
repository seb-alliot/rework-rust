//! `GET /custom-forms/{form_id}/submissions`: what members answered to a form.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{Doing, FormInPath, enter};
use base_discord_people::identities;
use base_web::{request::AskedPage, response::Failure};
use base_writing::format::iso_date;
use entities_questionnaires::custom_form_submission::{Column, Entity};
use guild_core::access::InGuild;

/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

#[derive(Serialize)]
pub struct SubmissionsAnswer<'a> {
    pub submissions: Vec<ListedSubmission<'a>>,
    pub total: u64,
    pub limit: u64,
    pub offset: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSubmission<'a> {
    pub id: &'a str,
    pub form_id: &'a str,
    pub guild_id: &'a str,
    pub origin_guild_id: Option<&'a str>,
    pub user_id: Option<&'a str>,
    pub username: Option<&'a str>,
    pub user_tag: Option<&'a str>,
    pub data: &'a Value,
    pub created_at: String,
    pub avatar_url: Option<&'a str>,
}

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
    let submissions: Vec<_> = submissions
        .iter()
        .map(|one| {
            let author = one.user_id.as_deref().unwrap_or_default();
            let (name, picture) = identities::name_and_picture(&known, author);
            ListedSubmission {
                id: &one.id,
                form_id: &one.form_id,
                guild_id: &one.guild_id,
                origin_guild_id: one.origin_guild_id.as_deref(),
                user_id: one.user_id.as_deref(),
                username: name.or(one.username.as_deref()),
                user_tag: one.user_tag.as_deref(),
                data: &one.data,
                created_at: iso_date(&one.created_at),
                avatar_url: picture,
            }
        })
        .collect();
    Ok(Json(SubmissionsAnswer {
        submissions,
        total,
        limit,
        offset,
    })
    .into_response())
}
