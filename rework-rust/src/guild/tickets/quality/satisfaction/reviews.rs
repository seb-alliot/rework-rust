//! The reviews left, searched and filtered.
use runique::sea_orm::Condition;
use runique::{
    db::sql_dialect::like_pattern,
    prelude::{Serialize, *},
};

use super::{
    number,
    one_staff_member::check_staff_id,
    reader::{Review, enter, people},
};
use base_database::db::now;
use base_discord_people::identities::once_each;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_support::ticket_satisfaction::{Column, Entity};
use guild_core::access::InGuild;

pub(super) const COMMENTS_EACH: usize = 3;

const USUAL_PAGE: f64 = 20.0;

const LONGEST_SEARCH: usize = 100;

/// What the lists of reviews are asked with; what isn't one of these numbers
/// reads as none.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    pub limit: Option<String>,
    pub offset: Option<String>,
    pub days: String,
    pub rating: String,
    pub staff_id: String,
    pub comments_only: String,
    pub q: String,
    pub sort: String,
}

impl Asked {
    /// Where the page starts, and how many reviews it has.
    pub(super) fn page(&self, most: f64) -> (u64, u64) {
        let offset = self.offset.as_deref().and_then(number).unwrap_or(0.0);
        let limit = self.limit.as_deref().map_or(Some(USUAL_PAGE), number);
        let limit = limit.unwrap_or(USUAL_PAGE).trunc().clamp(1.0, most);
        let offset = offset.trunc().clamp(0.0, f64::from(u32::MAX));
        (offset as u64, limit as u64)
    }

    pub(super) fn with_comments_only(&self) -> bool {
        self.comments_only == "true"
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewsPage<T> {
    reviews: Vec<T>,
    total: u64,
    limit: u64,
    offset: u64,
    has_more: bool,
}

/// A page of reviews, with how many there are in all.
pub(super) fn page_of<T: Serialize>(
    reviews: Vec<T>,
    total: u64,
    (offset, limit): (u64, u64),
) -> Response {
    let has_more = offset + (reviews.len() as u64) < total;
    Json(ReviewsPage {
        reviews,
        total,
        limit,
        offset,
        has_more,
    })
    .into_response()
}

/// `GET /satisfaction/reviews`: all of them, filtered, searched and sorted.
pub async fn read_reviews(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    const MOST: f64 = 50.0;
    const DAY_MILLISECONDS: f64 = 86_400_000.0;

    let db = &engine.db;
    let reader = enter(db, &member).await?;
    let page = asked.page(MOST);
    let mut wanted = Condition::all().add(Column::GuildId.eq(reader.data_id.as_str()));
    if !asked.staff_id.is_empty() {
        check_staff_id(&asked.staff_id)?;
        wanted = wanted.add(Column::StaffId.eq(asked.staff_id.as_str()));
    }
    if let Some(days) = number(&asked.days).filter(|days| *days > 0.0) {
        // Too far back is every review.
        let since = runique::chrono::TimeDelta::try_milliseconds((days * DAY_MILLISECONDS) as i64)
            .and_then(|length| now().checked_sub_signed(length));
        if let Some(since) = since {
            wanted = wanted.add(Column::CreatedAt.gte(since));
        }
    }
    if let Some(rating) = number(&asked.rating).filter(|rating| (1.0..=5.0).contains(rating)) {
        wanted = wanted.add(Column::Rating.eq(rating as i32));
    }
    if asked.with_comments_only() {
        wanted = wanted.add(Column::Comment.is_not_null());
    }
    let search = cut_text(asked.q.trim(), LONGEST_SEARCH);
    if !search.is_empty() {
        wanted = wanted.add(
            Condition::any()
                .add(Column::Comment.ilike(like_pattern("%", search, "%")))
                .add(Column::UserId.eq(search)),
        );
    }

    let found = Entity::find().filter(wanted.clone());
    let sorted = match asked.sort.as_str() {
        "oldest" => found.order_by_asc(Column::CreatedAt),
        "rating_desc" => found
            .order_by_desc(Column::Rating)
            .order_by_desc(Column::CreatedAt),
        "rating_asc" => found
            .order_by_asc(Column::Rating)
            .order_by_desc(Column::CreatedAt),
        _ => found.order_by_desc(Column::CreatedAt),
    };
    let (reviews, total) = tokio::try_join!(
        sorted
            .offset(page.0)
            .limit(page.1)
            .into_partial_model::<Review>()
            .all(db),
        Entity::find().filter(wanted).count(db),
    )?;
    let mut concerned: Vec<&str> = Vec::new();
    for review in &reviews {
        concerned.push(&review.user_id);
        concerned.extend(review.staff_id.as_deref());
    }
    let people = people(db, &reader.guild_id, &once_each(concerned)).await?;
    let reviews = reviews
        .iter()
        .map(|review| reader.shown_with_staff(review, &people))
        .collect();
    Ok(page_of(reviews, total, page))
}
