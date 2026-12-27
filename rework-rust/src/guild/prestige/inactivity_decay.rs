//! `GET /ranked/decay/preview`: what the next pass would take from the
//! members who stopped being active, without writing anything.
use chrono::{NaiveDate, TimeDelta, Utc};
use runique::prelude::*;
use sea_orm::{Condition, DerivePartialModel};

use super::{Doing, enter, ladder};
use base_cache as cache;
use base_web::response::Failure;
use entities_progression::ranked_member::{Column, Entity};
use guild_core::{access::Own, network::data_server};

/// The members read at most, those with the most points first.
const MOST_READ: u64 = 1000;
const MOST_SHOWN: usize = 25;
/// No pass bills more days than this at once.
const MOST_DAYS: i64 = 365;
/// What a server that never opened the ranking follows.
const USUAL_GRACE_DAYS: i64 = 3;
const USUAL_POINTS_A_DAY: i64 = 25;

/// What the pass looks at in a member.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Member {
    user_id: String,
    rp: i32,
    last_active_date: Option<String>,
    last_decay_date: Option<String>,
}

/// How inactivity costs points on a server.
struct Rules {
    grace_days: i64,
    points_a_day: i64,
    /// The share of their points a member loses each day, 0 to 1.
    share_a_day: f64,
    /// Nobody goes under these points.
    floor: i64,
}

pub(super) fn day_in(key: Option<&str>) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key?, "%Y-%m-%d").ok()
}

/// What `days` of inactivity take from `points`, the days of grace included.
fn after_inactivity(points: i64, days: i64, rules: &Rules) -> i64 {
    let days = Ord::min(MOST_DAYS, days - rules.grace_days);
    if days <= 0 || points <= rules.floor {
        return points;
    }
    let mut left = points;
    for _ in 0..days {
        let lost = rules.points_a_day + (left as f64 * rules.share_a_day).floor() as i64;
        if lost <= 0 {
            break;
        }
        left = Ord::max(rules.floor, left - lost);
        if left <= rules.floor {
            break;
        }
    }
    left
}

/// The points a member keeps after today's pass. Days already billed aren't
/// billed again, and a first pass only bills one day.
fn after_pass(member: &Member, today: NaiveDate, rules: &Rules) -> i64 {
    let points = Ord::max(0, i64::from(member.rp));
    let Some(last_active) = day_in(member.last_active_date.as_deref()) else {
        return points;
    };
    let inactive = (today - last_active).num_days();
    let due = Ord::max(0, inactive - rules.grace_days);
    let billable = match day_in(member.last_decay_date.as_deref()) {
        Some(billed) if (today - billed).num_days() <= 0 => return points,
        Some(billed) => Ord::min((today - billed).num_days(), due),
        None => Ord::min(1, due),
    };
    if billable <= 0 {
        return points;
    }
    after_inactivity(points, billable + rules.grace_days, rules)
}

/// What a member would lose.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample<'a> {
    pub user_id: &'a str,
    pub rp: i32,
    pub new_rp: i64,
    pub lost: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecayAnswer<'a> {
    pub affected: usize,
    pub rp_lost: i64,
    pub samples: Vec<Sample<'a>>,
}

/// `GET /ranked/decay/preview`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let settings = cache::ranked::settings(db, &data_id).await?;
    let tiers = ladder::in_force(settings.as_ref());
    let rules = match &settings {
        Some(settings) => Rules {
            grace_days: Ord::max(0, i64::from(settings.decay_grace_days)),
            points_a_day: Ord::max(0, i64::from(settings.decay_rp_per_day)),
            share_a_day: settings.decay_percent_per_day.clamp(0.0, 1.0),
            floor: ladder::floor_of(settings.decay_floor_tier_key.as_deref(), &tiers),
        },
        None => Rules {
            grace_days: USUAL_GRACE_DAYS,
            points_a_day: USUAL_POINTS_A_DAY,
            share_a_day: 0.0,
            floor: 0,
        },
    };
    let today = Utc::now().date_naive();
    let last_spared = (Utc::now() - TimeDelta::days(rules.grace_days))
        .date_naive()
        .format("%Y-%m-%d")
        .to_string();

    let inactive = Condition::any()
        .add(Column::LastActiveDate.is_null())
        .add(Column::LastActiveDate.lt(last_spared));
    let members = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Rp.gt(rules.floor))
        .filter(inactive)
        .order_by_desc(Column::Rp)
        .limit(MOST_READ)
        .into_partial_model::<Member>()
        .all(db)
        .await?;

    let mut affected = 0;
    let mut points_lost = 0;
    let mut samples: Vec<Sample> = Vec::new();
    // Nothing to take when both the flat loss and the share are 0.
    let takes_points = rules.points_a_day > 0 || rules.share_a_day > 0.0;
    for member in members.iter().filter(|_| takes_points) {
        let kept = after_pass(member, today, &rules);
        let lost = i64::from(member.rp) - kept;
        if lost <= 0 {
            continue;
        }
        affected += 1;
        points_lost += lost;
        if samples.len() < MOST_SHOWN {
            samples.push(Sample {
                user_id: &member.user_id,
                rp: member.rp,
                new_rp: kept,
                lost,
            });
        }
    }

    Ok(Json(DecayAnswer {
        affected,
        rp_lost: points_lost,
        samples,
    })
    .into_response())
}
