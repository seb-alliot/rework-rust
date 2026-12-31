//! `/api/dashboard/guilds/{guild_id}/satisfaction`: what the members think of
//! the support once their ticket is closed, overall, by staff member, over
//! time and one review after the other.
mod one_staff_member;
mod reader;
mod reviews;
mod trend;

use runique::prelude::{Serialize, *};

use base_discord_people::identities::once_each;
use base_web::response::Failure;
use entities_support::ticket_satisfaction::{Column, Entity};
use guild_core::access::InGuild;
use reader::{
    People, Reader, Review, ReviewWithStaff, ShownPerson, ShownReview, enter, people, shown_person,
};
use reviews::COMMENTS_EACH;

pub use one_staff_member::read_of_staff;
pub use reader::name_of;
pub use reviews::read_reviews;
pub use trend::read_trend;

/// The reviews listed on the page of all of them.
const RECENT: u64 = 50;

/// The comments read to show `COMMENTS_EACH` under each staff member.
const COMMENTS_READ: u64 = 300;

const MOST_COUNTED: u64 = 50_000;

/// The mean of `count` ratings that add up to `sum`, `None` without any.
fn mean(sum: i64, count: i64) -> Option<f64> {
    (count > 0).then_some(sum as f64 / count as f64)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalAnswer<'a> {
    pub global: GlobalSatisfaction<'a>,
    pub by_staff: Vec<ShownSatisfaction<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSatisfaction<'a> {
    pub average_rating: f64,
    pub total_responses: i64,
    pub distribution: Vec<ListedDistribution>,
    pub recent: Vec<ReviewWithStaff<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSatisfaction<'a> {
    pub staff_id: &'a str,
    pub staff: Option<ShownPerson<'a>>,
    pub average_rating: f64,
    pub total_responses: i64,
    pub comment_count: i64,
    pub recent_comments: Vec<ShownReview<'a>>,
}

#[derive(Serialize)]
pub struct ListedDistribution {
    pub rating: i32,
    pub count: i64,
}

/// A staff member with the sum of their ratings, how many there are, and how many have a
/// comment.
type Rated = (String, i64, i64, i64);

fn average((_, sum, count, _): &Rated) -> f64 {
    mean(*sum, *count).unwrap_or(0.0)
}

/// The latest comments about each staff member.
fn latest_comments(commented: &[Review]) -> HashMap<&str, Vec<&Review>> {
    let mut comments: HashMap<&str, Vec<&Review>> = HashMap::new();
    for review in commented {
        if let Some(staff_id) = review.staff_id.as_deref() {
            let shown = comments.entry(staff_id).or_default();
            if shown.len() < COMMENTS_EACH {
                shown.push(review);
            }
        }
    }
    comments
}

fn shown_staff<'a>(
    rated: &'a Rated,
    comments: &HashMap<&str, Vec<&'a Review>>,
    reader: &Reader,
    people: &'a People,
) -> ShownSatisfaction<'a> {
    let (staff_id, _, count, commented) = rated;
    let of_member = comments.get(staff_id.as_str()).into_iter().flatten();
    ShownSatisfaction {
        staff_id,
        staff: shown_person(people, staff_id),
        average_rating: average(rated),
        total_responses: *count,
        comment_count: *commented,
        recent_comments: of_member
            .map(|review| reader.shown(review, people))
            .collect(),
    }
}

/// `GET /satisfaction`: every rating, the latest reviews, and how each staff
/// member is rated, the best first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let reader = enter(db, &member).await?;
    let of_server = || search!(Entity => GuildId eq reader.data_id.as_str()).into_select();

    let by_rating = of_server()
        .select_only()
        .column(Column::Rating)
        .column_as(Column::Id.count(), "reviews")
        .group_by(Column::Rating)
        .order_by_asc(Column::Rating)
        .into_tuple::<(i32, i64)>()
        .all(db);
    let recent = of_server()
        .order_by_desc(Column::CreatedAt)
        .limit(RECENT)
        .into_partial_model::<Review>()
        .all(db);
    let by_staff = of_server()
        .select_only()
        .column(Column::StaffId)
        .column_as(Column::Rating.sum(), "sum")
        .column_as(Column::Id.count(), "reviews")
        .column_as(Column::Comment.count(), "comments")
        .filter(Column::StaffId.is_not_null())
        .group_by(Column::StaffId)
        .into_tuple::<Rated>()
        .all(db);
    let commented = of_server()
        .filter(Column::StaffId.is_not_null())
        .filter(Column::Comment.is_not_null())
        .order_by_desc(Column::CreatedAt)
        .limit(COMMENTS_READ)
        .into_partial_model::<Review>()
        .all(db);
    let (by_rating, recent, mut by_staff, commented) =
        tokio::try_join!(by_rating, recent, by_staff, commented)?;

    let total: i64 = by_rating.iter().map(|(_, count)| count).sum();
    let sum: i64 = by_rating
        .iter()
        .map(|(rating, count)| i64::from(*rating) * count)
        .sum();
    by_staff.sort_by(|one, other| {
        let by_rating = average(other).total_cmp(&average(one));
        by_rating.then_with(|| one.0.cmp(&other.0))
    });
    let comments = latest_comments(&commented);
    let shown_comments = comments.values().flatten().copied();
    let mut concerned: Vec<&str> = by_staff.iter().map(|(id, ..)| id.as_str()).collect();
    for review in recent.iter().chain(shown_comments) {
        concerned.push(&review.user_id);
        concerned.extend(review.staff_id.as_deref());
    }
    let people = people(db, &reader.guild_id, &once_each(concerned)).await?;

    let distribution: Vec<_> = by_rating
        .iter()
        .map(|(rating, count)| ListedDistribution {
            rating: *rating,
            count: *count,
        })
        .collect();
    let recent = recent
        .iter()
        .map(|review| reader.shown_with_staff(review, &people))
        .collect();
    let by_staff = by_staff
        .iter()
        .map(|rated| shown_staff(rated, &comments, &reader, &people))
        .collect();
    Ok(Json(GlobalAnswer {
        global: GlobalSatisfaction {
            average_rating: mean(sum, total).unwrap_or(0.0),
            total_responses: total,
            distribution,
            recent,
        },
        by_staff,
    })
    .into_response())
}

/// The number `sent` as JavaScript's `Number` reads it: nothing is zero.
fn number(sent: &str) -> Option<f64> {
    let sent = sent.trim();
    if sent.is_empty() {
        return Some(0.0);
    }
    sent.parse().ok().filter(|number: &f64| number.is_finite())
}
