//! `GET /ranked/members/{user_id}`: where a member stands in the ranking, and
//! how their points moved over a month.
use chrono::{TimeDelta, Utc};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Doing, enter,
    inactivity_decay::day_in,
    ladder::{self, Tier},
    leaderboard::{Named, PICTURE, flames, named},
};
use base_cache as cache;
use base_database::db::now;
use base_discord_people::identities::{self, Identity};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_progression::{
    ranked_config,
    ranked_member::{Column, Entity, Model},
    ranked_rp_log as movement,
};
use guild_core::{access::Own, network::data_server};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

const DAYS_SHOWN: i64 = 30;
const MOST_MOVEMENTS: u64 = 500;
/// The days a streak survives without activity, for a server that never opened
/// the ranking.
const USUAL_GRACE_DAYS: i64 = 1;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

#[derive(Serialize)]
pub struct ProfileAnswer<'a> {
    pub profile: Named<'a, ShownProfile<'a>>,
    pub history: Vec<ListedHistory>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedHistory {
    pub delta: i32,
    pub rp_after: i32,
    pub source: String,
    pub created_at: String,
}

/// `null` for the tiers the member doesn't have.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownProfile<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub rp: i32,
    pub peak_rp: i32,
    pub rank: i64,
    pub total_ranked: i64,
    pub streak_days: i32,
    pub best_streak: i32,
    pub streak_alive: bool,
    pub streak_flames: u8,
    pub streak_freezes: i32,
    pub total_rp_earned: i32,
    pub ladder: &'a [Tier],
    pub tier: &'a Tier,
    pub previous_tier: Option<&'a Tier>,
    pub peak_tier: &'a Tier,
    pub next_tier: Option<&'a Tier>,
    pub percent: i64,
    pub rp_remaining: i64,
}

/// How their points moved, the oldest first.
async fn history(db: &ADb, data_id: &str, user_id: &str) -> Result<Vec<ListedHistory>, DbErr> {
    let movements = movement::Entity::find()
        .select_only()
        .columns([
            movement::Column::Delta,
            movement::Column::RpAfter,
            movement::Column::Source,
            movement::Column::CreatedAt,
        ])
        .filter(movement::Column::GuildId.eq(data_id))
        .filter(movement::Column::UserId.eq(user_id))
        .filter(movement::Column::CreatedAt.gte(now() - TimeDelta::days(DAYS_SHOWN)))
        .order_by_asc(movement::Column::CreatedAt)
        .limit(MOST_MOVEMENTS)
        .into_tuple::<(i32, i32, String, NaiveDateTime)>()
        .all(db)
        .await?;
    Ok(movements
        .into_iter()
        .map(|(delta, after, source, moved_at)| ListedHistory {
            delta,
            rp_after: after,
            source,
            created_at: iso_date(&moved_at),
        })
        .collect())
}

/// How many members have more than `points`, and how many have some.
async fn ahead_and_ranked(db: &ADb, data_id: &str, points: i32) -> Result<(i64, i64), DbErr> {
    let counted = |above: i32| {
        Func::count(Expr::col(Asterisk)).filter(Condition::all().add(Column::Rp.gt(above)))
    };
    let counted = Entity::find()
        .select_only()
        .expr_as(counted(points), "ahead")
        .expr_as(counted(0), "ranked")
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Rp.gt(Ord::min(points, 0)))
        .into_tuple()
        .one(db)
        .await?;
    Ok(counted.unwrap_or_default())
}

/// Whether the streak still runs, the days of grace of the server included.
fn is_streak_alive(settings: Option<&ranked_config::Model>, known: Option<&Model>) -> bool {
    let grace_days = settings.map_or(USUAL_GRACE_DAYS, |settings| {
        i64::from(settings.streak_grace_days)
    });
    let last_active = day_in(known.and_then(|known| known.last_active_date.as_deref()));
    last_active.is_some_and(|day| {
        (Utc::now().date_naive() - day).num_days() <= 1 + Ord::max(0, grace_days)
    })
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();

    let of_member = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id.as_str()))
        .one(db);
    // Someone who can't be named is shown without a name.
    let identity = async {
        let who = identities::of_members(db, &member.guild_id, &[&user_id], PICTURE).await;
        Ok::<HashMap<String, Identity>, DbErr>(who.unwrap_or_default())
    };
    let (settings, known, history, who) = tokio::try_join!(
        cache::ranked::settings(db, data_id),
        of_member,
        history(db, data_id, &user_id),
        identity,
    )?;

    // Someone who never earned a point: the bot adds their line to read it,
    // the answer is the same without it.
    let known = known.as_ref();
    let points = known.map_or(0, |known| known.rp);
    let (ahead, ranked) = ahead_and_ranked(db, data_id, points).await?;

    let tiers = ladder::in_force(settings.as_ref());
    let climb = ladder::place_on_ladder(i64::from(points), &tiers);
    let peak_key = known.and_then(|known| known.peak_tier_key.as_deref());
    let previous_key = known.and_then(|known| known.previous_tier_key.as_deref());
    let peak = ladder::by_key(peak_key, &tiers).unwrap_or(climb.tier);
    let previous = ladder::by_key(previous_key, &tiers);
    let streak_days = known.map_or(0, |known| known.streak_days);
    let profile = ShownProfile {
        guild_id: &member.guild_id,
        user_id: &user_id,
        rp: points,
        peak_rp: known.map_or(0, |known| known.peak_rp),
        rank: ahead + 1,
        total_ranked: ranked,
        streak_days,
        best_streak: known.map_or(0, |known| known.best_streak),
        streak_alive: is_streak_alive(settings.as_ref(), known),
        streak_flames: flames(streak_days),
        streak_freezes: known.map_or(0, |known| known.streak_freezes),
        total_rp_earned: known.map_or(0, |known| known.total_rp_earned),
        ladder: &tiers,
        tier: climb.tier,
        previous_tier: previous,
        peak_tier: peak,
        next_tier: climb.next,
        percent: climb.percent,
        rp_remaining: climb.points_left,
    };
    let profile = named(profile, &user_id, &who);
    Ok(Json(ProfileAnswer { profile, history }).into_response())
}
