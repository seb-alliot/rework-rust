//! `/api/dashboard/guilds/{guild_id}/satisfaction`: what the members think of
//! the support once their ticket is closed, overall, by staff member, over
//! time and one review after the other.
use std::collections::BTreeMap;

use runique::prelude::serde_json::{Value, json};
use runique::{
    db::sql_dialect::like_pattern, prelude::*, tokio::task::JoinSet, translation::t,
    utils::aliases::ADb,
};
use sea_orm::{Condition, DerivePartialModel};

use super::TICKETS;
use crate::{
    common::{db::now, format::iso_date, response::Failure, sent_values::cut},
    discord::{
        identities::{account_avatar, most_asked, once_each},
        present_members::usual_picture,
        server,
    },
    entities::{
        guild, member_profile as profile, staff_member as staff,
        ticket_satisfaction::{Column, Entity},
    },
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

/// The reviews listed on the page of all of them.
const RECENT: u64 = 50;
/// The comments read to show `COMMENTS_EACH` under each staff member.
const COMMENTS_READ: u64 = 300;
const COMMENTS_EACH: usize = 3;
const USUAL_PAGE: f64 = 20.0;
const LONGEST_SEARCH: usize = 100;
const MOST_COUNTED: u64 = 50_000;
/// The width discord.js asks for when none is given.
const PICTURE: u16 = 128;

/// How the reader sees the reviews.
struct Reader {
    data_id: String,
    /// The server hides who wrote them in the channel it publishes them in,
    /// and this reader has that channel only.
    without_authors: bool,
}

/// Lets in who has the section of the tickets, or sees the channel the reviews
/// are published in.
async fn enter(db: &ADb, member: &InGuild) -> Result<Reader, Failure> {
    let guild_id = member.guild_id.as_str();
    let sections = Sections::of_any_module(db, member).await?;
    let mut without_authors = false;
    if !member.access.can_manage_settings() && !sections.rights(TICKETS).can_view {
        let published: Option<(Option<String>, bool)> = guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::TicketSatisfactionLogChannelId,
                guild::Column::TicketSatisfactionLogAnonymous,
            ])
            .into_tuple()
            .one(db)
            .await?;
        let (channel_id, is_anonymous) = published.unwrap_or_default();
        let (server, me) = tokio::try_join!(
            server::server(guild_id),
            server::member(guild_id, &member.session.user_id)
        )?;
        let is_shown = match (&*server, &*me, channel_id) {
            (Some(server), Some(me), Some(channel_id)) => server.shows(&channel_id, me),
            _ => false,
        };
        if !is_shown {
            return Err(sections::closed(TICKETS));
        }
        without_authors = is_anonymous;
    }
    Ok(Reader {
        data_id: data_server(db, guild_id).await,
        without_authors,
    })
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Review {
    rating: i32,
    staff_id: Option<String>,
    user_id: String,
    comment: Option<String>,
    created_at: NaiveDateTime,
    ticket_id: String,
}

struct Person {
    username: Option<String>,
    shown_name: String,
    picture: Option<String>,
}

type People = HashMap<String, Person>;

fn shown_person(people: &People, user_id: &str) -> Value {
    people.get(user_id).map_or(Value::Null, |person| {
        json!({
            "userId": user_id,
            "username": person.username,
            "displayName": person.shown_name,
            "avatarUrl": person.picture,
        })
    })
}

impl Reader {
    /// A review with who wrote it, unless this reader isn't told.
    fn shown(&self, review: &Review, people: &People) -> Value {
        let mut shown = json!({
            "rating": review.rating,
            "staffId": review.staff_id,
            "userId": review.user_id,
            "comment": review.comment,
            "createdAt": iso_date(&review.created_at),
            "ticketId": review.ticket_id,
            "user": shown_person(people, &review.user_id),
        });
        if self.without_authors {
            shown["userId"] = Value::Null;
            shown["user"] = Value::Null;
        }
        shown
    }

    /// The same with who handled the ticket.
    fn shown_with_staff(&self, review: &Review, people: &People) -> Value {
        let mut shown = self.shown(review, people);
        let staff = review.staff_id.as_deref();
        shown["staff"] = staff.map_or(Value::Null, |id| shown_person(people, id));
        shown
    }
}

/// The name, the account, its former form, the global name and the picture.
type Written = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// Who `user_ids` are: their profile, else their staff file, else Discord for
/// a few of those neither knows.
async fn people(db: &ADb, data_id: &str, user_ids: &[&str]) -> Result<People, DbErr> {
    let user_ids: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !id.is_empty())
        .collect();
    if user_ids.is_empty() {
        return Ok(People::new());
    }
    let profiles = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::DisplayName,
            profile::Column::GlobalName,
            profile::Column::Username,
            profile::Column::UserTag,
            profile::Column::AvatarUrl,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple::<Written>()
        .all(db);
    let files = staff::Entity::find()
        .select_only()
        .columns([
            staff::Column::UserId,
            staff::Column::DisplayName,
            staff::Column::Username,
            staff::Column::UserTag,
            staff::Column::AvatarUrl,
        ])
        .filter(staff::Column::GuildId.eq(data_id))
        .filter(staff::Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple::<(
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        )>()
        .all(db);
    let (profiles, files) = tokio::try_join!(profiles, files)?;

    let files = files
        .into_iter()
        .map(|(id, shown, name, tag, picture)| (id, shown, None, name, tag, picture));
    let mut people = People::new();
    // The profile comes last: it wins over the staff file.
    for (id, shown, global, username, tag, picture) in files.chain(profiles) {
        let names = [&shown, &global, &username, &tag];
        let name = names.into_iter().flatten().find(|name| !name.is_empty());
        let shown_name = name.cloned().unwrap_or_else(|| format!("Utilisateur {id}"));
        let picture = picture.filter(|address| !address.is_empty());
        let person = Person {
            username: username.or(tag),
            shown_name,
            picture: Some(picture.unwrap_or_else(|| usual_picture(&id))),
        };
        people.insert(id, person);
    }

    let mut asked = JoinSet::new();
    let unknown = user_ids.iter().filter(|id| !people.contains_key(**id));
    for id in unknown.take(most_asked()) {
        let id = (*id).to_owned();
        asked.spawn(async move { server::ask_user(&id).await });
    }
    while let Some(answer) = asked.join_next().await {
        let Ok(Ok(Some(user))) = answer else {
            continue;
        };
        let picture = account_avatar(&user, PICTURE);
        let global = user.global_name.clone().filter(|name| !name.is_empty());
        let person = Person {
            username: Some(user.username.clone()),
            shown_name: global.unwrap_or(user.username),
            picture: Some(picture.unwrap_or_else(|| usual_picture(&user.id))),
        };
        people.insert(user.id, person);
    }
    for id in user_ids {
        people.entry(id.to_owned()).or_insert_with(|| Person {
            username: None,
            shown_name: format!("Utilisateur {id}"),
            picture: None,
        });
    }
    Ok(people)
}

/// The mean of `count` ratings that add up to `sum`, `None` without any.
fn mean(sum: i64, count: i64) -> Option<f64> {
    (count > 0).then(|| sum as f64 / count as f64)
}

/// `GET /satisfaction`: every rating, the latest reviews, and how each staff
/// member is rated, the best first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let reader = enter(db, &member).await?;
    let of_server = || Entity::find().filter(Column::GuildId.eq(reader.data_id.as_str()));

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
        .into_tuple::<(String, i64, i64, i64)>()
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
    let average = |(_, sum, count, _): &(String, i64, i64, i64)| mean(*sum, *count).unwrap_or(0.0);
    by_staff.sort_by(|one, other| {
        let by_rating = average(other).total_cmp(&average(one));
        by_rating.then_with(|| one.0.cmp(&other.0))
    });
    let mut comments: HashMap<&str, Vec<&Review>> = HashMap::new();
    for review in &commented {
        if let Some(staff_id) = review.staff_id.as_deref() {
            let shown = comments.entry(staff_id).or_default();
            if shown.len() < COMMENTS_EACH {
                shown.push(review);
            }
        }
    }

    let shown_comments = comments.values().flatten().copied();
    let mut concerned: Vec<&str> = by_staff.iter().map(|(id, ..)| id.as_str()).collect();
    for review in recent.iter().chain(shown_comments) {
        concerned.push(&review.user_id);
        concerned.extend(review.staff_id.as_deref());
    }
    let people = people(db, &reader.data_id, &once_each(concerned)).await?;

    let distribution: Vec<Value> = by_rating
        .iter()
        .map(|(rating, count)| json!({ "rating": rating, "count": count }))
        .collect();
    let recent: Vec<Value> = recent
        .iter()
        .map(|review| reader.shown_with_staff(review, &people))
        .collect();
    let by_staff: Vec<Value> = by_staff
        .iter()
        .map(|rated| {
            let (staff_id, _, count, commented) = rated;
            let of_member = comments.get(staff_id.as_str()).into_iter().flatten();
            let latest: Vec<Value> = of_member
                .map(|review| reader.shown(review, &people))
                .collect();
            json!({
                "staffId": staff_id,
                "staff": shown_person(&people, staff_id),
                "averageRating": average(rated),
                "totalResponses": count,
                "commentCount": commented,
                "recentComments": latest,
            })
        })
        .collect();
    Ok(Json(json!({
        "global": {
            "averageRating": mean(sum, total).unwrap_or(0.0),
            "totalResponses": total,
            "distribution": distribution,
            "recent": recent,
        },
        "byStaff": by_staff,
    }))
    .into_response())
}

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

/// The number `sent` as JavaScript's `Number` reads it: nothing is zero.
fn number(sent: &str) -> Option<f64> {
    let sent = sent.trim();
    if sent.is_empty() {
        return Some(0.0);
    }
    sent.parse().ok().filter(|number: &f64| number.is_finite())
}

impl Asked {
    /// Where the page starts, and how many reviews it has.
    fn page(&self, most: f64) -> (u64, u64) {
        let offset = self.offset.as_deref().and_then(number).unwrap_or(0.0);
        let limit = self.limit.as_deref().map_or(Some(USUAL_PAGE), number);
        let limit = limit.unwrap_or(USUAL_PAGE).trunc().clamp(1.0, most);
        let offset = offset.trunc().clamp(0.0, f64::from(u32::MAX));
        (offset as u64, limit as u64)
    }

    fn with_comments_only(&self) -> bool {
        self.comments_only == "true"
    }
}

fn check_staff_id(id: &str) -> Result<(), Failure> {
    if (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(());
    }
    let why = t("api.staff_id_invalid");
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// A page of reviews, with how many there are in all.
fn page_of(reviews: Vec<Value>, total: u64, (offset, limit): (u64, u64)) -> Response {
    let has_more = offset + (reviews.len() as u64) < total;
    Json(json!({
        "reviews": reviews,
        "total": total,
        "limit": limit,
        "offset": offset,
        "hasMore": has_more,
    }))
    .into_response()
}

#[derive(Deserialize)]
pub struct StaffInPath {
    staff_id: String,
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
    let people = people(db, &reader.data_id, &authors).await?;
    let reviews = reviews
        .iter()
        .map(|review| reader.shown(review, &people))
        .collect();
    Ok(page_of(reviews, total, page))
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
        let since = chrono::TimeDelta::try_milliseconds((days * DAY_MILLISECONDS) as i64)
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
    let search = cut(asked.q.trim(), LONGEST_SEARCH);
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
    let people = people(db, &reader.data_id, &once_each(concerned)).await?;
    let reviews = reviews
        .iter()
        .map(|review| reader.shown_with_staff(review, &people))
        .collect();
    Ok(page_of(reviews, total, page))
}

/// What was received in a day, or in several.
#[derive(Clone, Copy, Default)]
struct Received {
    count: i64,
    sum: i64,
    comments: i64,
}

/// The days from `start`, one after the other, then all together.
fn curve(
    days: &BTreeMap<NaiveDate, Received>,
    start: NaiveDate,
    length: usize,
) -> (Vec<Value>, Value) {
    let mut all = Received::default();
    let each = start
        .iter_days()
        .take(length)
        .map(|day| {
            let received = days.get(&day).copied().unwrap_or_default();
            all.count += received.count;
            all.sum += received.sum;
            all.comments += received.comments;
            json!({
                "date": day.format("%Y-%m-%d").to_string(),
                "count": received.count,
                "average": mean(received.sum, received.count),
                "comments": received.comments,
            })
        })
        .collect();
    let summary = json!({
        "count": all.count,
        "average": mean(all.sum, all.count),
        "comments": all.comments,
    });
    (each, summary)
}

/// `GET /satisfaction/trend?days=`: the ratings by UTC day, beside those of as
/// many days before.
pub async fn read_trend(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    const USUAL_DAYS: f64 = 30.0;

    let db = &engine.db;
    let reader = enter(db, &member).await?;
    let days = number(&asked.days).map(f64::trunc);
    let days = days.filter(|days| *days != 0.0).unwrap_or(USUAL_DAYS);
    let days = days.clamp(7.0, 365.0) as u64;
    let back = |days: u64| {
        let today = now().date();
        today
            .checked_sub_days(chrono::Days::new(days))
            .unwrap_or(today)
    };
    let (start, start_before) = (back(days - 1), back(2 * days - 1));

    let ratings: Vec<(i32, NaiveDateTime, bool)> = Entity::find()
        .select_only()
        .columns([Column::Rating, Column::CreatedAt])
        .column_as(Column::Comment.is_not_null(), "has_comment")
        .filter(Column::GuildId.eq(reader.data_id.as_str()))
        .filter(Column::CreatedAt.gte(start_before.and_time(chrono::NaiveTime::MIN)))
        .limit(MOST_COUNTED)
        .into_tuple()
        .all(db)
        .await?;
    let mut by_day: BTreeMap<NaiveDate, Received> = BTreeMap::new();
    for (rating, at, has_comment) in ratings {
        let received = by_day.entry(at.date()).or_default();
        received.count += 1;
        received.sum += i64::from(rating);
        received.comments += i64::from(has_comment);
    }
    let length = days as usize;
    let (current, summary) = curve(&by_day, start, length);
    let (previous, summary_before) = curve(&by_day, start_before, length);
    Ok(Json(json!({
        "days": days,
        "current": current,
        "previous": previous,
        "summary": { "current": summary, "previous": summary_before },
    }))
    .into_response())
}
