//! `GET /ranked/members/{user_id}`: where a member stands in the ranking, and
//! how their points moved over a month.
use chrono::{TimeDelta, Utc};
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    Doing, enter,
    inactivity_decay::day_in,
    ladder::{self, Tier},
    leaderboard::{flames, named},
};
use base_cache as cache;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_progression::{
    ranked_member::{Column, Entity},
    ranked_rp_log as movement,
};
use guild_core::{access::Own, network::data_server};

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
pub struct ProfileAnswer {
    pub profile: Option<Value>,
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
    let movements = movement::Entity::find()
        .select_only()
        .columns([
            movement::Column::Delta,
            movement::Column::RpAfter,
            movement::Column::Source,
            movement::Column::CreatedAt,
        ])
        .filter(movement::Column::GuildId.eq(data_id))
        .filter(movement::Column::UserId.eq(user_id.as_str()))
        .filter(movement::Column::CreatedAt.gte(now() - TimeDelta::days(DAYS_SHOWN)))
        .order_by_asc(movement::Column::CreatedAt)
        .limit(MOST_MOVEMENTS)
        .into_tuple::<(i32, i32, String, NaiveDateTime)>()
        .all(db);
    let (settings, known, movements) =
        tokio::try_join!(cache::ranked::settings(db, data_id), of_member, movements)?;

    // Someone who never earned a point: the bot adds their line to read it,
    // the answer is the same without it.
    let known = known.as_ref();
    let points = known.map_or(0, |known| known.rp);
    let ranked = || Entity::find().filter(Column::GuildId.eq(data_id));
    let (ahead, ranked) = tokio::try_join!(
        ranked().filter(Column::Rp.gt(points)).count(db),
        ranked().filter(Column::Rp.gt(0)).count(db),
    )?;

    let tiers = ladder::in_force(settings.as_ref());
    let climb = ladder::place_on_ladder(i64::from(points), &tiers);
    let peak_key = known.and_then(|known| known.peak_tier_key.as_deref());
    let previous_key = known.and_then(|known| known.previous_tier_key.as_deref());
    let peak = ladder::by_key(peak_key, &tiers).unwrap_or(climb.tier);
    let previous = ladder::by_key(previous_key, &tiers);
    let streak_days = known.map_or(0, |known| known.streak_days);
    let grace_days = settings.as_ref().map_or(USUAL_GRACE_DAYS, |settings| {
        i64::from(settings.streak_grace_days)
    });
    let last_active = day_in(known.and_then(|known| known.last_active_date.as_deref()));
    let is_alive = last_active.is_some_and(|day| {
        (Utc::now().date_naive() - day).num_days() <= 1 + Ord::max(0, grace_days)
    });

    let profile = json!({
        "guildId": member.guild_id,
        "userId": user_id,
        "rp": points,
        "peakRp": known.map_or(0, |known| known.peak_rp),
        "rank": ahead + 1,
        "totalRanked": ranked,
        "streakDays": streak_days,
        "bestStreak": known.map_or(0, |known| known.best_streak),
        "streakAlive": is_alive,
        "streakFlames": flames(streak_days),
        "streakFreezes": known.map_or(0, |known| known.streak_freezes),
        "totalRpEarned": known.map_or(0, |known| known.total_rp_earned),
        "ladder": tiers.iter().map(Tier::shown).collect::<Vec<Value>>(),
        "tier": climb.tier.shown(),
        "previousTier": previous.map(Tier::shown),
        "peakTier": peak.shown(),
        "nextTier": climb.next.map(Tier::shown),
        "percent": climb.percent,
        "rpRemaining": climb.points_left,
    });
    let profile = named(db, &member.guild_id, vec![profile]).await.pop();
    let history: Vec<_> = movements
        .into_iter()
        .map(|(delta, after, source, moved_at)| ListedHistory {
            delta,
            rp_after: after,
            source,
            created_at: iso_date(&moved_at),
        })
        .collect();
    Ok(Json(ProfileAnswer { profile, history }).into_response())
}
