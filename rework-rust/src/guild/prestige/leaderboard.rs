//! `GET /ranked/leaderboard`: the members with the most prestige points, by
//! pages, among all of them or those a search is about.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Doing, enter,
    ladder::{self, Tier},
};
use base_cache as cache;
use base_database::whole_row::whole_row;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::sent_values::number;
use entities_progression::{
    ranked_member::{Column, Entity},
    ranked_season_entry as archived,
};
use guild_core::{
    access::Own,
    leaderboards::{PAGE_SIZE, Page, all_with_identity, members_of, places, searched},
    network::data_server,
};

/// The lines given at once to who asks for a number of them.
const MOST_AT_ONCE: f64 = 100.0;
const USUAL_AT_ONCE: f64 = 25.0;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;
/// The members shown of a closed season.
const ARCHIVED_SHOWN: u64 = 25;

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    search: String,
    page: Option<String>,
    limit: Option<String>,
    offset: Option<String>,
}

/// A member of the ranking: who, their points and their streak.
type Member = (String, i32, i32);

/// The flames shown for a streak, 0 to 5.
pub(super) fn flames(streak_days: i32) -> u8 {
    match streak_days {
        100.. => 5,
        30.. => 4,
        14.. => 3,
        7.. => 2,
        3.. => 1,
        _ => 0,
    }
}

/// A whole number of the address, `usual` when it isn't one.
fn whole_number_or_usual(sent: &str, usual: f64) -> f64 {
    number(Some(&json!(sent))).unwrap_or(usual).floor()
}

fn line(member: &Member, rank: i64, tiers: &[Tier]) -> Value {
    let (user_id, points, streak_days) = member;
    let climb = ladder::place_on_ladder(i64::from(*points), tiers);
    json!({
        "rank": rank,
        "userId": user_id,
        "rp": points,
        "tier": climb.tier.shown(),
        "streakDays": streak_days,
        "flames": flames(*streak_days),
        "percent": climb.percent,
    })
}

/// The members with points, among `user_ids` when there are some.
fn ranked(data_id: &str, user_ids: Option<&[String]>) -> Select<Entity> {
    let ranked = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Rp.gt(0));
    match user_ids {
        Some(user_ids) => ranked.filter(Column::UserId.is_in(user_ids.iter().map(String::as_str))),
        None => ranked,
    }
}

async fn read_lines(
    db: &ADb,
    ranked: Select<Entity>,
    skipped: u64,
    most: u64,
) -> Result<Vec<Member>, DbErr> {
    ranked
        .select_only()
        .columns([Column::UserId, Column::Rp, Column::StreakDays])
        .order_by_desc(Column::Rp)
        .order_by_asc(Column::UserId)
        .offset(skipped)
        .limit(most)
        .into_tuple()
        .all(db)
        .await
}

/// The `most` members after the first `skipped` ones.
pub async fn best(db: &ADb, data_id: &str, skipped: u64, most: u64) -> Result<Vec<Value>, DbErr> {
    let (settings, members) = tokio::try_join!(
        cache::ranked::settings(db, data_id),
        read_lines(db, ranked(data_id, None), skipped, most),
    )?;
    let tiers = ladder::in_force(settings.as_ref());
    Ok(members
        .iter()
        .zip(skipped as i64 + 1..)
        .map(|(member, rank)| line(member, rank, &tiers))
        .collect())
}

/// How a season ended for the ranking, with the tier each one had reached.
pub async fn of_closed_season(
    db: &ADb,
    data_id: &str,
    season_id: &str,
) -> Result<Vec<Value>, DbErr> {
    let entries = archived::Entity::find()
        .filter(archived::Column::GuildId.eq(data_id))
        .filter(archived::Column::SeasonId.eq(season_id))
        .order_by_asc(archived::Column::Rank)
        .limit(ARCHIVED_SHOWN)
        .all(db);
    let (settings, entries) = tokio::join!(cache::ranked::settings(db, data_id), entries);
    // Without its ladder, the season is still shown, without the tiers.
    let tiers = settings.map(|settings| ladder::in_force(settings.as_ref()));
    let tiers = tiers.unwrap_or_default();
    Ok(entries?
        .iter()
        .map(|entry| {
            let tier = ladder::by_key(Some(&entry.tier_key), &tiers);
            let mut shown = whole_row(entry);
            shown["tier"] = json!(tier.map(Tier::shown));
            shown
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardReadAnswer {
    pub rows: Vec<Value>,
    pub total: u64,
    pub page: u64,
    pub page_count: u64,
    pub search_limited: bool,
}

#[derive(Serialize)]
pub struct ServerLeaderboardAnswer {
    pub leaderboard: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    // Asked by number of lines, as the bot's widgets do.
    if asked.page.is_none()
        && asked.search.trim().is_empty()
        && let Some(limit) = &asked.limit
    {
        let most = whole_number_or_usual(limit, USUAL_AT_ONCE).clamp(1.0, MOST_AT_ONCE) as u64;
        let skipped = asked
            .offset
            .as_deref()
            .map_or(0.0, |sent| whole_number_or_usual(sent, 0.0));
        let lines = best(db, &data_id, skipped.max(0.0) as u64, most).await?;
        let lines = named(db, guild_id, lines).await;
        return Ok(Json(ServerLeaderboardAnswer { leaderboard: lines }).into_response());
    }

    let searched = searched(db, &data_id, &asked.search).await?;
    let among = searched.as_ref().map(|found| found.user_ids.as_slice());
    let total = ranked(&data_id, among).count(db).await?;
    let page = Page::of(asked.page.as_deref(), total);
    let (settings, members) = tokio::try_join!(
        cache::ranked::settings(db, &data_id),
        read_lines(db, ranked(&data_id, among), page.skipped(), PAGE_SIZE),
    )?;
    let tiers = ladder::in_force(settings.as_ref());
    // A search doesn't change where a member stands on the server.
    let ranks: Vec<i64> = if searched.is_some() {
        let points: Vec<i32> = members.iter().map(|(_, points, _)| *points).collect();
        let places = places(db, ranked(&data_id, None), Column::Rp, &points).await?;
        points
            .iter()
            .map(|points| places.get(points).copied().unwrap_or(1))
            .collect()
    } else {
        (page.skipped() as i64 + 1..).take(members.len()).collect()
    };
    let lines = members
        .iter()
        .zip(ranks)
        .map(|(member, rank)| line(member, rank, &tiers))
        .collect();
    Ok(Json(LeaderboardReadAnswer {
        rows: named(db, guild_id, lines).await,
        total,
        page: page.number,
        page_count: page.count,
        search_limited: searched.is_some_and(|found| found.is_limited),
    })
    .into_response())
}

/// The lines with the names of their members; without them when they can't be
/// read.
pub(super) async fn named(db: &ADb, guild_id: &str, lines: Vec<Value>) -> Vec<Value> {
    let known = identities::of_members(db, guild_id, &members_of(&lines), PICTURE).await;
    all_with_identity(lines, &known.unwrap_or_default())
}
