//! What is thought of one member of the staff.
use runique::sea_orm::Condition;
use runique::{prelude::*, translation::t};

use super::{
    reader::{Review, enter, people},
    reviews::{Asked, page_of},
};
use base_discord_people::identities::once_each;
use base_web::response::Failure;
use entities_support::ticket_satisfaction::{Column, Entity};
use guild_core::access::InGuild;

pub(super) fn check_staff_id(id: &str) -> Result<(), Failure> {
    if (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(());
    }
    let why = t("api.staff_id_invalid");
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

#[derive(Deserialize)]
pub struct StaffInPath {
    pub(super) staff_id: String,
}

/// `GET /satisfaction/staff/{staff_id}/reviews`: those of one staff member,
/// the latest first.
pub async fn read_of_staff(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(StaffInPath { staff_id }): Path<StaffInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    const MOST: f64 = 100.0;

    let db = &engine.db;
    let reader = enter(db, &member).await?;
    check_staff_id(&staff_id)?;
    let page = asked.page(MOST);
    let mut wanted = Condition::all()
        .add(Column::GuildId.eq(reader.data_id.as_str()))
        .add(Column::StaffId.eq(staff_id));
    if asked.with_comments_only() {
        wanted = wanted.add(Column::Comment.is_not_null());
    }
    let (reviews, total) = tokio::try_join!(
        Entity::find()
            .filter(wanted.clone())
            .order_by_desc(Column::CreatedAt)
            .offset(page.0)
            .limit(page.1)
            .into_partial_model::<Review>()
            .all(db),
        Entity::find().filter(wanted).count(db),
    )?;
    let authors = once_each(reviews.iter().map(|review| review.user_id.as_str()));
    let people = people(db, &reader.guild_id, &authors).await?;
    let reviews = reviews
        .iter()
        .map(|review| reader.shown(review, &people))
        .collect();
    Ok(page_of(reviews, total, page))
}
